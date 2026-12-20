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
    let app = app::EasyTier::new(config::Config::load(), instance);
    cpui::run(app.options(), app).unwrap();
}
