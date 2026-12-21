use crate::config::{Config, Network, P2p, Settings};
use anyhow::{Context, Result, anyhow};
use cpui::Waker;
use cpui::t;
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
    Shutdown,
}

#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    #[error("invalid network configuration")]
    Config(#[source] anyhow::Error),
    #[error("connection failed")]
    Connect(#[source] anyhow::Error),
    #[error("failed to query network status")]
    Poll(#[source] anyhow::Error),
    #[error("failed to stop network")]
    Stop(#[source] anyhow::Error),
}

type Event = (Uuid, Result<Status, NetworkError>);

pub struct Engine {
    commands: Sender<Command>,
    pub events: Receiver<Event>,
    worker: Option<thread::JoinHandle<Result<()>>>,
}

impl Engine {
    pub fn start(waker: Waker, settings: &Settings) -> Result<Self> {
        let dir = log_dir()?;
        std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        let logging = LoggingConfig::builder()
            .file_logger(FileLoggerConfig {
                level: Some(settings.log_level.easytier().into()),
                count: Some(settings.log_count),
                dir: Some(
                    dir.to_str()
                        .context("invalid log directory encoding")?
                        .to_owned(),
                ),
                ..Default::default()
            })
            .build();
        easytier::common::log::init(&logging, true).context("initialize EasyTier logging")?;
        let runtime = tokio::runtime::Runtime::new().context("create Tokio runtime")?;
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let worker = thread::Builder::new()
            .spawn(move || run(rx, tx, waker, runtime))
            .context("start EasyTier worker")?;
        Ok(Self {
            commands,
            events,
            worker: Some(worker),
        })
    }

    pub fn start_network(&self, net: &Network, hostname: &str) -> Result<()> {
        let mut net = net.clone();
        if net.hostname.trim().is_empty() {
            net.hostname = hostname.to_owned();
        }
        self.commands
            .send(Command::Start(net))
            .map_err(|_| anyhow!("EasyTier worker stopped"))
    }

    pub fn stop_network(&self, id: Uuid) -> Result<()> {
        self.commands
            .send(Command::Stop(id))
            .map_err(|_| anyhow!("EasyTier worker stopped"))
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => crate::report_error(e),
                Err(_) => crate::report_error(anyhow!("EasyTier worker panicked")),
            }
        }
    }
}

struct Tracked {
    dev_name: String,
    counters: Option<(u64, u64, Instant)>,
    status: Status,
}

pub fn log_dir() -> Result<std::path::PathBuf> {
    Ok(Config::dir()?.join("logs"))
}

pub fn clear_logs() -> Result<()> {
    let dir = log_dir()?;
    for entry in std::fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
        let entry = entry?;
        if entry
            .file_name()
            .to_str()
            .and_then(|s| s.strip_prefix("easytier.log."))
            .is_some_and(|n| {
                n.parse::<usize>()
                    .is_ok_and(|i| i > 0 && i.to_string() == n)
            })
            && entry.file_type()?.is_file()
        {
            std::fs::remove_file(entry.path())
                .with_context(|| format!("remove {}", entry.path().display()))?;
        }
    }
    Ok(())
}

fn run(
    commands: Receiver<Command>,
    events: Sender<Event>,
    waker: Waker,
    runtime: tokio::runtime::Runtime,
) -> Result<()> {
    easytier::utils::init_crypto_provider();
    let manager = native_instance_manager_with_runtime(runtime.handle().clone());
    let mut tracked = BTreeMap::<Uuid, Tracked>::new();
    let notify = |id, result| {
        if events.send((id, result)).is_ok() {
            waker.wake();
        }
    };
    let stop = |id| {
        runtime
            .block_on(manager.delete_network_instances([id]))
            .map_err(NetworkError::Stop)
    };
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
            Ok(Command::Start(net)) => {
                let id = net.id;
                let dev_name =
                    next_device_name(|name| tracked.values().any(|item| item.dev_name == name));
                let start = easytier_config(&net, &dev_name)
                    .map_err(NetworkError::Config)
                    .and_then(|config| {
                        manager
                            .run_network_instance(config, ConfigFileControl::STATIC_CONFIG)
                            .map_err(NetworkError::Connect)
                    });
                match start {
                    Ok(_) => {
                        tracked.insert(
                            id,
                            Tracked {
                                dev_name,
                                counters: None,
                                status: Status::default(),
                            },
                        );
                    }
                    Err(e) => notify(id, Err(e)),
                }
            }
            Ok(Command::Stop(id)) => {
                let result = stop(id);
                tracked.remove(&id);
                notify(id, result.map(|_| Status::default()));
            }
            Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        tracked.retain(|&id, item| {
            let result = manager
                .instance(id)
                .context("network instance missing")
                .and_then(|instance| {
                    runtime.block_on(network_instance_running_info(instance.as_ref()))
                })
                .map_err(NetworkError::Poll)
                .and_then(|info| item.update(info));
            match result {
                Ok(status) => {
                    if item.status != status {
                        item.status = status.clone();
                        notify(id, Ok(status));
                    }
                    true
                }
                Err(e) => {
                    notify(id, Err(e));
                    if let Err(e) = stop(id) {
                        notify(id, Err(e));
                    }
                    false
                }
            }
        });
    }
    runtime
        .block_on(manager.delete_network_instances(tracked.into_keys()))
        .context("stop EasyTier networks")?;
    Ok(())
}

impl Tracked {
    fn update(&mut self, info: NetworkInstanceRunningInfo) -> Result<Status, NetworkError> {
        if let Some(message) = &info.error_msg {
            return Err(NetworkError::Connect(anyhow!("{message}")));
        }
        let now = Instant::now();
        let (tx, rx) = traffic_totals(&info);
        let previous = self.counters.replace((tx, rx, now));
        let (tx_bps, rx_bps) = rate(previous, tx, rx, now);
        if info.running
            && let Some(my) = info.my_node_info
        {
            let mut peers = Vec::new();
            for pair in info.peer_route_pairs {
                let tx_bytes = pair.get_tx_bytes();
                let rx_bytes = pair.get_rx_bytes();
                let protocols = pair.get_conn_protos().unwrap_or_default().join(" ");
                let loss_percent = pair.get_loss_rate().map(|rate| (rate * 100.).round() as u8);
                let Some(route) = pair.route else { continue };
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
                        format!("{} {}", t!("peer"), route.peer_id)
                    } else {
                        name.to_owned()
                    },
                    is_public: public_name.is_some(),
                    ipv4: route.ipv4_addr.map(plain_ip),
                    protocols,
                    tx_bytes,
                    rx_bytes,
                    tx_bps,
                    rx_bps,
                    loss_percent,
                    route,
                    latency_ms: latency_us.map(|us| us.div_ceil(1000)),
                });
            }
            sort_peers(&mut peers);
            return Ok(Status {
                state: State::Running,
                ipv4: my.virtual_ipv4.map(plain_ip),
                node: my,
                peers,
                tx_bps,
                rx_bps,
            });
        }
        Ok(Status {
            state: State::Starting,
            ..Default::default()
        })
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
    let mut ip = ip.to_string();
    if let Some(end) = ip.find('/') {
        ip.truncate(end);
    }
    ip
}

pub fn easytier_config(net: &Network, dev_name: &str) -> Result<TomlConfigLoader> {
    anyhow::ensure!(net.advanced.mtu > 0, "invalid MTU");
    let mut config = NetworkConfig {
        instance_id: Some(net.id.to_string()),
        network_name: Some(net.name.trim().to_string()),
        network_secret: Some(net.secret.clone()),
        dev_name: Some(dev_name.to_owned()),
        ..Default::default()
    };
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
    config.enable_exit_node = Some(s.exit_node);
    config.multi_thread = Some(s.multi_thread);
    config.disable_tcp_hole_punching = Some(s.disable_tcp_hole_punching);
    config.disable_udp_hole_punching = Some(s.disable_udp_hole_punching);
    config.disable_p2p = Some(advanced.p2p == P2p::Disabled);
    config.p2p_only = Some(advanced.p2p == P2p::Only);
    config.lazy_p2p = Some(advanced.p2p == P2p::Lazy);
    config.mtu = Some(advanced.mtu.into());
    config.proxy_cidrs = advanced.subnets.clone();
    config.enable_manual_routes = Some(!advanced.routes.is_empty());
    config.routes = advanced.routes.clone();
    let toml = config.gen_config()?;
    debug_assert_eq!(toml.get_flags().mtu, u32::from(net.advanced.mtu));
    if let Some(protocol) = net.protocol.easytier() {
        let mut flags = toml.get_flags();
        flags.default_protocol = protocol.to_owned();
        toml.set_flags(flags);
    }
    Ok(toml)
}
