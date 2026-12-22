#![cfg_attr(windows, windows_subsystem = "windows")]

use anyhow::{Context, Result};
use linc_app::{APP_ID, app, config, i18n, report_error};
use std::process::ExitCode;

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
    let config = config::Config::load().with_context(|| cpui::t!("config-load-failed").to_string())?;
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
