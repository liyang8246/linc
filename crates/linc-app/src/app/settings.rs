use super::EasyTier;
use crate::i18n::Language;
use crate::{config, engine, icons::lucide};
use anyhow::{Context, Result};
use cpui::t;
use cpui::{Bitmap, Style, Ui};
use linc_platform::{Native, Platform};

pub(super) fn group(ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>)) {
    let border = ui.theme().border;
    ui.column()
        .w_fill()
        .gap(0)
        .px(15)
        .py(4)
        .bg_surface()
        .border(1, border)
        .rounded_lg()
        .shadow_sm()
        .children(content);
}

pub(super) fn divider(ui: &mut Ui<'_>) {
    ui.container(
        Style::default()
            .w_fill()
            .h(1)
            .bg(ui.theme().border.alpha(0.65)),
    );
}

fn setting(
    ui: &mut Ui<'_>,
    icon: &Bitmap,
    label: impl std::fmt::Display,
    control: impl FnOnce(&mut Ui<'_>),
) {
    setting_row(ui, 42, icon, label, control);
}

pub(super) fn setting_row(
    ui: &mut Ui<'_>,
    height: i32,
    icon: &Bitmap,
    label: impl std::fmt::Display,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row().w_fill().h(height).gap(9).children(|ui| {
        ui.image(icon).size(16, 16);
        ui.text(label).text_size(13);
        ui.spacer();
        control(ui);
    });
}

fn version(ui: &mut Ui<'_>, label: impl std::fmt::Display, version: &str, hash: &str, url: &str) {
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
            open(ui, url);
        }
    });
}

fn open(ui: &mut Ui<'_>, target: impl AsRef<std::ffi::OsStr>) {
    if let Err(e) = Native::open(target.as_ref()) {
        super::failure(ui, format_args!("{}: {e}", t!("open-failed")));
    }
}

fn apply_changes(applied: &mut config::Settings, new: &config::Settings) -> Result<()> {
    if new.log_level != applied.log_level {
        easytier::common::log::set_file_level(new.log_level.easytier())
            .with_context(|| t!("log-level").to_string())?;
        applied.log_level = new.log_level;
    }
    if new.launch != applied.launch {
        Native::set_launch_at_login(new.launch).with_context(|| t!("launch-at-login").to_string())?;
        applied.launch = new.launch;
    }
    Ok(())
}

impl EasyTier {
    pub(super) fn preferences(&mut self, ui: &mut Ui<'_>) {
        let settings = &mut self.config.settings;
        let before = settings.clone();
        ui.scroll().w_fill().h_fill().children(|ui| {
            ui.column().w_fill().px(16).py(10).gap(10).children(|ui| {
                ui.text(t!("general-settings")).text_size(13);
                group(ui, |ui| {
                    setting(ui, lucide!(LANGUAGES), t!("language"), |ui| {
                        ui.select(
                            &mut settings.language,
                            &[
                                (Language::System, t!("follow-system").to_string()),
                                (Language::ZhCn, "简体中文".to_owned()),
                                (Language::EnUs, "English".to_owned()),
                                (Language::JaJp, "日本語".to_owned()),
                                (Language::KoKr, "한국어".to_owned()),
                            ],
                        )
                        .w(164);
                    });
                    divider(ui);
                    setting(ui, lucide!(MONITOR), t!("hostname"), |ui| {
                        let input = ui
                            .text_input(&mut self.hostname)
                            .placeholder(t!("hostname-hint"))
                            .w(164)
                            .response();
                        if input.submitted() || input.lost_focus() {
                            settings.hostname = self.hostname.trim().to_owned();
                        }
                    });
                    #[cfg(windows)]
                    {
                        divider(ui);
                        setting(ui, lucide!(ROCKET), t!("launch-at-login"), |ui| {
                            ui.switch(&mut settings.launch, "");
                        });
                    }
                    divider(ui);
                    setting(ui, lucide!(MOON), t!("silent-start"), |ui| {
                        ui.switch(&mut settings.silent, "");
                    });
                });
                ui.text(t!("easytier-settings")).text_size(13);
                group(ui, |ui| {
                    setting(ui, lucide!(SCROLL_TEXT), t!("log-level"), |ui| {
                        ui.select(&mut settings.log_level, &config::LogLevel::choices())
                            .w(164);
                    });
                    divider(ui);
                    setting(ui, lucide!(FILES), t!("log-files-to-keep"), |ui| {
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
                    setting(ui, lucide!(FOLDER), t!("log-dir"), |ui| {
                        if ui.button(t!("open-folder")).outline().clicked() {
                            match engine::log_dir() {
                                Ok(path) => open(ui, path),
                                Err(e) => {
                                    super::failure(ui, format_args!("{}: {e:#}", t!("open-failed")))
                                }
                            }
                        }
                    });
                    divider(ui);
                    setting(ui, lucide!(TRASH_2), t!("clear-logs"), |ui| {
                        if ui.button(t!("clear-logs")).outline().clicked() {
                            ui.open_dialog("clear-logs");
                        }
                    });
                });
                ui.text(t!("about")).text_size(13);
                group(ui, |ui| {
                    version(
                        ui,
                        t!("linc-version"),
                        env!("CARGO_PKG_VERSION"),
                        env!("LINC_HASH"),
                        "https://github.com/liyang8246/linc",
                    );
                    divider(ui);
                    version(
                        ui,
                        t!("easytier-version"),
                        super::easytier_version(),
                        env!("EASYTIER_HASH"),
                        "https://github.com/EasyTier/EasyTier",
                    );
                    divider(ui);
                    setting(ui, lucide!(HEART), t!("thanks"), |ui| {
                        let clicked = ui
                            .rich_text(|text| {
                                text.link("easytier", "https://easytier.cn/").underline();
                                text.text(" · ");
                                text.link("cpui", "https://cpui.io/").underline();
                                text.text(" · ");
                                text.link("wintun", "https://www.wintun.net/").underline();
                                text.text(" · ");
                                text.link("lucide", "https://lucide.dev/").underline();
                            })
                            .text_size(13)
                            .clicked_key();
                        if let Some(url) = clicked {
                            open(ui, url);
                        }
                    });
                });
            });
        });

        if ui
            .alert_dialog("clear-logs", t!("clear-logs"))
            .description(t!("clear-confirm"))
            .confirm(t!("clear-logs"))
            .danger()
            .confirmed()
        {
            match engine::clear_logs() {
                Ok(()) => super::success(ui, t!("logs-cleared")),
                Err(e) => super::failure(ui, format_args!("{}: {e:#}", t!("clear-logs-failed"))),
            }
        }
        if self.config.settings != before {
            let mut applied = before.clone();
            if let Err(e) =
                apply_changes(&mut applied, &self.config.settings).and_then(|_| self.config.save())
            {
                super::failure(ui, format_args!("{e:#}"));
                if let Err(e) = apply_changes(&mut applied, &before) {
                    super::failure(ui, format_args!("{}: {e:#}", t!("settings-rollback-failed")));
                }
                self.hostname = before.hostname.clone();
                self.config.settings = before;
                return;
            }
            if self.config.settings.language != before.language {
                self.config.settings.language.apply(ui);
                self.refresh_tray();
            }
        }
    }
}
