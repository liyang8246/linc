use super::{EasyTier, Page};
use crate::{engine, icons::lucide};
use cpui::{Color, Theme, Ui};

#[derive(Clone, Copy)]
enum Action {
    Select(usize),
    Page(Page),
}

pub(super) fn light_theme() -> Theme {
    Theme {
        border: Color::hex(0xe2e8f0),
        muted_foreground: Color::hex(0x64748b),
        ..Theme::light().with_accent(Color::hex(0x2563eb))
    }
}

fn format_rate(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B/s")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

impl EasyTier {
    pub(super) fn draw(&mut self, ui: &mut Ui<'_>) {
        #[cfg(all(windows, not(test)))]
        {
            static FRAME: std::sync::Once = std::sync::Once::new();
            FRAME.call_once(crate::platform::apply_frame);
        }
        if let Some(message) = self.pending_toast.take() {
            ui.toast(message);
        }
        let t = ui.theme();
        let panel = Color::hex(0xf8fafc);
        let mut action = None;
        ui.column().w_fill().h_fill().gap(0).children(|ui| {
            ui.row()
                .w_fill()
                .h(42)
                .px(10)
                .gap(4)
                .bg(panel)
                .drag_window()
                .children(|ui| {
                    ui.row().pr(6).children(|ui| {
                        ui.image(&self.logo).size(26, 26).alt("EasyTier");
                    });
                    for (index, entry) in self.networks.iter().enumerate() {
                        let dot = match &entry.status.state {
                            engine::State::Running => lucide!(DOT, 0x10b981),
                            engine::State::Starting => lucide!(DOT, 0xf59e0b),
                            engine::State::Failed(_) => lucide!(DOT, 0xef4444),
                            engine::State::Stopped => lucide!(DOT, 0x94a3b8),
                        };
                        let active = self.selected == index
                            && matches!(self.page, Page::Devices | Page::Network);
                        let tab_theme = Theme {
                            secondary: Color::hex(0xdbeafe),
                            secondary_foreground: t.accent,
                            foreground: Color::hex(0x475569),
                            control_height: 24.,
                            spacing: 3.,
                            font_size: 13.,
                            ..t
                        };
                        if ui.with_theme(tab_theme, |ui| {
                            let button = ui.button(entry.net.name.as_str()).icon(dot);
                            if active {
                                button.clicked()
                            } else {
                                button.ghost().clicked()
                            }
                        }) {
                            action = Some(Action::Select(index));
                        }
                    }
                    let action_theme = Theme {
                        secondary: Color::hex(0xe6efff),
                        control_height: 28.,
                        ..t
                    };
                    if ui.with_theme(action_theme, |ui| {
                        let add = ui.button("添加网络").icon_only().tooltip("添加网络");
                        if self.page == Page::Add {
                            add.icon(lucide!(PLUS, 0x2563eb)).clicked()
                        } else {
                            add.icon(lucide!(PLUS, 0x475569)).ghost().clicked()
                        }
                    }) {
                        action = Some(Action::Page(Page::Add));
                    }
                    ui.spacer();
                    if ui
                        .button("日志")
                        .icon(lucide!(SCROLL_TEXT, 0x475569))
                        .icon_only()
                        .ghost()
                        .tooltip("日志")
                        .clicked()
                    {
                        action = Some(Action::Page(Page::Logs));
                    }
                    let selected = self.page == Page::Settings;
                    if ui.with_theme(action_theme, |ui| {
                        let gear = ui.button("设置").icon_only().tooltip("设置");
                        if selected {
                            gear.icon(lucide!(SETTINGS, 0x2563eb)).clicked()
                        } else {
                            gear.icon(lucide!(SETTINGS, 0x475569)).ghost().clicked()
                        }
                    }) {
                        action = Some(Action::Page(Page::Settings));
                    }
                    if ui
                        .button("最小化")
                        .icon(lucide!(MINUS, 0x000000))
                        .icon_only()
                        .ghost()
                        .tooltip("最小化")
                        .clicked()
                    {
                        ui.minimize_window();
                    }
                    if ui
                        .button("关闭")
                        .icon(lucide!(X, 0x000000))
                        .icon_only()
                        .ghost()
                        .tooltip("关闭")
                        .clicked()
                    {
                        ui.close_window();
                    }
                });
            match self.page {
                Page::Add => ui.with_theme(
                    Theme {
                        control_height: 30.,
                        ..t
                    },
                    |ui| self.add_network(ui),
                ),
                Page::Settings => ui.with_theme(
                    Theme {
                        control_height: 30.,
                        ..t
                    },
                    |ui| self.preferences(ui),
                ),
                Page::Network => self.network_config(ui),
                Page::Logs => self.logs_page(ui),
                Page::Devices => self.devices_page(ui),
            }
            let (tx, rx) = self
                .networks
                .get(self.selected)
                .filter(|entry| matches!(entry.status.state, engine::State::Running))
                .map(|entry| (entry.status.tx_bps, entry.status.rx_bps))
                .unwrap_or((0, 0));
            ui.row()
                .w_fill()
                .h(28)
                .px(12)
                .gap(6)
                .bg(panel)
                .children(|ui| {
                    ui.image(lucide!(ARROW_UP)).size(16, 16);
                    ui.text(format_args!("上传 {}", format_rate(tx)))
                        .text_size(12)
                        .muted();
                    ui.image(lucide!(ARROW_DOWN)).size(16, 16);
                    ui.text(format_args!("下载 {}", format_rate(rx)))
                        .text_size(12)
                        .muted();
                    ui.spacer();
                    ui.text(format_args!("EasyTier v{}", easytier::VERSION))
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
                Action::Page(page) => {
                    self.page = page;
                    if page == Page::Logs {
                        self.reload_logs();
                    }
                }
            }
        }
    }
}
