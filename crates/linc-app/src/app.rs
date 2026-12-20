mod add;
mod devices;
mod settings;
mod view;

use crate::{
    config::{Config, NetworkEntry},
    engine::{Engine, State, Status},
    i18n as tr,
    icons::lucide,
};
use add::NetworkForm;
use cpui::{App, AppControl, Bitmap, Options, Ui, Window};
use cpui_desktop::{SingleInstance, Tray, TrayEvent, TrayItem, TrayMenu};

fn success(ui: &mut Ui<'_>, text: impl std::fmt::Display) {
    ui.toast(text).success().icon(lucide!(CIRCLE_CHECK));
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SharedNetwork {
    name: String,
    secret: String,
    peers: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Devices,
    Settings,
    Network,
    Add,
}

pub struct EasyTier {
    instance: SingleInstance,
    tray: Option<Tray>,
    notices: Vec<(String, bool)>,
    logo: Bitmap,
    add: NetworkForm,
    edit: NetworkForm,
    config: Config,
    hostname: String,
    selected: usize,
    page: Page,
    engine: Option<Engine>,
}

impl EasyTier {
    pub fn new(config: Config, instance: SingleInstance) -> Self {
        config.settings.language.apply();
        Self {
            instance,
            tray: None,
            notices: Vec::new(),
            logo: Bitmap::from_png(include_bytes!("../logo.png")).unwrap(),
            add: NetworkForm::default(),
            edit: NetworkForm::default(),
            hostname: config.settings.hostname.clone(),
            config,
            selected: 0,
            page: Page::Devices,
            engine: None,
        }
    }

    pub fn options(&self) -> Options {
        Options::new("Linc")
            .locale(crate::i18n::locale())
            .size(640, 480)
            .resizable(false)
            .decorations(false)
            .theme(view::light_theme())
            .icon(self.logo.clone())
    }

    fn refresh_tray(&self) {
        let mut menu = TrayMenu::new()
            .item(TrayItem::new("open", tr::open_window()))
            .separator();
        for entry in &self.config.networks {
            menu = menu.item(
                TrayItem::new(entry.net.id, &entry.net.name)
                    .checked(entry.status.state == State::Running)
                    .disabled(entry.status.state == State::Starting),
            );
        }
        if !self.config.networks.is_empty() {
            menu = menu.separator();
        }
        self.tray
            .as_ref()
            .unwrap()
            .set_menu(&menu.item(TrayItem::new("quit", tr::quit())));
    }

    fn connect(&mut self, index: usize) {
        let entry = &mut self.config.networks[index];
        self.engine
            .as_ref()
            .unwrap()
            .start_network(&entry.net, &self.config.settings.hostname);
        entry.status = Status {
            state: State::Starting,
            ..Default::default()
        };
    }

    fn disconnect(&mut self, index: usize) {
        self.engine
            .as_ref()
            .unwrap()
            .stop_network(self.config.networks[index].net.id);
    }
}

impl App for EasyTier {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.engine.is_none() {
            self.instance.wake_with(app.waker());
            let tray = Tray::new(crate::APP_ID, &self.logo).unwrap();
            tray.wake_with(app.waker());
            tray.set_tooltip("Linc");
            self.tray = Some(tray);
            self.engine = Some(Engine::start(app.waker(), &self.config.settings));
            for index in 0..self.config.networks.len() {
                if self.config.networks[index].net.startup {
                    self.connect(index);
                }
            }
            self.refresh_tray();
        }
        let mut open = app.reopened();
        for activation in self.instance.activations() {
            if app.windows().is_empty() {
                open = true;
            } else {
                app.focus_window_with_token(Window::MAIN, activation.activation_token());
            }
        }
        for event in self.tray.as_ref().unwrap().events() {
            match event {
                TrayEvent::Menu(id) if id == "quit" => return app.quit(),
                TrayEvent::Clicked => open = true,
                TrayEvent::Menu(id) if id == "open" => open = true,
                TrayEvent::Menu(id) => {
                    let id = uuid::Uuid::parse_str(&id).unwrap();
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
                        State::Starting => {}
                    }
                }
                _ => {}
            }
        }
        if open {
            app.open_window(Window::MAIN, self.options());
        }
        let mut changed = false;
        for (id, status) in self.engine.as_ref().unwrap().events.try_iter() {
            let Some(entry) = self.config.networks.iter_mut().find(|e| e.net.id == id) else {
                continue;
            };
            let state_changed = entry.status.state != status.state;
            changed |= state_changed;
            if state_changed && app.is_window_visible(Window::MAIN) {
                let notice = match (&entry.status.state, &status.state) {
                    (_, State::Running) => Some((tr::connected(), false)),
                    (State::Starting, State::Stopped) => Some((tr::connection_failed(), true)),
                    (State::Running, State::Stopped) => Some((tr::disconnected(), false)),
                    _ => None,
                };
                if let Some((message, error)) = notice {
                    self.notices
                        .push((format!("{} · {message}", entry.net.name), error));
                }
            }
            entry.status = status;
        }
        if changed {
            self.refresh_tray();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        for (message, error) in self.notices.drain(..) {
            if error {
                ui.toast(message).danger().icon(lucide!(CIRCLE_ALERT));
            } else {
                success(ui, message);
            }
        }
        self.draw(ui);
    }
}
