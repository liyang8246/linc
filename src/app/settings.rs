use super::EasyTier;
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
}
