use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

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
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Auto, "自动"),
        (Self::Udp, "UDP"),
        (Self::Tcp, "TCP"),
        (Self::Quic, "QUIC"),
    ];

    pub fn easytier(self) -> &'static str {
        match self {
            Self::Auto | Self::Tcp => "tcp",
            Self::Udp => "udp",
            Self::Quic => "quic",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    #[default]
    Info,
    Warn,
    Error,
    Debug,
}

impl LogLevel {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Info, "信息 (Info)"),
        (Self::Warn, "警告 (Warn)"),
        (Self::Error, "错误 (Error)"),
        (Self::Debug, "调试 (Debug)"),
    ];

    pub fn easytier(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Debug => "debug",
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
}

#[derive(Serialize, Deserialize)]
pub struct NetworkEntry {
    #[serde(flatten)]
    pub net: Network,
    #[serde(skip)]
    pub status: crate::engine::Status,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub log_level: LogLevel,
    pub launch: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    pub networks: Vec<NetworkEntry>,
    pub settings: Settings,
}

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("Linc");
    #[cfg(not(windows))]
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap()).join(".config"))
        .join("linc");
    dir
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
