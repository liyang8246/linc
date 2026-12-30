use anyhow::{Context, Result, ensure};
use cpui::t;
use easytier::common::config::{
    ConfigLoader as _, NetworkIdentity, PeerConfig, ProxyNetworkConfig, TomlConfigLoader,
    add_proxy_network_to_config,
};
use linc_platform::{Native, Platform};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    #[default]
    Auto,
    Udp,
    Tcp,
    Quic,
}

impl Protocol {
    pub fn choices() -> [(Self, String); 4] {
        [
            (Self::Auto, t!("auto").to_string()),
            (Self::Udp, "UDP".to_owned()),
            (Self::Tcp, "TCP".to_owned()),
            (Self::Quic, "QUIC".to_owned()),
        ]
    }

    pub fn easytier(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Tcp => Some("tcp"),
            Self::Udp => Some("udp"),
            Self::Quic => Some("quic"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Off,
    #[default]
    Info,
    Warn,
    Error,
    Debug,
}

impl LogLevel {
    pub fn choices() -> [(Self, String); 5] {
        [
            (Self::Off, t!("off").to_string()),
            (Self::Info, t!("info").to_string()),
            (Self::Warn, t!("warn").to_string()),
            (Self::Error, t!("error").to_string()),
            (Self::Debug, t!("debug").to_string()),
        ]
    }

    pub fn easytier(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Debug => "debug",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compression {
    #[default]
    None,
    Zstd,
    Lzo,
}

impl Compression {
    pub fn choices() -> [(Self, String); 3] {
        [
            (Self::None, t!("off").to_string()),
            (Self::Zstd, "Zstd".to_owned()),
            (Self::Lzo, "Lzo".to_owned()),
        ]
    }

    fn easytier(self) -> i32 {
        use easytier::proto::common::CompressionAlgoPb;
        match self {
            Self::None => CompressionAlgoPb::None,
            Self::Zstd => CompressionAlgoPb::Zstd,
            Self::Lzo => CompressionAlgoPb::Lzo,
        }
        .into()
    }

    fn from_easytier(value: i32) -> Self {
        use easytier::proto::common::CompressionAlgoPb;
        match CompressionAlgoPb::try_from(value) {
            Ok(CompressionAlgoPb::Zstd) => Self::Zstd,
            Ok(CompressionAlgoPb::Lzo) => Self::Lzo,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum P2p {
    #[default]
    Auto,
    Disabled,
    Only,
    Lazy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switches {
    pub latency_first: bool,
    pub magic_dns: bool,
    pub udp_broadcast_relay: bool,
    pub bind_device: bool,
    pub disable_ipv6: bool,
    pub disable_upnp: bool,
    pub kcp_proxy: bool,
    pub quic_proxy: bool,
    pub exit_node: bool,
    pub disable_tcp_hole_punching: bool,
    pub disable_udp_hole_punching: bool,
    pub disable_sym_hole_punching: bool,
    pub udp_fec: bool,
}

impl Default for Switches {
    fn default() -> Self {
        Self {
            latency_first: false,
            magic_dns: false,
            udp_broadcast_relay: true,
            bind_device: true,
            disable_ipv6: false,
            disable_upnp: false,
            kcp_proxy: false,
            quic_proxy: true,
            exit_node: false,
            disable_tcp_hole_punching: false,
            disable_udp_hole_punching: false,
            disable_sym_hole_punching: false,
            udp_fec: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NetworkDraft {
    pub name: String,
    pub secret: String,
    pub hostname: String,
    pub ipv4: String,
    pub peers: Vec<String>,
    pub protocol: Protocol,
    pub encrypted: bool,
    pub compression: Compression,
    pub switches: Switches,
    pub p2p: P2p,
    pub mtu: u16,
    pub subnets: Vec<String>,
    pub exit_nodes: Vec<String>,
    pub routes: Vec<String>,
}

impl Default for NetworkDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            secret: String::new(),
            hostname: String::new(),
            ipv4: String::new(),
            peers: Vec::new(),
            protocol: Protocol::Auto,
            encrypted: true,
            compression: Compression::None,
            switches: Switches::default(),
            p2p: P2p::Auto,
            mtu: 1380,
            subnets: Vec::new(),
            exit_nodes: Vec::new(),
            routes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkMeta {
    pub startup: bool,
    pub public_derp: bool,
}

impl Default for NetworkMeta {
    fn default() -> Self {
        Self {
            startup: false,
            public_derp: true,
        }
    }
}

#[derive(Deserialize, Default)]
struct NetworkFile {
    instance_id: Option<Uuid>,
    #[serde(default)]
    linc: NetworkMeta,
}

#[derive(Clone)]
pub struct Network {
    pub id: Uuid,
    pub meta: NetworkMeta,
    pub config: TomlConfigLoader,
    path: PathBuf,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub language: crate::i18n::Language,
    pub hostname: String,
    pub log_level: LogLevel,
    pub log_count: usize,
    pub launch: bool,
    pub silent: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Default::default(),
            hostname: String::new(),
            log_level: LogLevel::Info,
            log_count: 10,
            launch: false,
            silent: false,
        }
    }
}

pub struct NetworkEntry {
    pub net: Network,
    pub status: crate::engine::Status,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub settings: Settings,
    #[serde(skip)]
    pub networks: Vec<NetworkEntry>,
}

impl Network {
    pub fn new(id: Uuid, meta: NetworkMeta, draft: &NetworkDraft) -> Result<Self> {
        let config = TomlConfigLoader::default();
        config.set_id(id);
        config.set_dhcp(true);
        apply_draft(&config, draft)?;
        Ok(Self {
            id,
            meta,
            config,
            path: Config::networks_dir()?.join(format!("{id}.toml")),
        })
    }

    pub fn with_draft(&self, draft: &NetworkDraft) -> Result<Self> {
        let config = TomlConfigLoader::new_from_str(&self.config.dump())?;
        apply_draft(&config, draft)?;
        Ok(Self {
            id: self.id,
            meta: self.meta.clone(),
            config,
            path: self.path.clone(),
        })
    }

    pub fn clone_config(&self) -> Result<TomlConfigLoader> {
        Ok(TomlConfigLoader::new_from_str(&self.config.dump())?)
    }

    pub fn name(&self) -> String {
        self.config.get_network_identity().network_name
    }

    pub fn secret(&self) -> String {
        self.config
            .get_network_identity()
            .network_secret
            .unwrap_or_default()
    }

    pub fn peers(&self) -> Vec<String> {
        self.config
            .get_peers()
            .into_iter()
            .map(|peer| peer.uri.to_string())
            .collect()
    }

    pub fn draft(&self) -> NetworkDraft {
        let identity = self.config.get_network_identity();
        let flags = self.config.get_flags();
        let patch = self.config.get_flags_patch();
        let protocol = match patch.default_protocol.as_deref() {
            Some("udp") => Protocol::Udp,
            Some("tcp") => Protocol::Tcp,
            Some("quic") => Protocol::Quic,
            _ => Protocol::Auto,
        };
        let p2p = if flags.disable_p2p {
            P2p::Disabled
        } else if flags.p2p_only {
            P2p::Only
        } else if flags.lazy_p2p {
            P2p::Lazy
        } else {
            P2p::Auto
        };
        NetworkDraft {
            name: identity.network_name,
            secret: identity.network_secret.unwrap_or_default(),
            hostname: self.config.get_hostname(),
            ipv4: self.config.get_ipv4().map(|v| v.to_string()).unwrap_or_default(),
            peers: self.peers(),
            protocol,
            encrypted: flags.enable_encryption,
            compression: Compression::from_easytier(flags.data_compress_algo),
            switches: Switches {
                latency_first: flags.latency_first,
                magic_dns: flags.accept_dns,
                udp_broadcast_relay: flags.enable_udp_broadcast_relay,
                bind_device: flags.bind_device,
                disable_ipv6: !flags.enable_ipv6,
                disable_upnp: flags.disable_upnp,
                kcp_proxy: flags.enable_kcp_proxy,
                quic_proxy: flags.enable_quic_proxy,
                exit_node: flags.enable_exit_node,
                disable_tcp_hole_punching: flags.disable_tcp_hole_punching,
                disable_udp_hole_punching: flags.disable_udp_hole_punching,
                disable_sym_hole_punching: flags.disable_sym_hole_punching,
                udp_fec: flags.enable_udp_fec,
            },
            p2p,
            mtu: u16::try_from(flags.mtu).unwrap_or(1380),
            subnets: self
                .config
                .get_proxy_cidrs()
                .iter()
                .map(proxy_network_string)
                .collect(),
            exit_nodes: self
                .config
                .get_exit_nodes()
                .iter()
                .map(ToString::to_string)
                .collect(),
            routes: self
                .config
                .get_routes()
                .unwrap_or_default()
                .iter()
                .map(ToString::to_string)
                .collect(),
        }
    }

    pub fn save(&self) -> Result<()> {
        self.config.set_id(self.id);
        let mut table: toml::Table =
            toml::from_str(&self.config.dump()).context("serialize EasyTier config")?;
        table.insert(
            "linc".into(),
            toml::Value::try_from(&self.meta).context("serialize Linc metadata")?,
        );
        let text = toml::to_string_pretty(&table).context("serialize network config")?;
        write_atomic(&self.path, text.as_bytes())
    }

    pub fn delete(&self) -> Result<()> {
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            result => result.with_context(|| format!("remove {}", self.path.display())),
        }
    }

    fn load(path: PathBuf) -> Result<Self> {
        let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let config = TomlConfigLoader::new_from_str_with_source(&path.display().to_string(), &text)
            .with_context(|| format!("parse {}", path.display()))?;
        let file: NetworkFile =
            toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
        let id = file.instance_id.unwrap_or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| Uuid::parse_str(stem).ok())
                .unwrap_or_else(Uuid::new_v4)
        });
        config.set_id(id);
        let net = Self {
            id,
            meta: file.linc,
            config,
            path,
        };
        if file.instance_id.is_none() {
            net.save()?;
        }
        Ok(net)
    }
}

fn apply_draft(config: &TomlConfigLoader, draft: &NetworkDraft) -> Result<()> {
    ensure!(draft.mtu > 0, "invalid MTU");
    let identity = config.get_network_identity();
    if identity.network_name != draft.name
        || identity.network_secret.as_deref().unwrap_or_default() != draft.secret
    {
        config.set_network_identity(NetworkIdentity::new(
            draft.name.trim().to_owned(),
            draft.secret.clone(),
        ));
    }
    let hostname = draft.hostname.trim();
    if config.get_hostname() != hostname {
        config.set_hostname((!hostname.is_empty()).then(|| hostname.to_owned()));
    }
    let ipv4 = draft.ipv4.trim();
    if ipv4.is_empty() {
        config.set_ipv4(None);
        config.set_dhcp(true);
    } else {
        let inet = ipv4
            .parse::<cidr::Ipv4Inet>()
            .or_else(|_| format!("{ipv4}/24").parse::<cidr::Ipv4Inet>())
            .with_context(|| format!("invalid initial IPv4: {ipv4}"))?;
        config.set_ipv4(Some(inet));
        config.set_dhcp(false);
    }
    let peer_urls = draft
        .peers
        .iter()
        .map(|peer| peer.trim())
        .filter(|peer| !peer.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let old_peers = config.get_peers();
    if old_peers
        .iter()
        .map(|peer| peer.uri.to_string())
        .collect::<Vec<_>>()
        != peer_urls
    {
        let peers = peer_urls
            .iter()
            .map(|url| {
                let uri = url
                    .parse()
                    .with_context(|| format!("invalid peer: {url}"))?;
                let peer_public_key = old_peers
                    .iter()
                    .find(|peer| peer.uri == uri)
                    .and_then(|peer| peer.peer_public_key.clone());
                Ok(PeerConfig {
                    uri,
                    peer_public_key,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        config.set_peers(peers);
    }
    let mut flags = config.get_flags();
    if let Some(protocol) = draft.protocol.easytier() {
        flags.default_protocol = protocol.to_owned();
    }
    flags.enable_encryption = draft.encrypted;
    flags.latency_first = draft.switches.latency_first;
    flags.accept_dns = draft.switches.magic_dns;
    flags.enable_udp_broadcast_relay = draft.switches.udp_broadcast_relay;
    flags.bind_device = draft.switches.bind_device;
    flags.enable_ipv6 = !draft.switches.disable_ipv6;
    flags.disable_upnp = draft.switches.disable_upnp;
    flags.enable_kcp_proxy = draft.switches.kcp_proxy;
    flags.enable_quic_proxy = draft.switches.quic_proxy;
    flags.enable_exit_node = draft.switches.exit_node;
    flags.disable_tcp_hole_punching = draft.switches.disable_tcp_hole_punching;
    flags.disable_udp_hole_punching = draft.switches.disable_udp_hole_punching;
    flags.disable_sym_hole_punching = draft.switches.disable_sym_hole_punching;
    flags.enable_udp_fec = draft.switches.udp_fec;
    flags.enable_udp_fec_kcp = draft.switches.udp_fec;
    flags.enable_udp_fec_quic = draft.switches.udp_fec;
    flags.data_compress_algo = draft.compression.easytier();
    flags.disable_p2p = draft.p2p == P2p::Disabled;
    flags.p2p_only = draft.p2p == P2p::Only;
    flags.lazy_p2p = draft.p2p == P2p::Lazy;
    flags.mtu = draft.mtu.into();
    config.set_flags(flags);

    let subnets = draft
        .subnets
        .iter()
        .map(|subnet| subnet.trim())
        .filter(|subnet| !subnet.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let old_subnets = config
        .get_proxy_cidrs()
        .iter()
        .map(proxy_network_string)
        .collect::<Vec<_>>();
    if old_subnets != subnets {
        config.clear_proxy_cidrs();
        for subnet in &subnets {
            add_proxy_network_to_config(subnet, config)?;
        }
    }

    let mut exit_nodes = Vec::new();
    for address in &draft.exit_nodes {
        let ip = address
            .trim()
            .parse::<std::net::IpAddr>()
            .with_context(|| format!("invalid exit node: {address}"))?;
        if !exit_nodes.contains(&ip) {
            exit_nodes.push(ip);
        }
    }
    if config.get_exit_nodes() != exit_nodes {
        config.set_exit_nodes(exit_nodes);
    }

    let routes = draft
        .routes
        .iter()
        .map(|route| route.trim())
        .filter(|route| !route.is_empty())
        .map(|route| {
            route
                .parse()
                .with_context(|| format!("invalid route: {route}"))
        })
        .collect::<Result<Vec<cidr::Ipv4Cidr>>>()?;
    let old_routes = config
        .get_routes()
        .unwrap_or_default()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    if old_routes != routes.iter().map(ToString::to_string).collect::<Vec<_>>() {
        config.set_routes((!routes.is_empty()).then_some(routes));
    }
    Ok(())
}

fn proxy_network_string(proxy: &ProxyNetworkConfig) -> String {
    let mut value = proxy.cidr.to_string();
    if let Some(mapped) = &proxy.mapped_cidr {
        value.push_str("->");
        value.push_str(&mapped.to_string());
    }
    value
}

impl Config {
    pub fn dir() -> Result<PathBuf> {
        let dir = Native::config_dir().context("configuration directory unavailable")?;
        let name = if cfg!(target_os = "linux") {
            "linc"
        } else {
            "Linc"
        };
        Ok(dir.join(name))
    }

    pub fn networks_dir() -> Result<PathBuf> {
        Ok(Self::dir()?.join("networks"))
    }

    pub fn load() -> Result<Self> {
        let path = Self::dir()?.join("config.json");
        let mut config = match fs::read(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Self::default(),
            result => {
                let bytes = result.with_context(|| format!("read {}", path.display()))?;
                serde_json::from_slice(&bytes).unwrap_or_default()
            }
        };
        config.networks = Self::load_networks()?;
        Ok(config)
    }

    fn load_networks() -> Result<Vec<NetworkEntry>> {
        let dir = Self::networks_dir()?;
        let entries = match fs::read_dir(&dir) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            result => result.with_context(|| format!("read {}", dir.display()))?,
        };
        let mut paths = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect::<Vec<_>>();
        paths.sort();
        let mut ids = std::collections::HashSet::new();
        let mut networks = Vec::with_capacity(paths.len());
        for path in paths {
            let net = Network::load(path)?;
            ensure!(ids.insert(net.id), "duplicate network ID {}", net.id);
            networks.push(NetworkEntry {
                net,
                status: crate::engine::Status::default(),
            });
        }
        Ok(networks)
    }

    pub fn save(&self) -> Result<()> {
        self.write_config()
            .with_context(|| t!("config-save-failed").to_string())
    }

    fn write_config(&self) -> Result<()> {
        let dir = Self::dir()?;
        let bytes = serde_json::to_vec_pretty(self)?;
        write_atomic(&dir.join("config.json"), &bytes)
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("missing configuration directory")?;
    fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let tmp = dir.join(format!(".{}.tmp", Uuid::new_v4()));
    let mut options = fs::File::options();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .create_new(true)
        .write(true)
        .open(&tmp)
        .with_context(|| format!("open {}", tmp.display()))?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|_| fs::rename(&tmp, path)) {
        if let Err(cleanup) = fs::remove_file(&tmp) {
            return Err(e).context(format!("remove {}: {cleanup}", tmp.display()));
        }
        return Err(e).context(path.display().to_string());
    }
    Ok(())
}
