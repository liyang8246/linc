mod add;
mod devices;
mod settings;
mod view;

use crate::{
    config::{Config, NetworkEntry},
    engine::{Engine, State, Status},
};
use add::AddForm;
use cpui::{App, AppControl, Bitmap, Options, Ui};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Devices,
    Settings,
    Network,
    Add,
}

pub struct EasyTier {
    logo: Bitmap,
    add: AddForm,
    config: Config,
    selected: usize,
    page: Page,
    engine: Option<Engine>,
    pending_toast: Option<String>,
}

impl EasyTier {
    pub fn new(config: Config) -> Self {
        Self {
            logo: Bitmap::from_png(include_bytes!("../logo.png")).unwrap(),
            add: AddForm::default(),
            config,
            selected: 0,
            page: Page::Devices,
            engine: None,
            pending_toast: None,
        }
    }

    pub fn options(&self) -> Options {
        Options::new("EasyTier")
            .size(640, 480)
            .resizable(false)
            .decorations(false)
            .theme(view::light_theme())
            .icon(self.logo.clone())
    }

    fn connect(&mut self, index: usize) {
        let entry = &mut self.config.networks[index];
        self.engine.as_ref().unwrap().start_network(&entry.net);
        entry.status = Status {
            state: State::Starting,
            ..Default::default()
        };
    }

    fn disconnect(&mut self, index: usize) {
        let entry = &mut self.config.networks[index];
        self.engine.as_ref().unwrap().stop_network(entry.net.id);
        entry.status = Status::default();
    }
}

impl App for EasyTier {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.engine.is_none() {
            self.engine = Some(Engine::start(app.waker(), self.config.settings.log_level));
            for index in 0..self.config.networks.len() {
                if self.config.networks[index].net.startup {
                    self.connect(index);
                }
            }
        }
        for (id, status) in self.engine.as_ref().unwrap().events.try_iter() {
            let Some(entry) = self.config.networks.iter_mut().find(|e| e.net.id == id) else {
                continue;
            };
            if let State::Failed(error) = &status.state {
                self.pending_toast = Some(format!("{}: {error}", entry.net.name));
            }
            entry.status = status;
        }
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.draw(ui);
    }
}
