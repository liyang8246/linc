mod add;
mod devices;
mod settings;
mod view;

use crate::{
    config::{Config, NetworkEntry},
    engine::{Engine, NetworkError, State, Status},
    icons::lucide,
};
use add::NetworkForm;
use anyhow::{Context, Result};
use cpui::t;
use cpui::{App, AppControl, Bitmap, CopyOutcome, Options, Ui, Window};
use cpui_desktop::{SingleInstance, Tray, TrayEvent, TrayItem, TrayMenu};

fn success(ui: &mut Ui<'_>, text: impl std::fmt::Display) {
    ui.toast(text).success().icon(lucide!(CIRCLE_CHECK));
}

fn failure(ui: &mut Ui<'_>, text: impl std::fmt::Display) {
    ui.toast(text).danger().icon(lucide!(CIRCLE_ALERT));
}

fn easytier_version() -> &'static str {
    easytier::VERSION
        .split_once('-')
        .map_or(easytier::VERSION, |(version, _)| version)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SharedNetwork {
    name: String,
    secret: String,
    peers: Vec<String>,
    public_derp: bool,
}

#[derive(Clone, Copy, PartialEq, Hash)]
pub enum Page {
    Devices,
    Settings,
    Network,
    Add,
}

pub struct EasyTier {
    instance: Option<SingleInstance>,
    tray: Option<Tray>,
    errors: Vec<String>,
    logo: Bitmap,
    add: NetworkForm,
    edit: NetworkForm,
    config: Config,
    hostname: String,
    selected: usize,
    reveal_tab: bool,
    page: Page,
    engine: Option<Engine>,
    reapply_frame: bool,
    update: Option<crate::update::Update>,
    update_rx: Option<std::sync::mpsc::Receiver<Option<crate::update::Update>>>,
    update_checked: bool,
    show_routes: bool,
    overlay_open: bool,
}

impl EasyTier {
    pub fn new(config: Config, instance: SingleInstance) -> Result<Self> {
        Self::create(config, Some(instance), Page::Devices, 0)
    }

    pub fn preview(config: Config, page: Page, selected: usize) -> Result<Self> {
        Self::create(config, None, page, selected)
    }

    fn create(
        config: Config,
        instance: Option<SingleInstance>,
        page: Page,
        selected: usize,
    ) -> Result<Self> {
        let reapply_frame = instance.is_some();
        Ok(Self {
            instance,
            tray: None,
            errors: Vec::new(),
            logo: Bitmap::from_png(include_bytes!("../logo.png")).context("decode Linc logo")?,
            add: NetworkForm::default(),
            edit: NetworkForm::default(),
            hostname: config.settings.hostname.clone(),
            config,
            selected,
            reveal_tab: false,
            page,
            engine: None,
            reapply_frame,
            update: None,
            update_rx: None,
            update_checked: false,
            show_routes: false,
            overlay_open: false,
        })
    }

    pub fn options(&self) -> Options {
        Options::new("Linc")
            .size(640, 480)
            .min_size(640, 480)
            .max_size(800, 600)
            .resizable(true)
            .decorations(false)
            .popups_outside(true)
            .theme(crate::theme::light())
            .icon(self.logo.clone())
    }

    fn refresh_tray(&self) {
        let Some(tray) = &self.tray else { return };
        let mut menu = TrayMenu::new()
            .item(TrayItem::new("open", t!("open-window")))
            .separator();
        for entry in &self.config.networks {
            let name = entry.net.name();
            menu = menu.item(
                TrayItem::new(entry.net.id, &name)
                    .checked(entry.status.state == State::Running)
                    .disabled(matches!(entry.status.state, State::Starting | State::Stopping)),
            );
        }
        if !self.config.networks.is_empty() {
            menu = menu.separator();
        }
        tray.set_menu(&menu.item(TrayItem::new("quit", t!("quit"))));
    }

    fn connect(&mut self, index: usize) {
        let entry = &mut self.config.networks[index];
        if let Err(e) = self
            .engine
            .as_ref()
            .context("EasyTier not initialized")
            .and_then(|engine| engine.start_network(&entry.net, &self.config.settings.hostname))
        {
            self.errors.push(format!("{}: {e:#}", t!("engine-failed")));
            return;
        }
        entry.status = Status {
            state: State::Starting,
            ..Default::default()
        };
    }

    fn disconnect(&mut self, index: usize) {
        if let Err(e) = self
            .engine
            .as_ref()
            .context("EasyTier not initialized")
            .and_then(|engine| engine.stop_network(self.config.networks[index].net.id))
        {
            self.errors.push(format!("{}: {e:#}", t!("engine-failed")));
            return;
        }
        self.config.networks[index].status.state = State::Stopping;
        self.refresh_tray();
    }
}

impl App for EasyTier {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if !self.update_checked {
            if self.update_rx.is_none() {
                let (tx, rx) = std::sync::mpsc::channel();
                let waker = app.waker();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::update::check().ok().flatten());
                    waker.wake();
                });
                self.update_rx = Some(rx);
            }
            if let Some(rx) = self.update_rx.take() {
                match rx.try_recv() {
                    Ok(update) => {
                        self.update = update;
                        self.update_checked = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.update_rx = Some(rx),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => self.update_checked = true,
                }
            }
        }
        let mut open = app.reopened();
        if self.engine.is_none() {
            if let Some(instance) = &self.instance {
                instance.wake_with(app.waker());
            }
            match Tray::new(crate::APP_ID, &self.logo) {
                Ok(tray) => {
                    tray.wake_with(app.waker());
                    tray.set_tooltip("Linc");
                    self.tray = Some(tray);
                }
                Err(e) => {
                    self.errors.push(format!("{}: {e}", t!("tray-failed")));
                    open = app.windows().is_empty();
                }
            }
            match Engine::start(app.waker(), &self.config.settings) {
                Ok(engine) => self.engine = Some(engine),
                Err(e) => {
                    crate::report_error(e.context(t!("engine-failed").to_string()));
                    return app.quit();
                }
            }
            for index in 0..self.config.networks.len() {
                if self.config.networks[index].net.meta.startup {
                    self.connect(index);
                }
            }
            self.refresh_tray();
        } else if self.tray.is_none() && app.windows().is_empty() {
            return app.quit();
        }
        if let Some(instance) = &self.instance {
            for activation in instance.activations() {
                if app.windows().is_empty() {
                    open = true;
                } else {
                    app.focus_window_with_token(Window::MAIN, activation.activation_token());
                }
            }
        }
        for event in self.tray.as_ref().map(Tray::events).into_iter().flatten() {
            match event {
                TrayEvent::Menu(id) if id == "quit" => return app.quit(),
                TrayEvent::Clicked => open = true,
                TrayEvent::Menu(id) if id == "open" => open = true,
                TrayEvent::Menu(id) => {
                    let Ok(id) = uuid::Uuid::parse_str(&id) else {
                        continue;
                    };
                    let Some(index) = self.config.networks.iter().position(|e| e.net.id == id)
                    else {
                        continue;
                    };
                    match self.config.networks[index].status.state {
                        State::Stopped => {
                            self.connect(index);
                            self.refresh_tray();
                        }
                        State::Running => self.disconnect(index),
                        State::Starting | State::Stopping => {}
                    }
                }
                _ => {}
            }
        }
        if open {
            app.open_window(Window::MAIN, self.options());
            self.reapply_frame = true;
        }
        let mut changed = false;
        let Some(engine) = &self.engine else { return };
        loop {
            let (id, result) = match engine.events.try_recv() {
                Ok(event) => event,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return app.quit(),
            };
            let Some(entry) = self.config.networks.iter_mut().find(|e| e.net.id == id) else {
                continue;
            };
            let status = result.unwrap_or_else(|error| {
                let message = match error {
                    NetworkError::Connect(e) => format!("{}: {e:#}", t!("connection-failed")),
                    NetworkError::Poll(e) => format!("{}: {e:#}", t!("network-status-failed")),
                    NetworkError::Stop(e) => format!("{}: {e:#}", t!("disconnect-failed")),
                };
                let message = format!("{} · {message}", entry.net.name());
                if !self.errors.contains(&message) {
                    self.errors.push(message);
                }
                Status::default()
            });
            changed |= entry.status.state != status.state;
            entry.status = status;
        }
        if changed {
            self.refresh_tray();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.draw(ui);
        for key in ["ip-copied", "share-config-copied", "derp-map-copied"] {
            match ui.take_copy_result(key) {
                Some(CopyOutcome::Copied) => success(ui, t!(key)),
                Some(CopyOutcome::Failed) => failure(ui, t!("copy-failed")),
                Some(CopyOutcome::Unknown) | None => {}
            }
        }
        for error in self.errors.drain(..) {
            failure(ui, error);
        }
    }
}
