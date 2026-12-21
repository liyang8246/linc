use anyhow::{Context, Result, ensure};
use cpui::t;
use linc_platform::{Native, Platform};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::PathBuf,
};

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
                udp_broadcast_relay: true,
                bind_device: true,
                quic_proxy: true,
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
    pub fn dir() -> Result<PathBuf> {
        let dir = Native::config_dir().context("configuration directory unavailable")?;
        let name = if cfg!(target_os = "linux") {
            "linc"
        } else {
            "Linc"
        };
        Ok(dir.join(name))
    }

    pub fn load() -> Result<Self> {
        let path = Self::dir()?.join("config.json");
        let bytes = match fs::read(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            result => result.with_context(|| format!("read {}", path.display()))?,
        };
        let config: Self =
            serde_json::from_slice(&bytes).with_context(|| format!("parse {}", path.display()))?;
        let mut ids = std::collections::HashSet::new();
        ensure!(
            config.networks.iter().all(|entry| ids.insert(entry.net.id)),
            "duplicate network ID in {}",
            path.display()
        );
        Ok(config)
    }

    pub fn save(&self) -> Result<()> {
        self.write_config()
            .with_context(|| t!("save-failed").to_string())
    }

    fn write_config(&self) -> Result<()> {
        let dir = Self::dir()?;
        fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        let path = dir.join("config.json");
        let tmp = dir.join(format!("config.{}.tmp", uuid::Uuid::new_v4()));
        let bytes = serde_json::to_vec_pretty(self)?;
        let mut options = fs::File::options();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options
            .create_new(true)
            .write(true)
            .open(&tmp)
            .with_context(|| format!("open {}", tmp.display()))?;
        let result = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = result.and_then(|_| fs::rename(&tmp, &path)) {
            if let Err(cleanup) = fs::remove_file(&tmp) {
                return Err(e).context(format!("remove {}: {cleanup}", tmp.display()));
            }
            return Err(e).context(path.display().to_string());
        }
        Ok(())
    }
}
