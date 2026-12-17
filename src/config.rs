//! 应用配置：网络列表与界面偏好的持久化。
//! 目录沿用 Winc 的做法：Windows 配置放 %APPDATA%，其余平台放 XDG 配置目录。
//! 写入走临时文件 + 重命名，解析失败时先备份原文件，避免静默丢配置。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

    /// 映射到 EasyTier 的 flags.default_protocol（直连时优先尝试的协议）。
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
#[serde(default)]
pub struct Network {
    /// EasyTier 实例 id（UUID），跨重启保持稳定。
    pub id: String,
    pub name: String,
    pub secret: String,
    pub hostname: String,
    pub peers: Vec<String>,
    /// 应用启动时自动连接。
    pub startup: bool,
    pub protocol: Protocol,
    pub encrypted: bool,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            secret: String::new(),
            hostname: String::new(),
            peers: Vec::new(),
            startup: false,
            protocol: Protocol::Auto,
            encrypted: true,
        }
    }
}

impl Network {
    /// 除“开机自动连接”外，会影响运行中实例的字段是否变化。
    pub fn runtime_differs(&self, other: &Self) -> bool {
        self.id != other.id
            || self.name != other.name
            || self.secret != other.secret
            || self.hostname != other.hostname
            || self.peers != other.peers
            || self.protocol != other.protocol
            || self.encrypted != other.encrypted
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub log_level: LogLevel,
    /// 开机启动的开关先只保存状态，暂不落注册表/任务计划。
    pub launch: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub networks: Vec<Network>,
    pub settings: Settings,
}

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("Linc");
        }
        PathBuf::from("Linc")
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("linc");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".config/linc");
        }
        PathBuf::from("linc")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn log_dir() -> PathBuf {
    config_dir().join("logs")
}

/// 读取配置；损坏的文件先备份为 `.bak`，返回值里的提示交给界面显示。
pub fn load(path: &Path) -> (Config, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Config::default(), None);
        }
        Err(error) => {
            return (
                Config::default(),
                Some(format!("读取配置失败，使用默认配置: {error}")),
            );
        }
    };
    match serde_json::from_str(&text) {
        Ok(config) => (config, None),
        Err(error) => {
            let backup = path.with_extension("json.bak");
            let note = match std::fs::copy(path, &backup) {
                Ok(_) => format!(
                    "配置文件无法解析，已备份到 {}，使用默认配置: {error}",
                    backup.display()
                ),
                Err(_) => format!("配置文件无法解析，使用默认配置: {error}"),
            };
            (Config::default(), Some(note))
        }
    }
}

pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| format!("创建配置目录失败: {error}"))?;
    }
    let json = serde_json::to_vec_pretty(config).map_err(|error| format!("序列化配置失败: {error}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|error| format!("写入配置失败: {error}"))?;
    std::fs::rename(&tmp, path).map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        format!("保存配置失败: {error}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("linc-test-{}-{}", std::process::id(), name))
            .join("config.json")
    }

    #[test]
    fn round_trip_and_corrupt_backup() {
        let path = temp_file("roundtrip");
        let config = Config {
            networks: vec![Network {
                id: "0d9c52b1-0000-4000-8000-000000000001".into(),
                name: "家庭网络".into(),
                secret: "secret".into(),
                hostname: "DESKTOP-LI".into(),
                peers: vec!["tcp://192.0.2.1:11010".into()],
                startup: true,
                protocol: Protocol::Udp,
                encrypted: false,
            }],
            settings: Settings {
                log_level: LogLevel::Debug,
                launch: true,
            },
        };
        save(&path, &config).unwrap();
        let mut updated = config.clone();
        updated.settings.log_level = LogLevel::Error;
        save(&path, &updated).unwrap();
        // 未知字段忽略，缺失字段取默认。
        let (loaded, note) = load(&path);
        assert!(note.is_none());
        assert_eq!(loaded, updated);

        std::fs::write(&path, "{ not json").unwrap();
        let (fallback, note) = load(&path);
        assert_eq!(fallback, Config::default());
        assert!(note.unwrap().contains("已备份"));
        assert!(path.with_extension("json.bak").is_file());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_file_is_default_without_warning() {
        let path = temp_file("missing");
        let (config, note) = load(&path);
        assert_eq!(config, Config::default());
        assert!(note.is_none());
    }
}
