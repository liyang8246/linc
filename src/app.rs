mod add;
mod devices;
mod logs;
mod settings;
#[cfg(test)]
mod tests;
mod view;

use crate::{config, engine, platform};
use add::AddForm;
use cpui::{App, AppControl, Bitmap, Options, Ui};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Devices,
    Settings,
    Network,
    Add,
    Logs,
}

struct Paths {
    config: PathBuf,
    log_dir: PathBuf,
    log_file: PathBuf,
}

struct NetworkEntry {
    net: config::Network,
    status: engine::Status,
}

struct EasyTier {
    logo: Bitmap,
    add: AddForm,
    networks: Vec<NetworkEntry>,
    selected: usize,
    page: Page,
    settings: config::Settings,
    paths: Option<Paths>,
    engine: Option<engine::Engine>,
    events: Option<Receiver<engine::Event>>,
    engine_started: bool,
    log_text: String,
    pending_toast: Option<String>,
}

pub fn run() -> Result<(), cpui::Error> {
    platform::ensure_elevated();
    let config_path = config::config_path();
    let (loaded, warning) = config::load(&config_path);
    let log_dir = config::log_dir();
    let log_file = log_dir.join("easytier.log");
    let mut app = EasyTier::new(
        loaded,
        Paths {
            config: config_path,
            log_dir,
            log_file,
        },
    );
    if warning.is_some() {
        app.pending_toast = warning;
    }
    let options = Options::new("EasyTier")
        .size(640, 480)
        .resizable(false)
        .decorations(false)
        .theme(view::light_theme())
        .icon(app.logo.clone());
    cpui::run(options, app)
}

impl EasyTier {
    fn new(config: config::Config, paths: Paths) -> Self {
        Self {
            logo: Bitmap::from_png(include_bytes!("../logo.png")).unwrap(),
            add: AddForm::default(),
            networks: config
                .networks
                .into_iter()
                .map(|net| NetworkEntry {
                    net,
                    status: engine::Status::default(),
                })
                .collect(),
            selected: 0,
            page: Page::Devices,
            settings: config.settings,
            paths: Some(paths),
            engine: None,
            events: None,
            engine_started: false,
            log_text: String::new(),
            pending_toast: None,
        }
    }

    fn persist(&mut self) {
        let Some(paths) = &self.paths else {
            return;
        };
        let config = config::Config {
            networks: self
                .networks
                .iter()
                .map(|entry| entry.net.clone())
                .collect(),
            settings: self.settings.clone(),
        };
        if let Err(error) = config::save(&paths.config, &config) {
            self.pending_toast = Some(error);
        }
    }

    fn connect(&mut self, index: usize) {
        let Some(entry) = self.networks.get_mut(index) else {
            return;
        };
        entry.status = engine::Status {
            state: engine::State::Starting,
            ..Default::default()
        };
        if let Some(engine) = &self.engine {
            engine.start_network(&entry.net);
        }
    }

    fn disconnect(&mut self, index: usize) {
        let Some(entry) = self.networks.get_mut(index) else {
            return;
        };
        if let Some(engine) = &self.engine {
            engine.stop_network(&entry.net.id);
        }
        entry.status = engine::Status::default();
    }

    fn restart(&mut self, index: usize) {
        // 引擎的 Start 会先删掉同 id 的旧实例，再按新配置重建。
        self.connect(index);
    }

    fn active(&self, index: usize) -> bool {
        self.networks.get(index).is_some_and(|entry| {
            matches!(
                entry.status.state,
                engine::State::Starting | engine::State::Running
            )
        })
    }
}

impl App for EasyTier {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if !self.engine_started {
            self.engine_started = true;
            if let Some(paths) = &self.paths {
                let (engine, events) = engine::Engine::start(
                    app.waker(),
                    paths.log_dir.clone(),
                    self.settings.log_level,
                );
                self.engine = Some(engine);
                self.events = Some(events);
                let startup: Vec<usize> = self
                    .networks
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.net.startup)
                    .map(|(index, _)| index)
                    .collect();
                for index in startup {
                    self.connect(index);
                }
            }
        }

        let mut incoming = Vec::new();
        if let Some(events) = &self.events {
            while let Ok(event) = events.try_recv() {
                incoming.push(event);
            }
        }
        for event in incoming {
            match event {
                engine::Event::Notice(message) => self.pending_toast = Some(message),
                engine::Event::Snapshot(entries) => {
                    for (id, status) in entries {
                        let Some(entry) = self.networks.iter_mut().find(|entry| entry.net.id == id)
                        else {
                            continue;
                        };
                        let newly_failed = matches!(
                            (&entry.status.state, &status.state),
                            (_, engine::State::Failed(_))
                        ) && entry.status.state != status.state;
                        if newly_failed && let engine::State::Failed(error) = &status.state {
                            self.pending_toast = Some(format!("{}: {error}", entry.net.name));
                        }
                        entry.status = status;
                    }
                }
            }
        }
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.draw(ui);
    }
}
