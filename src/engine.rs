use crate::config::{LogLevel, Network};
use cpui::Waker;
use easytier::common::config::{
    ConfigLoader as _, FileLoggerConfig, LoggingConfig, NetworkConfig, NetworkConfigExt,
    NetworkingMethod, TomlConfigLoader,
};
use easytier::instance::factory::native_instance_manager_with_runtime;
use easytier::proto::api::manage::NetworkInstanceRunningInfo;
use easytier_core::management::{ConfigFileControl, network_instance_running_info};
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

const POLL_STARTING: Duration = Duration::from_millis(500);
const POLL_RUNNING: Duration = Duration::from_secs(1);
const START_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Running,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub name: String,
    pub ipv4: Option<String>,
    pub cost: i32,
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
    pub hostname: Option<String>,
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
    pub fn start(waker: Waker, level: LogLevel) -> Self {
        let dir = crate::config::config_dir().join("logs");
        std::fs::create_dir_all(&dir).unwrap();
        let logging = LoggingConfig::builder()
            .file_logger(FileLoggerConfig {
                level: Some(level.easytier().into()),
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

    pub fn start_network(&self, net: &Network) {
        self.commands.send(Command::Start(net.clone())).unwrap();
    }

    pub fn stop_network(&self, id: Uuid) {
        self.commands.send(Command::Stop(id)).unwrap();
    }
}

struct Tracked {
    dev_name: String,
    started: Instant,
    counters: Option<(u64, u64, Instant)>,
    status: Status,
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
                            started: Instant::now(),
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
            let status = item.update(&info);
            let failed = matches!(status.state, State::Failed(_));
            if failed {
                runtime
                    .block_on(manager.delete_network_instances([id]))
                    .unwrap();
            }
            if item.status != status {
                item.status = status.clone();
                events.send((id, status)).unwrap();
                waker.wake();
            }
            !failed
        });
    }
    runtime
        .block_on(manager.delete_network_instances(tracked.into_keys()))
        .unwrap();
}

impl Tracked {
    fn update(&mut self, info: &NetworkInstanceRunningInfo) -> Status {
        let now = Instant::now();
        let (tx, rx) = traffic_totals(info);
        let (tx_bps, rx_bps) = rate(self.counters, tx, rx, now);
        self.counters = Some((tx, rx, now));
        if info.running
            && let Some(my) = &info.my_node_info
        {
            let mut peers = Vec::new();
            for pair in &info.peer_route_pairs {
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
                peers.push(Peer {
                    name: if route.hostname.is_empty() {
                        format!("节点 {}", route.peer_id)
                    } else {
                        route.hostname.clone()
                    },
                    ipv4: route.ipv4_addr.map(plain_ip),
                    cost: route.cost,
                    latency_ms: latency_us.map(|us| us.div_ceil(1000)),
                });
            }
            sort_peers(&mut peers);
            return Status {
                state: State::Running,
                ipv4: my.virtual_ipv4.map(plain_ip),
                hostname: (!my.hostname.is_empty()).then(|| my.hostname.clone()),
                peers,
                tx_bps,
                rx_bps,
            };
        }
        let state = if let Some(error) = &info.error_msg {
            State::Failed(error.clone())
        } else if now.duration_since(self.started) >= START_TIMEOUT {
            State::Failed("启动超时".into())
        } else {
            State::Starting
        };
        Status {
            state,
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

fn easytier_config(net: &Network, dev_name: &str) -> TomlConfigLoader {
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
    config.listener_urls = vec![
        "tcp://0.0.0.0:11010".to_owned(),
        "udp://0.0.0.0:11010".to_owned(),
        "wg://0.0.0.0:11011".to_owned(),
    ];
    config.disable_encryption = Some(!net.encrypted);
    let toml = config.gen_config().unwrap();
    let mut flags = toml.get_flags();
    flags.default_protocol = net.protocol.easytier().to_owned();
    toml.set_flags(flags);
    toml
}
