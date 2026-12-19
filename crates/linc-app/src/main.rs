#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod config;
mod engine;
mod i18n;
mod icons;

fn main() {
    let app = app::EasyTier::new(config::Config::load());
    cpui::run(app.options(), app).unwrap();
}
