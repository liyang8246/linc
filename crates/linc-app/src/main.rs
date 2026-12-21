#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod config;
mod engine;
mod i18n;
mod icons;
mod theme;
mod update;

use anyhow::{Context, Result};
use cpui_notify::{Notification, Notifications, Waker};
use std::process::ExitCode;

const APP_ID: &str = "io.deeix.linc";

fn report_error(error: anyhow::Error) {
    eprintln!("Linc: {error:#}");
    let notification = Notification::new("Linc")
        .body(error.to_string())
        .show_in_front(true);
    if let Err(e) = Notifications::new("Linc", Waker::new(|| {}))
        .and_then(|notifications| notifications.send("error", notification))
    {
        eprintln!("Linc: {e}");
    }
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        report_error(error);
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<()> {
    i18n::Language::System.install();
    let cpui_desktop::Acquired::Held(instance) =
        cpui_desktop::SingleInstance::acquire(APP_ID).context("acquire Linc instance")?
    else {
        return Ok(());
    };
    let config = config::Config::load().with_context(|| cpui::t!("load-failed").to_string())?;
    config.settings.language.install();
    let silent = config.settings.silent;
    let app = app::EasyTier::new(config, instance)?;
    if silent {
        cpui::run_in_background(app.options(), app)
    } else {
        cpui::run(app.options(), app)
    }
    .context("run Linc")
}
