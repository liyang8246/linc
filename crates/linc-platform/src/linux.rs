use crate::{Native, Platform};
use std::{ffi::OsStr, io, process::Command};

impl Platform for Native {
    fn open(target: &OsStr) -> io::Result<()> {
        Command::new("xdg-open").arg(target).spawn().map(|_| ())
    }
}
