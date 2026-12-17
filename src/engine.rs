//! EasyTier 2.7.1 的进程内核心。
//! UI 线程只发命令、收快照；核心线程自建 tokio 运行时并持有 NativeInstanceManager。
//! 快照通过 mpsc 送回，再用 CPUI 的 Waker 唤醒 App::update（后台→界面走同一条通路）。

use crate::config::{LogLevel, Network};
use cpui::Waker;
use easytier::common::config::{
    ConfigLoader as _, FileLoggerConfig, LoggingConfig, NetworkConfig, NetworkConfigExt,
    NetworkingMethod, TomlConfigLoader,
};
use easytier::instance::factory::{NativeInstanceManager, native_instance_manager_with_runtime};
use easytier_core::management::{ConfigFileControl, network_instance_running_info};
use std::collections::BTreeMap;
use std::path::PathBuf;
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
    /// EasyTier 路由代价：1 为直连，大于 1 为经过中继。
    pub cost: i32,
    pub latency_ms: Option<u64>,
}

impl Peer {
    /// 没有虚拟 IP 的是服务器/纯 P2P 助手节点，不加入虚拟网络。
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

#[derive(Clone, Debug)]
pub enum Event {
    Snapshot(Vec<(String, Status)>),
    Notice(String),
}

enum Command {
    Start(Box<Network>),
    Stop(String),
    SetLogLevel(LogLevel),
    Quit,
}

pub struct Engine {
    commands: Sender<Command>,
}

impl Engine {
    pub fn start(waker: Waker, log_dir: PathBuf, log_level: LogLevel) -> (Self, Receiver<Event>) {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let spawn_events = event_tx.clone();
        let spawn_waker = waker.clone();
        if let Err(error) = thread::Builder::new()
            .name("easytier-core".into())
            .spawn(move || {
                let error_events = event_tx.clone();
                let error_waker = waker.clone();
                if let Err(error) = run(command_rx, event_tx, waker, log_dir, log_level) {
                    let _ = error_events.send(Event::Notice(format!(
                        "EasyTier 核心线程退出: {error}"
                    )));
                    error_waker.wake();
                }
            })
        {
            let _ = spawn_events.send(Event::Notice(format!("无法启动 EasyTier 核心线程: {error}")));
            spawn_waker.wake();
        }
        (Self { commands: command_tx }, event_rx)
    }

    pub fn start_network(&self, net: &Network) {
        let _ = self.commands.send(Command::Start(Box::new(net.clone())));
    }

    pub fn stop_network(&self, id: &str) {
        let _ = self.commands.send(Command::Stop(id.to_owned()));
    }

    pub fn set_log_level(&self, level: LogLevel) {
        let _ = self.commands.send(Command::SetLogLevel(level));
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Quit);
    }
}

struct Tracked {
    status: Status,
    /// 已创建实例、仍需轮询。
    active: bool,
    dev_name: String,
    started: Instant,
    counters: Option<(u64, u64, Instant)>,
}

fn run(
    commands: Receiver<Command>,
    events: Sender<Event>,
    waker: Waker,
    log_dir: PathBuf,
    log_level: LogLevel,
) -> Result<(), String> {
    let _ = std::fs::create_dir_all(&log_dir);
    let logging = LoggingConfig::builder()
        .file_logger(FileLoggerConfig {
            level: None,
            file: None,
            dir: Some(log_dir.to_string_lossy().into_owned()),
            size_mb: None,
            count: None,
        })
        .build();
    if let Err(error) = easytier::common::log::init(&logging, true) {
        let _ = events.send(Event::Notice(format!("日志文件未启用: {error:#}")));
        waker.wake();
    }
    let _ = easytier::common::log::set_file_level(log_level.easytier());

    easytier::utils::init_crypto_provider();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("easytier-rt")
        .build()
        .map_err(|error| format!("创建 tokio 运行时失败: {error}"))?;
    let manager = native_instance_manager_with_runtime(runtime.handle().clone());

    let mut tracked: BTreeMap<String, Tracked> = BTreeMap::new();
    let mut last_snapshot: Option<Vec<(String, Status)>> = None;
    loop {
        let active = tracked.values().any(|item| item.active);
        let command = if active {
            let wait = if tracked
                .values()
                .any(|item| item.active && item.status.state == State::Starting)
            {
                POLL_STARTING
            } else {
                POLL_RUNNING
            };
            match commands.recv_timeout(wait) {
                Ok(command) => Some(command),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => break,
            }
        };
        let mut dirty = false;
        if let Some(command) = command {
            dirty = true;
            handle_command(command, &runtime, &manager, &mut tracked, &events);
            while let Ok(command) = commands.try_recv() {
                handle_command(command, &runtime, &manager, &mut tracked, &events);
            }
        }
        poll_networks(&runtime, &manager, &mut tracked);
        let snapshot: Vec<(String, Status)> = tracked
            .iter()
            .map(|(id, item)| (id.clone(), item.status.clone()))
            .collect();
        if dirty || last_snapshot.as_ref() != Some(&snapshot) {
            let _ = events.send(Event::Snapshot(snapshot.clone()));
            waker.wake();
            last_snapshot = Some(snapshot);
        }
    }
    Ok(())
}

fn handle_command(
    command: Command,
    runtime: &tokio::runtime::Runtime,
    manager: &NativeInstanceManager,
    tracked: &mut BTreeMap<String, Tracked>,
    events: &Sender<Event>,
) {
    match command {
        Command::Start(net) => start_network(&net, runtime, manager, tracked),
        Command::Stop(id) => stop_network(&id, runtime, manager, tracked, events),
        Command::SetLogLevel(level) => {
            if let Err(error) = easytier::common::log::set_file_level(level.easytier()) {
                let _ = events.send(Event::Notice(format!("设置日志级别失败: {error:#}")));
            }
        }
        Command::Quit => {
            for (id, item) in tracked.iter_mut() {
                if !item.active {
                    continue;
                }
                if let Ok(uuid) = Uuid::parse_str(id) {
                    let _ = runtime.block_on(manager.delete_network_instances([uuid]));
                }
                item.active = false;
                item.status = Status::default();
            }
        }
    }
}

fn start_network(
    net: &Network,
    runtime: &tokio::runtime::Runtime,
    manager: &NativeInstanceManager,
    tracked: &mut BTreeMap<String, Tracked>,
) {
    let Ok(id) = Uuid::parse_str(&net.id) else {
        tracked.insert(net.id.clone(), failed(format!("无效的实例 ID: {}", net.id)));
        return;
    };
    if manager.instance(id).is_some() {
        let _ = runtime.block_on(manager.delete_network_instances([id]));
    }
    if let Some(old) = tracked.get_mut(&net.id) {
        old.active = false;
        old.dev_name.clear();
    }
    let dev_name = next_device_name(|name| {
        tracked
            .values()
            .any(|item| item.active && item.dev_name == name)
    });
    let result = easytier_config(net, &dev_name).and_then(|config| {
        manager
            .run_network_instance(config, ConfigFileControl::STATIC_CONFIG)
            .map_err(|error| format!("{error:#}"))
    });
    match result {
        Ok(_) => {
            tracked.insert(
                net.id.clone(),
                Tracked {
                    status: Status {
                        state: State::Starting,
                        ..Default::default()
                    },
                    active: true,
                    dev_name,
                    started: Instant::now(),
                    counters: None,
                },
            );
        }
        Err(error) => {
            tracked.insert(net.id.clone(), failed(error));
        }
    }
}

fn stop_network(
    id: &str,
    runtime: &tokio::runtime::Runtime,
    manager: &NativeInstanceManager,
    tracked: &mut BTreeMap<String, Tracked>,
    events: &Sender<Event>,
) {
    if let Ok(uuid) = Uuid::parse_str(id)
        && manager.instance(uuid).is_some()
        && let Err(error) = runtime.block_on(manager.delete_network_instances([uuid]))
    {
        let _ = events.send(Event::Notice(format!("断开网络失败: {error:#}")));
        return;
    }
    if let Some(item) = tracked.get_mut(id) {
        item.status = Status::default();
        item.active = false;
        item.counters = None;
    }
}

fn poll_networks(
    runtime: &tokio::runtime::Runtime,
    manager: &NativeInstanceManager,
    tracked: &mut BTreeMap<String, Tracked>,
) {
    for (id, item) in tracked.iter_mut() {
        if !item.active {
            continue;
        }
        let Ok(uuid) = Uuid::parse_str(id) else {
            *item = failed("无效的实例 ID".into());
            continue;
        };
        let Some(instance) = manager.instance(uuid) else {
            *item = failed("实例已被移除".into());
            continue;
        };
        let info = match runtime.block_on(network_instance_running_info(instance.as_ref())) {
            Ok(info) => info,
            Err(error) => {
                *item = failed(format!("读取状态失败: {error:#}"));
                continue;
            }
        };
        let now = Instant::now();
        let (tx, rx) = traffic_totals(&info);
        let (tx_bps, rx_bps) = rate(item.counters, tx, rx, now);
        item.counters = Some((tx, rx, now));

        if info.running && info.my_node_info.is_some() {
            let my = info.my_node_info.as_ref().expect("checked above");
            let my_peer_id = my.peer_id;
            let mut peers = Vec::new();
            for pair in &info.peer_route_pairs {
                let Some(route) = &pair.route else { continue };
                if route.cost <= 0 || route.peer_id == my_peer_id {
                    continue;
                }
                let latency_us = pair
                    .peer
                    .as_ref()
                    .and_then(|peer| {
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
            item.status = Status {
                state: State::Running,
                ipv4: my.virtual_ipv4.map(plain_ip),
                hostname: (!my.hostname.is_empty()).then(|| my.hostname.clone()),
                peers,
                tx_bps,
                rx_bps,
            };
        } else if info.running {
            item.status = Status {
                state: State::Starting,
                ..Default::default()
            };
        } else if let Some(error) = info.error_msg {
            *item = failed(error);
        } else if now.duration_since(item.started) >= START_TIMEOUT {
            let _ = runtime.block_on(manager.delete_network_instances([uuid]));
            *item = failed("启动超时".into());
        } else {
            item.status = Status {
                state: State::Starting,
                ..Default::default()
            };
        }
    }
}

fn failed(error: String) -> Tracked {
    Tracked {
        status: Status {
            state: State::Failed(error),
            ..Default::default()
        },
        active: false,
        dev_name: String::new(),
        started: Instant::now(),
        counters: None,
    }
}

/// 服务器在前，其余设备在后；各自按名称（忽略大小写）排序。
fn sort_peers(peers: &mut [Peer]) {
    peers.sort_by(|a, b| {
        (!a.is_server(), a.name.to_lowercase()).cmp(&(!b.is_server(), b.name.to_lowercase()))
    });
}

/// Windows 上 wintun 网卡名必须唯一：首个实例叫 Linc，多个网络同时连接时依次加序号。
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

fn traffic_totals(info: &easytier::proto::api::manage::NetworkInstanceRunningInfo) -> (u64, u64) {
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
    ip.to_string()
        .split('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// 把界面字段映射成 EasyTier 配置。监听地址与官方 GUI 的默认值保持一致。
fn easytier_config(net: &Network, dev_name: &str) -> Result<TomlConfigLoader, String> {
    let mut config = NetworkConfig::default();
    config.instance_id = Some(net.id.clone());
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
    let toml = config.gen_config().map_err(|error| format!("{error:#}"))?;
    let mut flags = toml.get_flags();
    flags.default_protocol = net.protocol.easytier().to_owned();
    toml.set_flags(flags);
    Ok(toml)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Protocol;

    fn network() -> Network {
        Network {
            id: "0d9c52b1-0000-4000-8000-000000000001".into(),
            name: "家庭网络".into(),
            secret: "pw".into(),
            hostname: " PC ".into(),
            peers: vec!["tcp://192.0.2.1:11010".into(), " ".into()],
            startup: false,
            protocol: Protocol::Udp,
            encrypted: false,
        }
    }

    #[test]
    fn maps_ui_fields_to_easytier_config() {
        let config = easytier_config(&network(), "Linc").unwrap();
        assert_eq!(config.get_inst_name(), "家庭网络");
        assert_eq!(config.get_hostname(), "PC");
        assert_eq!(config.get_peers().len(), 1);
        assert!(config.get_dhcp());
        let flags = config.get_flags();
        assert_eq!(flags.default_protocol, "udp");
        assert!(!flags.enable_encryption);
        assert_eq!(flags.dev_name, "Linc");
    }

    #[test]
    fn device_names_stay_unique() {
        assert_eq!(next_device_name(|_| false), "Linc");
        assert_eq!(next_device_name(|name| name == "Linc"), "Linc 2");
        assert_eq!(
            next_device_name(|name| name == "Linc" || name == "Linc 2"),
            "Linc 3"
        );
    }

    #[test]
    fn peers_order_servers_first_then_name() {
        let make = |name: &str, server: bool| Peer {
            name: name.into(),
            ipv4: (!server).then(|| "10.0.0.2".into()),
            cost: 1,
            latency_ms: None,
        };
        let mut peers = vec![
            make("zeta", false),
            make("Beta", true),
            make("alpha", false),
            make("Alpha", true),
        ];
        sort_peers(&mut peers);
        let names: Vec<&str> = peers.iter().map(|peer| peer.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Beta", "alpha", "zeta"]);
    }

    #[test]
    fn rejects_bad_peer_or_id() {
        let mut bad_peer = network();
        bad_peer.peers = vec!["not a url".into()];
        assert!(easytier_config(&bad_peer, "Linc").is_err());

        let mut bad_id = network();
        bad_id.id = "not-a-uuid".into();
        assert!(easytier_config(&bad_id, "Linc").is_err());
    }

    #[test]
    fn rate_uses_counter_delta() {
        let start = Instant::now();
        let previous = Some((100, 500, start));
        let now = start + Duration::from_secs(2);
        assert_eq!(rate(previous, 300, 900, now), (100, 200));
        assert_eq!(rate(None, 300, 900, now), (0, 0));
    }
}
