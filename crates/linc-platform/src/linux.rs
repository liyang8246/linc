use anyhow::{Context, Result};
use std::{env, path::PathBuf};

pub fn config_dir() -> Result<PathBuf> {
    let dir = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join(".config"))
        })
        .context("XDG_CONFIG_HOME or HOME must be an absolute path")?;
    Ok(dir.join("linc"))
}

pub fn apply_frame() {}
