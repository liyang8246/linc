use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/Application Support/Linc")
}

pub fn apply_frame() {}

pub fn set_launch_at_login(_: bool) {}
