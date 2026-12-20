use crate::config::{Network, P2p, Settings};
use crate::i18n as tr;
use cpui::Waker;
use easytier::common::config::{
    ConfigLoader as _, FileLoggerConfig, LoggingConfig, NetworkConfig, NetworkConfigExt,
    NetworkingMethod, TomlConfigLoader,
};
use easytier::instance::factory::native_instance_manager_with_runtime;
use easytier::proto::api::{
    instance::Route,
    manage::{MyNodeInfo, NetworkInstanceRunningInfo},
};
use easytier_core::management::{ConfigFileControl, network_instance_running_info};
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

const POLL_STARTING: Duration = Duration::from_millis(500);
const POLL_RUNNING: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Running,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub name: String,
    pub is_public: bool,
    pub ipv4: Option<String>,
    pub route: Route,
    pub protocols: String,
    pub tx_bytes: Option<u64>,
    pub rx_bytes: Option<u64>,
    pub tx_bps: u64,
    pub rx_bps: u64,
    pub loss_percent: Option<u8>,
    pub latency_ms: Option<u64>,
}

impl Peer {
    pub fn is_server(&self) -> bool {
        self.ipv4.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    pub ipv4: Option<String>,
    pub node: MyNodeInfo,
    pub peers: Vec<Peer>,
    pub tx_bps: u64,
    pub rx_bps: u64,
}

enum Command {
    Start(Network),
    Stop(Uuid),
}

pub struct Engine {
    commands: Sender<Command>,
    pub events: Receiver<(Uuid, Status)>,
}

impl Engine {
    pub fn start(waker: Waker, settings: &Settings) -> Self {
        let dir = log_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let logging = LoggingConfig::builder()
            .file_logger(FileLoggerConfig {
                level: Some(settings.log_level.easytier().into()),
                count: Some(settings.log_count),
                dir: Some(dir.into_os_string().into_string().unwrap()),
                ..Default::default()
            })
            .build();
        easytier::common::log::init(&logging, true).unwrap();
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        thread::spawn(move || run(rx, tx, waker));
        Self { commands, events }
    }

    pub fn start_network(&self, net: &Network, hostname: &str) {
        let mut net = net.clone();
        if net.hostname.trim().is_empty() {
            net.hostname = hostname.to_owned();
        }
        self.commands.send(Command::Start(net)).unwrap();
    }

    pub fn stop_network(&self, id: Uuid) {
        self.commands.send(Command::Stop(id)).unwrap();
    }
}

struct Tracked {
    dev_name: String,
    counters: Option<(u64, u64, Instant)>,
    status: Status,
}

pub fn log_dir() -> std::path::PathBuf {
    linc_platform::config_dir().join("logs")
}

pub fn clear_logs() {
    for entry in std::fs::read_dir(log_dir()).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_str()
            .and_then(|s| s.strip_prefix("easytier.log."))
            .is_some_and(|n| {
                n.parse::<usize>()
                    .is_ok_and(|i| i > 0 && i.to_string() == n)
            })
            && entry.file_type().unwrap().is_file()
        {
            std::fs::remove_file(entry.path()).unwrap();
        }
    }
}

fn run(commands: Receiver<Command>, events: Sender<(Uuid, Status)>, waker: Waker) {
    easytier::utils::init_crypto_provider();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let manager = native_instance_manager_with_runtime(runtime.handle().clone());
    let mut tracked = BTreeMap::<Uuid, Tracked>::new();
    loop {
        let wait = if tracked.is_empty() {
            Duration::MAX
        } else if tracked
            .values()
            .any(|item| item.status.state == State::Starting)
        {
            POLL_STARTING
        } else {
            POLL_RUNNING
        };
        match commands.recv_timeout(wait) {
            Ok(command) => {
                let id = match &command {
                    Command::Start(net) => net.id,
                    Command::Stop(id) => *id,
                };
                if tracked.remove(&id).is_some() {
                    runtime
                        .block_on(manager.delete_network_instances([id]))
                        .unwrap();
                }
                if let Command::Start(net) = command {
                    let dev_name =
                        next_device_name(|name| tracked.values().any(|item| item.dev_name == name));
                    manager
                        .run_network_instance(
                            easytier_config(&net, &dev_name),
                            ConfigFileControl::STATIC_CONFIG,
                        )
                        .unwrap();
                    tracked.insert(
                        id,
                        Tracked {
                            dev_name,
                            counters: None,
                            status: Status::default(),
                        },
                    );
                } else {
                    events.send((id, Status::default())).unwrap();
                    waker.wake();
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        tracked.retain(|&id, item| {
            let instance = manager.instance(id).unwrap();
            let info = runtime
                .block_on(network_instance_running_info(instance.as_ref()))
                .unwrap();
            let status = item.update(info);
            let stopped = status.state == State::Stopped;
            if stopped {
                runtime
                    .block_on(manager.delete_network_instances([id]))
                    .unwrap();
            }
            if stopped || item.status != status {
                item.status = status.clone();
                events.send((id, status)).unwrap();
                waker.wake();
            }
            !stopped
        });
    }
    runtime
        .block_on(manager.delete_network_instances(tracked.into_keys()))
        .unwrap();
}

impl Tracked {
    fn update(&mut self, info: NetworkInstanceRunningInfo) -> Status {
        let now = Instant::now();
        let (tx, rx) = traffic_totals(&info);
        let previous = self.counters.replace((tx, rx, now));
        let (tx_bps, rx_bps) = rate(previous, tx, rx, now);
        if info.running
            && let Some(my) = info.my_node_info
        {
            let mut peers = Vec::new();
            for pair in info.peer_route_pairs {
                let Some(route) = &pair.route else { continue };
                if route.cost <= 0 || route.peer_id == my.peer_id {
                    continue;
                }
                let latency_us = pair.peer.as_ref().and_then(|peer| {
                    peer.conns
                        .iter()
                        .filter_map(|conn| conn.stats.as_ref().map(|stats| stats.latency_us))
                        .filter(|us| *us > 0)
                        .min()
                });
                let tx_bytes = pair.get_tx_bytes();
                let rx_bytes = pair.get_rx_bytes();
                let last = previous.and_then(|(_, _, time)| {
                    let p = self
                        .status
                        .peers
                        .iter()
                        .find(|p| p.route.peer_id == route.peer_id)?;
                    Some((p.tx_bytes?, p.rx_bytes?, time))
                });
                let (tx_bps, rx_bps) = rate(
                    last,
                    tx_bytes.unwrap_or_default(),
                    rx_bytes.unwrap_or_default(),
                    now,
                );
                let public_name = route.hostname.strip_prefix("PublicServer_");
                let name = public_name.unwrap_or(&route.hostname);
                peers.push(Peer {
                    name: if name.is_empty() {
                        format!("{} {}", tr::peer(), route.peer_id)
                    } else {
                        name.to_owned()
                    },
                    is_public: public_name.is_some(),
                    ipv4: route.ipv4_addr.map(plain_ip),
                    protocols: pair.get_conn_protos().unwrap_or_default().join(" "),
                    tx_bytes,
                    rx_bytes,
                    tx_bps,
                    rx_bps,
                    loss_percent: pair.get_loss_rate().map(|rate| (rate * 100.).round() as u8),
                    route: pair.route.unwrap(),
                    latency_ms: latency_us.map(|us| us.div_ceil(1000)),
                });
            }
            sort_peers(&mut peers);
            return Status {
                state: State::Running,
                ipv4: my.virtual_ipv4.map(plain_ip),
                node: my,
                peers,
                tx_bps,
                rx_bps,
            };
        }
        if info.error_msg.is_some() {
            return Status::default();
        }
        Status {
            state: State::Starting,
            ..Default::default()
        }
    }
}

fn sort_peers(peers: &mut [Peer]) {
    peers.sort_by(|a, b| {
        (!a.is_server(), a.name.to_lowercase()).cmp(&(!b.is_server(), b.name.to_lowercase()))
    });
}

fn next_device_name(used: impl Fn(&str) -> bool) -> String {
    let mut name = "Linc".to_string();
    let mut index = 2u32;
    while used(&name) {
        name = format!("Linc {index}");
        index += 1;
    }
    name
}

fn rate(previous: Option<(u64, u64, Instant)>, tx: u64, rx: u64, now: Instant) -> (u64, u64) {
    let Some((prev_tx, prev_rx, prev_time)) = previous else {
        return (0, 0);
    };
    let seconds = now.duration_since(prev_time).as_secs_f64();
    if seconds <= 0.0 {
        return (0, 0);
    }
    (
        (tx.saturating_sub(prev_tx) as f64 / seconds) as u64,
        (rx.saturating_sub(prev_rx) as f64 / seconds) as u64,
    )
}

fn traffic_totals(info: &NetworkInstanceRunningInfo) -> (u64, u64) {
    let mut tx = 0u64;
    let mut rx = 0u64;
    for pair in &info.peer_route_pairs {
        let Some(peer) = &pair.peer else { continue };
        for conn in &peer.conns {
            if let Some(stats) = &conn.stats {
                tx = tx.saturating_add(stats.tx_bytes);
                rx = rx.saturating_add(stats.rx_bytes);
            }
        }
    }
    (tx, rx)
}

fn plain_ip(ip: impl std::fmt::Display) -> String {
    ip.to_string().split('/').next().unwrap().to_string()
}

pub fn network_config(net: &Network, dev_name: &str) -> NetworkConfig {
    let mut config = NetworkConfig::default();
    config.instance_id = Some(net.id.to_string());
    config.network_name = Some(net.name.trim().to_string());
    config.network_secret = Some(net.secret.clone());
    config.dev_name = Some(dev_name.to_owned());
    let hostname = net.hostname.trim();
    config.hostname = (!hostname.is_empty()).then(|| hostname.to_string());
    config.dhcp = Some(true);
    config.networking_method = Some(NetworkingMethod::Manual as i32);
    config.peer_urls = net
        .peers
        .iter()
        .map(|peer| peer.trim().to_string())
        .filter(|peer| !peer.is_empty())
        .collect();
    config.disable_encryption = Some(!net.encrypted);
    let advanced = &net.advanced;
    let s = &advanced.switches;
    config.latency_first = Some(s.latency_first);
    config.enable_magic_dns = Some(s.magic_dns);
    config.enable_udp_broadcast_relay = Some(s.udp_broadcast_relay);
    config.bind_device = Some(s.bind_device);
    config.disable_ipv6 = Some(s.disable_ipv6);
    config.disable_upnp = Some(s.disable_upnp);
    config.enable_kcp_proxy = Some(s.kcp_proxy);
    config.enable_quic_proxy = Some(s.quic_proxy);
    config.disable_tcp_hole_punching = Some(s.disable_tcp_hole_punching);
    config.disable_udp_hole_punching = Some(s.disable_udp_hole_punching);
    config.disable_p2p = Some(advanced.p2p == P2p::Disabled);
    config.p2p_only = Some(advanced.p2p == P2p::Only);
    config.lazy_p2p = Some(advanced.p2p == P2p::Lazy);
    config.mtu = Some(advanced.mtu.into());
    config.proxy_cidrs = advanced.subnets.clone();
    config.enable_manual_routes = Some(!advanced.routes.is_empty());
    config.routes = advanced.routes.clone();
    config
}

fn easytier_config(net: &Network, dev_name: &str) -> TomlConfigLoader {
    let toml = network_config(net, dev_name).gen_config().unwrap();
    debug_assert_eq!(toml.get_flags().mtu, u32::from(net.advanced.mtu));
    if let Some(protocol) = net.protocol.easytier() {
        let mut flags = toml.get_flags();
        flags.default_protocol = protocol.to_owned();
        toml.set_flags(flags);
    }
    toml
}
