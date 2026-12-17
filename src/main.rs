#![windows_subsystem = "windows"]

mod app;
mod config;
mod engine;
mod icons;
mod paths;
mod platform;

fn main() -> Result<(), cpui::Error> {
    app::run()
}
