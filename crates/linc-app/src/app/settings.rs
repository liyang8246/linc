use super::EasyTier;
use crate::i18n as tr;
use crate::i18n::Language;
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
            #[cfg(windows)]
            group(ui, |ui| {
                setting(ui, lucide!(ROCKET), tr::launch(), |ui| {
                    ui.switch(&mut self.config.settings.launch, "");
                });
            });
            group(ui, |ui| {
                setting(ui, lucide!(SCROLL_TEXT), tr::log_level(), |ui| {
                    ui.select(
                        &mut self.config.settings.log_level,
                        &config::LogLevel::choices(),
                    )
                    .w(164);
                });
            });
            group(ui, |ui| {
                setting(ui, lucide!(LANGUAGES), tr::language(), |ui| {
                    ui.select(
                        &mut self.config.settings.language,
                        &[
                            (Language::System, tr::system()),
                            (Language::ZhCn, "简体中文"),
                            (Language::EnUs, "English"),
                        ],
                    )
                    .w(164);
                });
            });
        });

        if self.config.settings != before {
            if self.config.settings.launch != before.launch {
                linc_platform::set_launch_at_login(self.config.settings.launch);
            }
            if self.config.settings.language != before.language {
                self.config.settings.language.apply();
                ui.set_locale(crate::i18n::locale());
                self.refresh_tray();
            }
            if self.config.settings.log_level != before.log_level {
                easytier::common::log::set_file_level(self.config.settings.log_level.easytier())
                    .unwrap();
            }
            self.config.save();
            super::success(ui, tr::settings_saved());
        }
    }
}
