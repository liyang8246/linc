#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod config;
mod engine;
mod i18n;
mod icons;

const APP_ID: &str = "io.deeix.linc";

fn main() {
    let cpui_desktop::Acquired::Held(instance) =
        cpui_desktop::SingleInstance::acquire(APP_ID).unwrap()
    else {
        return;
    };
    let config = config::Config::load();
    config.settings.language.install();
    let silent = config.settings.silent;
    let app = app::EasyTier::new(config, instance);
    if silent {
        cpui::run_in_background(app.options(), app).unwrap();
    } else {
        cpui::run(app.options(), app).unwrap();
    }
}
