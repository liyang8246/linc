use super::EasyTier;
use crate::i18n as tr;
use crate::i18n::Language;
use crate::{config, engine, icons::lucide};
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
    setting_row(ui, 39, icon, label, control);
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

fn version(ui: &mut Ui<'_>, label: &str, version: &str, hash: &str, url: &str) {
    setting(ui, lucide!(TAG), label, |ui| {
        ui.text(format_args!("v{version}-{hash}")).text_size(13);
        if ui
            .button("GitHub")
            .icon(lucide!(GITHUB))
            .icon_only()
            .ghost()
            .tooltip(url)
            .clicked()
        {
            linc_platform::open(url);
        }
    });
}

impl EasyTier {
    pub(super) fn preferences(&mut self, ui: &mut Ui<'_>) {
        let settings = &mut self.config.settings;
        let before = settings.clone();
        ui.column().w_fill().h_fill().px(16).py(10).children(|ui| {
            ui.scroll().w_fill().h_fill().gap(10).children(|ui| {
                ui.text(tr::general()).text_sm();
                group(ui, |ui| {
                    setting(ui, lucide!(LANGUAGES), tr::language(), |ui| {
                        ui.select(
                            &mut settings.language,
                            &[
                                (Language::System, tr::system()),
                                (Language::ZhCn, "简体中文"),
                                (Language::EnUs, "English"),
                            ],
                        )
                        .w(164);
                    });
                    divider(ui);
                    setting(ui, lucide!(MONITOR), tr::hostname(), |ui| {
                        let input = ui
                            .text_input(&mut self.hostname)
                            .placeholder(tr::hostname_hint())
                            .w(164)
                            .response();
                        if input.submitted() || input.lost_focus() {
                            settings.hostname = self.hostname.trim().to_owned();
                        }
                    });
                    #[cfg(windows)]
                    {
                        divider(ui);
                        setting(ui, lucide!(ROCKET), tr::launch(), |ui| {
                            ui.switch(&mut settings.launch, "");
                        });
                    }
                    divider(ui);
                    setting(ui, lucide!(MOON), tr::silent(), |ui| {
                        ui.switch(&mut settings.silent, "");
                    });
                });
                ui.text(tr::easytier_settings()).text_sm();
                group(ui, |ui| {
                    setting(ui, lucide!(SCROLL_TEXT), tr::log_level(), |ui| {
                        ui.select(&mut settings.log_level, &config::LogLevel::choices())
                            .w(164);
                    });
                    divider(ui);
                    setting(ui, lucide!(FILES), tr::log_count(), |ui| {
                        ui.select(
                            &mut settings.log_count,
                            &[
                                (1, "1"),
                                (3, "3"),
                                (5, "5"),
                                (10, "10"),
                                (20, "20"),
                                (30, "30"),
                            ],
                        )
                        .w(164);
                    });
                    divider(ui);
                    setting(ui, lucide!(FOLDER), tr::log_dir(), |ui| {
                        if ui.button(tr::open_folder()).outline().clicked() {
                            linc_platform::open(engine::log_dir());
                        }
                    });
                    divider(ui);
                    setting(ui, lucide!(TRASH_2), tr::clear_logs(), |ui| {
                        if ui.button(tr::clear_logs()).outline().clicked() {
                            ui.open_dialog("clear-logs");
                        }
                    });
                });
                ui.text(tr::about()).text_sm();
                group(ui, |ui| {
                    version(
                        ui,
                        tr::linc_version(),
                        env!("CARGO_PKG_VERSION"),
                        env!("LINC_HASH"),
                        "https://github.com/liyang8246/linc",
                    );
                    divider(ui);
                    version(
                        ui,
                        tr::easytier_version(),
                        easytier::VERSION.split('-').next().unwrap(),
                        env!("EASYTIER_HASH"),
                        "https://github.com/EasyTier/EasyTier",
                    );
                });
            });
        });

        if ui
            .alert_dialog("clear-logs", tr::clear_logs())
            .description(tr::clear_confirm())
            .confirm(tr::clear_logs())
            .danger()
            .confirmed()
        {
            engine::clear_logs();
            super::success(ui, tr::cleared());
        }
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
            let message = if self.config.settings.log_count != before.log_count {
                tr::restart()
            } else if self.config.settings.hostname != before.hostname {
                tr::reconnect()
            } else {
                tr::settings_saved()
            };
            super::success(ui, message);
        }
    }
}
