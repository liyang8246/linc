use super::{EasyTier, Page};
use crate::{config, icons::lucide};
use cpui::{Bitmap, Style, Ui};

pub(super) fn group(ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>)) {
    let border = ui.theme().border;
    ui.column()
        .w_fill()
        .gap(0)
        .px(15)
        .py(1)
        .border(1, border)
        .rounded(10)
        .children(content);
}

pub(super) fn divider(ui: &mut Ui<'_>) {
    ui.container(Style::default().w_fill().h(1).bg(ui.theme().border));
}

fn setting(ui: &mut Ui<'_>, icon: &Bitmap, label: &str, control: impl FnOnce(&mut Ui<'_>)) {
    setting_row(ui, 47, icon, label, control);
}

pub(super) fn setting_row(
    ui: &mut Ui<'_>,
    height: i32,
    icon: &Bitmap,
    label: &str,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row().w_fill().h(height).gap(9).children(|ui| {
        ui.image(icon).size(16, 16);
        ui.text(label).text_size(13);
        ui.spacer();
        control(ui);
    });
}

impl EasyTier {
    pub(super) fn preferences(&mut self, ui: &mut Ui<'_>) {
        let before = self.config.settings;
        ui.column().w_fill().h_fill().p(16).gap(16).children(|ui| {
            group(ui, |ui| {
                setting(ui, lucide!(ROCKET), "开机启动 Linc", |ui| {
                    ui.switch(&mut self.config.settings.launch, "");
                });
            });
            group(ui, |ui| {
                setting(ui, lucide!(SCROLL_TEXT), "日志级别", |ui| {
                    ui.select(&mut self.config.settings.log_level, &config::LogLevel::ALL)
                        .w(164);
                });
            });
        });

        if self.config.settings != before {
            if self.config.settings.log_level != before.log_level {
                easytier::common::log::set_file_level(self.config.settings.log_level.easytier())
                    .unwrap();
            }
            self.config.save();
        }
    }

    pub(super) fn network_config(&mut self, ui: &mut Ui<'_>) {
        if self.config.networks.is_empty() {
            self.page = Page::Devices;
            return;
        }
        let index = self.selected.min(self.config.networks.len() - 1);
        let net = &self.config.networks[index].net;
        let before = (net.protocol, net.encrypted, net.startup);
        let mut back = false;
        let mut ask_delete = false;
        ui.column().w_fill().h_fill().px(20).gap(0).children(|ui| {
            ui.row().h(50).gap(6).children(|ui| {
                if ui
                    .button("返回")
                    .icon(lucide!(ARROW_LEFT))
                    .icon_only()
                    .ghost()
                    .tooltip("返回")
                    .clicked()
                {
                    back = true;
                }
                let net = &mut self.config.networks[index].net;
                ui.text(net.name.as_str()).font_semibold().text_size(15);
                ui.text("网络配置").muted().text_size(12);
            });
            let net = &mut self.config.networks[index].net;
            group(ui, |ui| {
                setting(ui, lucide!(WIFI), "首选协议", |ui| {
                    ui.select(&mut net.protocol, &config::Protocol::ALL).w(130);
                });
                divider(ui);
                setting(ui, lucide!(ROCKET), "开机自动连接", |ui| {
                    ui.switch(&mut net.startup, "");
                });
                divider(ui);
                setting(ui, lucide!(SHIELD_CHECK), "数据加密", |ui| {
                    ui.switch(&mut net.encrypted, "");
                });
            });
            ui.container(Style::default().h(16));
            group(ui, |ui| {
                ui.row().w_fill().h(47).gap(9).children(|ui| {
                    ui.spacer();
                    if ui
                        .button("删除网络")
                        .icon(lucide!(X, 0xdc2626))
                        .danger()
                        .small()
                        .clicked()
                    {
                        ask_delete = true;
                    }
                });
            });
        });

        if back {
            self.page = Page::Devices;
            return;
        }
        if ask_delete {
            ui.open_dialog("delete-network");
        }
        let confirmed = ui
            .alert_dialog("delete-network", "删除网络？")
            .description(format_args!(
                "将删除「{}」并断开连接，此操作无法撤销。",
                self.config.networks[index].net.name
            ))
            .confirm("删除")
            .danger()
            .confirmed();
        if confirmed {
            self.disconnect(index);
            self.config.networks.remove(index);
            if self.selected >= self.config.networks.len() {
                self.selected = self.config.networks.len().saturating_sub(1);
            }
            self.page = Page::Devices;
            self.config.save();
            ui.toast("已删除网络");
            return;
        }
        let entry = &self.config.networks[index];
        let net = &entry.net;
        if before != (net.protocol, net.encrypted, net.startup) {
            self.config.save();
            if (before.0, before.1) != (net.protocol, net.encrypted)
                && matches!(
                    entry.status.state,
                    super::State::Starting | super::State::Running
                )
            {
                self.connect(index);
                ui.toast("配置已更新，正在重新连接");
            }
        }
    }
}
