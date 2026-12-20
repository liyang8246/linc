use cpui::t;
use linc_platform::config_dir;
use serde::{Deserialize, Serialize};
use std::fs;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum P2p {
    #[default]
    Auto,
    Disabled,
    Only,
    Lazy,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Switches {
    pub latency_first: bool,
    pub magic_dns: bool,
    pub udp_broadcast_relay: bool,
    pub bind_device: bool,
    pub disable_ipv6: bool,
    pub disable_upnp: bool,
    pub kcp_proxy: bool,
    pub quic_proxy: bool,
    pub disable_tcp_hole_punching: bool,
    pub disable_udp_hole_punching: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Advanced {
    pub switches: Switches,
    pub p2p: P2p,
    pub mtu: u16,
    pub subnets: Vec<String>,
    pub routes: Vec<String>,
}

impl Default for Advanced {
    fn default() -> Self {
        Self {
            switches: Switches {
                bind_device: true,
                ..Default::default()
            },
            p2p: P2p::Auto,
            mtu: 1380,
            subnets: Vec::new(),
            routes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Network {
    pub id: uuid::Uuid,
    pub name: String,
    pub secret: String,
    pub hostname: String,
    pub peers: Vec<String>,
    pub startup: bool,
    pub protocol: Protocol,
    pub encrypted: bool,
    #[serde(default)]
    pub advanced: Advanced,
}

#[derive(Serialize, Deserialize)]
pub struct NetworkEntry {
    #[serde(flatten)]
    pub net: Network,
    #[serde(skip)]
    pub status: crate::engine::Status,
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

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    pub networks: Vec<NetworkEntry>,
    pub settings: Settings,
}

impl Config {
    pub fn load() -> Self {
        let path = config_dir().join("config.json");
        if !path.try_exists().unwrap() {
            return Self::default();
        }
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    pub fn save(&self) {
        let dir = config_dir();
        fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("config.json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap()).unwrap();
        fs::rename(tmp, dir.join("config.json")).unwrap();
    }
}
