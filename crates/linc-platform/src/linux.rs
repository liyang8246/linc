use std::{env, path::PathBuf};

pub fn config_dir() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap()).join(".config"))
        .join("linc")
}

pub fn apply_frame() {}

pub fn set_launch_at_login(_: bool) {}
