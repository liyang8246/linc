use anyhow::{Context, Result};
use std::path::PathBuf;

pub fn config_dir() -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .context("HOME must be an absolute path")?;
    Ok(home.join("Library/Application Support/Linc"))
}

pub fn apply_frame() {}
