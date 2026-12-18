use super::{EasyTier, Page, SharedNetwork, view::PANEL};
use crate::{
    engine,
    icons::{lucide, signal_icon},
};
use base64::prelude::*;
use cpui::{Color, Style, Theme, Ui};

#[derive(Clone, Copy)]
enum ToolsAction {
    None,
    Config,
    Share,
}

fn network_tools(ui: &mut Ui<'_>, startup: &mut bool, connected: bool) -> ToolsAction {
    let t = ui.theme();
    let tools = Theme {
        radius: 0.,
        control_height: 30.,
        foreground: t.muted_foreground,
        ..t
    };
    let mut action = ToolsAction::None;
    ui.row()
        .gap(0)
        .w(if connected { 63 } else { 94 })
        .h(32)
        .bg(t.surface)
        .border(1, t.border)
        .rounded(6)
        .overflow_hidden()
        .children(|ui| {
            ui.with_theme(
                Theme {
                    foreground: t.accent,
                    secondary: Color::hex(0xeff6ff),
                    ..tools
                },
                |ui| {
                    let rocket = if *startup {
                        lucide!(ROCKET, 0x2563eb)
                    } else {
                        lucide!(ROCKET)
                    };
                    ui.toggle(startup, "开机自启")
                        .icon(rocket)
                        .icon_only()
                        .tooltip("开机自启");
                },
            );
            ui.with_theme(tools, |ui| {
                if !connected {
                    ui.container(Style::default().w(1).h(30).bg(t.border));
                    if ui
                        .button("网络配置")
                        .icon(lucide!(SETTINGS_2))
                        .icon_only()
                        .ghost()
                        .tooltip("网络配置")
                        .clicked()
                    {
                        action = ToolsAction::Config;
                    }
                }
                ui.container(Style::default().w(1).h(30).bg(t.border));
                if ui
                    .button("分享网络")
                    .icon(lucide!(SHARE_2))
                    .icon_only()
                    .ghost()
                    .tooltip("分享网络")
                    .clicked()
                {
                    action = ToolsAction::Share;
                }
            });
        });
    action
}

fn devices(ui: &mut Ui<'_>, status: &engine::Status) {
    let t = ui.theme();
    if !matches!(status.state, engine::State::Running) {
        ui.column()
            .w_fill()
            .h_fill()
            .justify_center()
            .items_center()
            .gap(12)
            .children(|ui| {
                ui.image(lucide!(UNPLUG, 0x94a3b8, 34)).size(34, 34);
                ui.text("连接网络后可查看设备").text_size(13).muted();
            });
        return;
    }

    enum Kind {
        Local,
        Server,
        Device,
    }
    struct Row {
        name: String,
        ip: String,
        local: bool,
        kind: Kind,
        cost: i32,
        latency_ms: Option<u64>,
    }
    let mut rows = vec![Row {
        name: status
            .hostname
            .clone()
            .unwrap_or_else(|| "本机".to_string()),
        ip: status.ipv4.clone().unwrap_or_else(|| "—".to_string()),
        local: true,
        kind: Kind::Local,
        cost: 0,
        latency_ms: None,
    }];
    for peer in &status.peers {
        let kind = if peer.is_server() {
            Kind::Server
        } else {
            Kind::Device
        };
        rows.push(Row {
            name: peer.name.clone(),
            ip: peer.ipv4.clone().unwrap_or_else(|| "—".to_string()),
            local: false,
            kind,
            cost: peer.cost,
            latency_ms: peer.latency_ms,
        });
    }

    let [name_w, ip_w, link_w] = [220, 140, 120];
    let count = rows.len();
    let row_h = 46.0;
    let separator = 1.0;
    let max_body =
        (ui.window_size().1 - 42.0 - 28.0 - 20.0 - 72.0 - 10.0 - 40.0).max(row_h + separator);
    let body_h = (rows.len() as f32 * (row_h + separator)).min(max_body);
    ui.column()
        .w_fill()
        .h(40.0 + body_h)
        .gap(0)
        .border(1, t.border)
        .rounded(12)
        .overflow_hidden()
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(16)
                .gap(0)
                .h(40)
                .bg(PANEL)
                .children(|ui| {
                    ui.text(format_args!("设备 · {count}"))
                        .w(name_w)
                        .text_size(12)
                        .muted();
                    ui.text("虚拟 IP").w(ip_w).text_size(12).muted();
                    ui.text("连接方式").w(link_w).text_size(12).muted();
                    ui.text("信号").text_size(12).muted();
                });
            ui.scroll().w_fill().h(body_h).gap(0).children(|ui| {
                for row in rows {
                    ui.container(Style::default().w_fill().h(1).bg(t.border));
                    ui.row().w_fill().h(row_h).px(16).gap(0).children(|ui| {
                        ui.row().w(name_w).gap(6).children(|ui| {
                            let icon = match row.kind {
                                Kind::Local => lucide!(MONITOR),
                                Kind::Server => lucide!(SERVER),
                                Kind::Device => lucide!(LAPTOP),
                            };
                            ui.image(icon).size(16, 16);
                            ui.text(row.name).text_size(13);
                            if row.local {
                                ui.badge("本机").primary();
                            }
                        });
                        ui.text(row.ip).w(ip_w).text_size(13);
                        if row.local {
                            ui.text("—").w(link_w);
                            ui.text("—");
                        } else {
                            let (symbol, label, color, rgb) = if row.cost <= 1 {
                                (
                                    lucide!(SPLINE, 0x059669),
                                    "直连",
                                    Color::hex(0x059669),
                                    0x059669,
                                )
                            } else {
                                (
                                    lucide!(GRAPH_PATH, 0xd97706),
                                    "中继",
                                    Color::hex(0xd97706),
                                    0xd97706,
                                )
                            };
                            ui.row().w(link_w).gap(6).children(|ui| {
                                ui.image(symbol).size(16, 16);
                                ui.text(label).text_size(13).text_color(color);
                            });
                            let level = row
                                .latency_ms
                                .map(|ms| {
                                    if ms <= 30 {
                                        4
                                    } else if ms <= 80 {
                                        3
                                    } else if ms <= 150 {
                                        2
                                    } else {
                                        1
                                    }
                                })
                                .unwrap_or(0);
                            ui.stack().children(|ui| {
                                ui.image(lucide!(SIGNAL, 0xe2e8f0)).size(16, 16);
                                ui.image(signal_icon(level, rgb)).size(16, 16);
                            });
                        }
                        ui.spacer();
                        ui.image(lucide!(CHEVRON_RIGHT)).size(16, 16);
                    });
                }
            });
        });
}

impl EasyTier {
    pub(super) fn devices_page(&mut self, ui: &mut Ui<'_>) {
        if self.config.networks.is_empty() {
            let border = ui.theme().border;
            let mut open_add = false;
            ui.column().w_fill().h_fill().p(10).gap(10).children(|ui| {
                ui.column()
                    .w_fill()
                    .h_fill()
                    .justify_center()
                    .items_center()
                    .gap(12)
                    .border(1, border)
                    .rounded(12)
                    .children(|ui| {
                        ui.image(lucide!(NETWORK, 0x94a3b8, 34)).size(34, 34);
                        ui.text("还没有网络").text_size(13).muted();
                        if ui.button("添加网络").primary().clicked() {
                            open_add = true;
                        }
                    });
            });
            if open_add {
                self.page = Page::Add;
            }
            return;
        }

        let index = self.selected.min(self.config.networks.len() - 1);
        let startup = self.config.networks[index].net.startup;
        let mut connect = false;
        let mut disconnect = false;
        let mut open_config = false;
        let mut share = false;

        ui.column().w_fill().h_fill().p(10).gap(10).children(|ui| {
            let t = ui.theme();
            let entry = &mut self.config.networks[index];
            ui.row()
                .w_fill()
                .h(72)
                .px(16)
                .gap(8)
                .bg(PANEL)
                .border(1, t.border.alpha(0.65))
                .rounded(12)
                .children(|ui| {
                    ui.column().w(140).gap(4).children(|ui| {
                        ui.text(entry.net.name.as_str())
                            .text_size(16)
                            .font_semibold();
                        match &entry.status.state {
                            engine::State::Running => {
                                let peers = &entry.status.peers;
                                if let Some(ms) = peers.iter().filter_map(|p| p.latency_ms).min() {
                                    ui.badge(format_args!("已连接 · {ms}ms")).success();
                                } else {
                                    ui.badge("已连接").success();
                                }
                            }
                            engine::State::Starting => {
                                ui.badge("连接中").warning();
                            }
                            engine::State::Stopped => {
                                ui.badge("未连接");
                            }
                        }
                    });
                    ui.container(Style::default().w(1).h(40).bg(t.border));
                    ui.column().px(10).gap(2).children(|ui| {
                        ui.text("本机虚拟 IP").text_size(12).muted();
                        let ip = entry.status.ipv4.clone().unwrap_or_else(|| "—".to_string());
                        ui.row().gap(4).children(|ui| {
                            ui.text(ip.as_str()).text_size(16).font_semibold();
                            let has_ip = entry.status.ipv4.is_some();
                            if ui
                                .button("复制 IP")
                                .icon(lucide!(COPY))
                                .icon_only()
                                .ghost()
                                .small()
                                .disabled(!has_ip)
                                .tooltip("复制 IP")
                                .clicked()
                            {
                                ui.copy_text(&ip);
                            }
                        });
                    });
                    ui.spacer();
                    let connected = matches!(entry.status.state, engine::State::Running);
                    match network_tools(ui, &mut entry.net.startup, connected) {
                        ToolsAction::Config => open_config = true,
                        ToolsAction::Share => share = true,
                        ToolsAction::None => {}
                    }
                    match &entry.status.state {
                        engine::State::Running => {
                            if ui
                                .button("断开连接")
                                .primary()
                                .icon(lucide!(POWER, 0xffffff))
                                .clicked()
                            {
                                disconnect = true;
                            }
                        }
                        engine::State::Starting => {
                            ui.button("连接中...")
                                .primary()
                                .icon(lucide!(POWER, 0xffffff))
                                .disabled(true);
                        }
                        _ => {
                            if ui
                                .button("连接网络")
                                .primary()
                                .icon(lucide!(POWER, 0xffffff))
                                .clicked()
                            {
                                connect = true;
                            }
                        }
                    }
                });
            devices(ui, &entry.status);
        });

        if open_config {
            self.page = Page::Network;
        }
        if share {
            let network = &self.config.networks[index].net;
            let shared = SharedNetwork {
                name: network.name.clone(),
                secret: network.secret.clone(),
                peers: network.peers.clone(),
            };
            ui.copy_text(BASE64_STANDARD.encode(serde_json::to_vec(&shared).unwrap()));
        }
        if connect {
            self.connect(index);
        }
        if disconnect {
            self.disconnect(index);
        }
        if startup != self.config.networks[index].net.startup {
            self.config.save();
        }
    }
}
