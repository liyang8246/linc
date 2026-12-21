pub mod app;
pub mod config;
pub mod engine;
pub mod i18n;
pub mod icons;
pub mod theme;
pub mod update;

use cpui_notify::{Notification, Notifications, Waker};

pub const APP_ID: &str = "io.deeix.linc";

pub fn report_error(error: anyhow::Error) {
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
