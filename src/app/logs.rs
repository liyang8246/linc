use super::{EasyTier, Page};
use crate::icons::lucide;
use cpui::Ui;

impl EasyTier {
    pub(super) fn reload_logs(&mut self) {
        let Some(paths) = &self.paths else {
            self.log_text = "（测试模式未启用日志）".into();
            return;
        };
        match std::fs::read(&paths.log_file) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let lines: Vec<&str> = text.lines().collect();
                let start = lines.len().saturating_sub(200);
                self.log_text = lines[start..].join("\n");
            }
            Err(error) => {
                self.log_text = format!("无法读取 {}: {error}", paths.log_file.display());
            }
        }
    }

    pub(super) fn logs_page(&mut self, ui: &mut Ui<'_>) {
        let log_path = self
            .paths
            .as_ref()
            .map(|paths| paths.log_file.display().to_string())
            .unwrap_or_default();
        let mut back = false;
        let mut refresh = false;
        let mut copy = false;
        ui.column()
            .w_fill()
            .h_fill()
            .px(20)
            .py(8)
            .gap(8)
            .children(|ui| {
                ui.row().h(42).gap(6).children(|ui| {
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
                    ui.text("日志").font_semibold().text_size(15);
                    ui.spacer();
                    if ui.button("刷新").small().clicked() {
                        refresh = true;
                    }
                    if ui.button("复制路径").small().clicked() {
                        copy = true;
                    }
                });
                ui.text(log_path.as_str())
                    .text_size(12)
                    .muted()
                    .w_fill()
                    .truncate();
                ui.textarea(&mut self.log_text)
                    .multiline(8)
                    .read_only()
                    .w_fill()
                    .h(330);
            });
        if back {
            self.page = Page::Devices;
        }
        if refresh {
            self.reload_logs();
            ui.request_repaint();
        }
        if copy {
            ui.copy_text(&log_path);
            ui.toast("已复制日志路径");
        }
    }
}
