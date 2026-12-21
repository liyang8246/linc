use std::{ffi::OsStr, io, path::PathBuf};

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod native;

pub struct Native;

pub trait Platform {
    fn set_launch_at_login(_enabled: bool) -> anyhow::Result<()> {
        Ok(())
    }

    fn config_dir() -> Option<PathBuf> {
        dirs::config_dir()
    }

    fn open(target: &OsStr) -> io::Result<()>;

    fn apply_frame(_border: [u8; 3]) {}
}
