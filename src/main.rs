#![windows_subsystem = "windows"]

mod app;
mod config;
mod engine;
mod icons;
mod paths;
mod platform;

fn main() {
    let app = app::EasyTier::new(config::Config::load());
    cpui::run(app.options(), app).unwrap();
}
