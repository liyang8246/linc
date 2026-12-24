use super::{EasyTier, Page, settings::divider};
use crate::{engine, icons::lucide, theme};
use cpui::t;
use cpui::{Style, Theme, Ui};
use linc_platform::{Native, Platform};

#[derive(Clone, Copy)]
enum Action {
    Select(usize),
    Page(Page),
    Update,
}

pub(super) fn format_rate(bytes: u64) -> String {
    let (value, unit) = rate_parts(bytes);
    format!("{value} {unit}")
}

fn rate_parts(bytes: u64) -> (String, &'static str) {
    const UNITS: [&str; 3] = ["B/s", "KB/s", "MB/s"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        (bytes.to_string(), UNITS[0])
    } else {
        (format!("{value:.2}"), UNITS[unit])
    }
}

impl EasyTier {
    pub(super) fn draw(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        if std::mem::take(&mut self.reapply_frame) {
            Native::apply_frame(theme::rgb8(t.border_strong));
        }
        let mut action = None;
        ui.column().w_fill().h_fill().gap(0).children(|ui| {
            let (_, title_bar) = ui
                .row()
                .w_fill()
                .h(41)
                .px(10)
                .gap(4)
                .bg_surface()
                .children_with_response(|ui| {
                    let bar = Theme {
                        secondary: theme::SELECTED,
                        secondary_foreground: t.accent,
                        foreground: t.secondary_foreground,
                        control_height: 28.,
                        ..t
                    };
                    ui.row().pr(6).children(|ui| {
                        ui.image(&self.logo).size(26, 26).alt("Linc");
                    });
                    ui.scroll()
                        .flex_row()
                        .w_fill()
                        .min_w(0)
                        .h_fill()
                        .items_center()
                        .gap(4)
                        .children(|ui| {
                            for (index, entry) in self.config.networks.iter().enumerate() {
                                let dot = match &entry.status.state {
                                    engine::State::Running => lucide!(DOT, theme::SUCCESS),
                                    engine::State::Starting | engine::State::Stopping => {
                                        lucide!(DOT, theme::WARNING)
                                    }
                                    engine::State::Stopped => lucide!(DOT, theme::INACTIVE),
                                };
                                let active = self.selected == index
                                    && matches!(self.page, Page::Devices | Page::Network);
                                let tab_theme = Theme {
                                    control_height: 26.,
                                    spacing: 3.,
                                    font_size: 13.,
                                    ..bar
                                };
                                if ui.with_theme(tab_theme, |ui| {
                                    let button = ui
                                        .button(format_args!("{}\u{2004}", entry.net.name()))
                                        .icon(dot);
                                    let tab =
                                        if active { button } else { button.ghost() }.response();
                                    if tab.clicked() || (active && self.reveal_tab) {
                                        ui.scroll_into_view(&tab);
                                        self.reveal_tab = false;
                                    }
                                    tab.clicked()
                                }) {
                                    action = Some(Action::Select(index));
                                }
                            }
                            if ui.with_theme(bar, |ui| {
                                let add = ui
                                    .button(t!("add-network"))
                                    .icon_only()
                                    .tooltip(t!("add-network"));
                                if self.page == Page::Add {
                                    add.icon(lucide!(PLUS, theme::ACCENT)).clicked()
                                } else {
                                    add.icon(lucide!(PLUS, theme::TEXT_SECONDARY))
                                        .ghost()
                                        .clicked()
                                }
                            }) {
                                action = Some(Action::Page(Page::Add));
                            }
                        });
                    if let Some(update) = &self.update
                        && ui.with_theme(bar, |ui| {
                            ui.button(t!("update-available"))
                                .icon_only()
                                .tooltip(format_args!("{} {}", t!("update-available"), update.tag))
                                .icon(lucide!(CIRCLE_ARROW_UP, theme::SUCCESS))
                                .ghost()
                                .clicked()
                        })
                    {
                        action = Some(Action::Update);
                    }
                    let selected = self.page == Page::Settings;
                    if ui.with_theme(bar, |ui| {
                        let gear = ui
                            .button(t!("settings"))
                            .icon_only()
                            .tooltip(t!("settings"));
                        if selected {
                            gear.icon(lucide!(SETTINGS, theme::ACCENT)).clicked()
                        } else {
                            gear.icon(lucide!(SETTINGS, theme::TEXT_SECONDARY))
                                .ghost()
                                .clicked()
                        }
                    }) {
                        action = Some(Action::Page(Page::Settings));
                    }
                    if ui.with_theme(bar, |ui| {
                        ui.button(t!("minimize"))
                            .icon(lucide!(MINUS, theme::TEXT_SECONDARY))
                            .icon_only()
                            .ghost()
                            .tooltip(t!("minimize"))
                            .clicked()
                    }) {
                        ui.minimize_window();
                    }
                    let close = Theme {
                        muted: theme::DANGER_BG_HOVER,
                        ..bar
                    };
                    let label = t!("close-hint");
                    let response = ui.with_theme(close, |ui| {
                        ui.button(&label)
                            .icon(lucide!(X, theme::TEXT_SECONDARY))
                            .icon_only()
                            .ghost()
                            .tooltip(&label)
                            .response()
                    });
                    if response.clicked() {
                        ui.close_window();
                    } else if response.secondary_clicked() {
                        ui.quit();
                    }
                });
            if title_bar.pressed() {
                ui.drag_window();
            }
            divider(ui);
            let page = (self.page, self.selected);
            if ui.local_mut(page, || true, std::mem::take) {
                ui.animate(page, 0.);
            }
            let shown = ui.animate(page, 1.);
            let form = Theme {
                control_height: 30.,
                ..t
            };
            ui.column()
                .fill()
                .opacity(0.5 + 0.5 * shown)
                .offset(0, 16. * (1. - shown))
                .children(|ui| match self.page {
                    Page::Add | Page::Network => ui.with_theme(form, |ui| self.network_form(ui)),
                    Page::Settings => ui.with_theme(form, |ui| self.preferences(ui)),
                    Page::Devices => self.devices_page(ui),
                });
            divider(ui);
            let (tx, rx) = self
                .config
                .networks
                .iter()
                .filter(|entry| matches!(entry.status.state, engine::State::Running))
                .fold((0u64, 0u64), |(tx, rx), entry| {
                    (
                        tx.saturating_add(entry.status.tx_bps),
                        rx.saturating_add(entry.status.rx_bps),
                    )
                });
            ui.row()
                .w_fill()
                .h(27)
                .px(12)
                .gap(6)
                .bg_surface()
                .children(|ui| {
                    let rate = |ui: &mut Ui<'_>, bytes| {
                        let (value, unit) = rate_parts(bytes);
                        ui.row().gap(3).children(|ui| {
                            ui.text(value).text_size(13).tabular_nums(true);
                            ui.text(unit).text_size(12).muted();
                        });
                    };
                    ui.image(lucide!(ARROW_UP, theme::ACCENT))
                        .size(14, 14)
                        .alt(t!("upload"));
                    rate(ui, tx);
                    ui.container(Style::default().w(1).h(12).bg(t.border));
                    ui.image(lucide!(ARROW_DOWN, theme::SUCCESS))
                        .size(14, 14)
                        .alt(t!("download"));
                    rate(ui, rx);
                    ui.spacer();
                    ui.text(format_args!(
                        "Linc v{} · EasyTier v{}",
                        env!("CARGO_PKG_VERSION"),
                        super::easytier_version()
                    ))
                    .text_size(12)
                    .muted();
                });
        });
        if let Some(action) = action {
            match action {
                Action::Select(index) => {
                    self.selected = index;
                    self.page = Page::Devices;
                }
                Action::Page(page) => self.page = page,
                Action::Update => {
                    if let Some(update) = &self.update
                        && let Err(error) = Native::open(std::ffi::OsStr::new(&update.url))
                    {
                        self.errors.push(format!("{}: {error}", t!("open-failed")));
                    }
                }
            }
        }
    }
}
