#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod native;

pub use native::{apply_frame, config_dir};
#[cfg(windows)]
pub use native::{report_error, set_launch_at_login};

#[cfg(not(windows))]
pub fn report_error(message: &str) {
    eprintln!("Linc: {message}");
}

pub fn open(target: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    let mut cmd = Command::new("rundll32.exe");
    #[cfg(windows)]
    cmd.arg("url.dll,FileProtocolHandler");
    #[cfg(target_os = "linux")]
    let mut cmd = Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("open");
    cmd.arg(target).spawn().map(|_| ())
}
