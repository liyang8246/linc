use super::{EasyTier, Page, SharedNetwork, settings::divider};
use crate::{
    engine,
    icons::{lucide, signal_icon},
    theme,
};
use base64::prelude::*;
use cpui::t;
use cpui::{Style, Theme, Ui};
use easytier::proto::common::NatType;

const ROW_H: f32 = 46.0;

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
    ui.container(Style::default().bg(t.border).rounded(6).p(1))
        .children(|ui| {
            ui.row()
                .gap(0)
                .w(if connected { 61 } else { 92 })
                .h(30)
                .bg(t.surface)
                .rounded(5)
                .overflow_hidden()
                .children(|ui| {
                    ui.with_theme(
                        Theme {
                            foreground: t.accent,
                            secondary: theme::SELECTED,
                            ..tools
                        },
                        |ui| {
                            let rocket = if *startup {
                                lucide!(ROCKET, theme::ACCENT)
                            } else {
                                lucide!(ROCKET)
                            };
                            ui.toggle(startup, t!("connect-on-startup"))
                                .icon(rocket)
                                .icon_only()
                                .tooltip(t!("connect-on-startup"));
                        },
                    );
                    ui.with_theme(tools, |ui| {
                        if !connected {
                            ui.container(Style::default().w(1).h(30).bg(t.border));
                            if ui
                                .button(t!("network-settings"))
                                .icon(lucide!(SETTINGS_2))
                                .icon_only()
                                .ghost()
                                .tooltip(t!("network-settings"))
                                .clicked()
                            {
                                action = ToolsAction::Config;
                            }
                        }
                        ui.container(Style::default().w(1).h(30).bg(t.border));
                        if ui
                            .button(t!("share-network"))
                            .icon(lucide!(SHARE_2))
                            .icon_only()
                            .ghost()
                            .tooltip(t!("share-network"))
                            .clicked()
                        {
                            action = ToolsAction::Share;
                        }
                    });
                });
        });
    action
}

fn format_bytes(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.;
        unit = next;
    }
    format!("{} {unit}", (value * 10.).round() / 10.)
}

fn latency_ms(peer: &engine::Peer) -> Option<u64> {
    peer.latency_ms
        .or_else(|| (peer.route.path_latency > 0).then_some(peer.route.path_latency as u64))
}

fn signal_level(ms: u64, loss_percent: u8) -> u64 {
    let penalty = match loss_percent {
        0 => 0,
        1..5 => 1,
        5..10 => 2,
        10..15 => 3,
        _ => 4,
    };
    4u64.saturating_sub(ms / 50 + penalty)
}

fn next_hop_name(status: &engine::Status, id: u32) -> String {
    status
        .peers
        .iter()
        .find(|p| p.route.peer_id == id)
        .map_or_else(|| id.to_string(), |p| p.name.clone())
}

fn device_details(ui: &mut Ui<'_>, status: &engine::Status, peer: Option<&engine::Peer>) {
    let node = &status.node;
    let (ip, stun, version) = match peer {
        Some(p) => (p.route.ipv4_addr, &p.route.stun_info, &p.route.version),
        None => (node.virtual_ipv4, &node.stun_info, &node.version),
    };
    ui.description_list().children(|list| {
        if let Some(ip) = ip {
            list.item(t!("virtual-ipv4")).text(ip);
        }
        if let Some(p) = peer
            && !p.route.proxy_cidrs.is_empty()
        {
            list.item(t!("proxied-subnets")).text(p.route.proxy_cidrs.join("\n"));
        }
        list.item(t!("link")).children(|ui| {
            ui.row().items_center().gap(6).children(|ui| {
                match peer {
                    None => {
                        ui.badge(t!("local-device")).primary();
                    }
                    Some(p) if p.route.cost == 1 => {
                        let label = if p.protocols.is_empty() {
                            t!("direct").to_string()
                        } else {
                            p.protocols.clone()
                        };
                        ui.badge(label)
                            .success()
                            .icon(lucide!(SPLINE, theme::SUCCESS));
                    }
                    Some(_) => {
                        ui.badge(t!("relay"))
                            .warning()
                            .icon(lucide!(GRAPH_PATH, theme::WARNING));
                    }
                }
                if let Some(stun) = stun {
                    ui.badge(match stun.udp_nat_type() {
                        NatType::Unknown => t!("nat-unknown"),
                        NatType::OpenInternet => t!("nat-public-ip"),
                        NatType::NoPat => t!("nat-no-pat"),
                        NatType::FullCone => t!("nat-full-cone"),
                        NatType::Restricted => t!("nat-address-restricted"),
                        NatType::PortRestricted => t!("nat-port-restricted"),
                        NatType::Symmetric => t!("nat-symmetric"),
                        NatType::SymUdpFirewall => t!("nat-symmetric-firewall"),
                        NatType::SymmetricEasyInc => t!("nat-symmetric-inc"),
                        NatType::SymmetricEasyDec => t!("nat-symmetric-dec"),
                    });
                }
            });
        });
        if let Some(p) = peer {
            if p.route.cost > 1 {
                list.item(t!("next-hop"))
                    .text(next_hop_name(status, p.route.next_hop_peer_id));
            }
            let latency = latency_ms(p);
            if latency.is_some() || p.loss_percent.is_some() {
                list.item(t!("connection-quality")).children(|ui| {
                    ui.row().gap(10).children(|ui| {
                        if let Some(ms) = latency {
                            ui.text(format_args!("{} {ms} ms", t!("latency")))
                                .text_size(13);
                        }
                        if let Some(loss) = p.loss_percent {
                            ui.text(format_args!("{} {loss}%", t!("packet-loss")))
                                .text_size(13);
                        }
                    });
                });
            }
            for (label, bytes, rate) in [
                (t!("upload"), p.tx_bytes, p.tx_bps),
                (t!("download"), p.rx_bytes, p.rx_bps),
            ] {
                if let Some(bytes) = bytes {
                    list.item(label).text(format_args!(
                        "{} · {}",
                        format_bytes(bytes),
                        super::view::format_rate(rate)
                    ));
                }
            }
        }
        list.item(t!("core-version")).text(version);
    });
}

fn device_row(ui: &mut Ui<'_>, status: &engine::Status, peer: Option<&engine::Peer>) {
    let t = ui.theme();
    let [name_w, ip_w, link_w, signal_w, speed_w] = [192, 136, 76, 52, 104];
    let (id, name, ip, icon) = match peer {
                        Some(p) => (
                            p.route.peer_id,
                            p.name.clone(),
                            &p.ipv4,
                            if p.is_server() {
                                lucide!(SERVER)
                            } else {
                                lucide!(LAPTOP)
                            },
                        ),
                        None => (
                            status.node.peer_id,
                            if status.node.hostname.is_empty() {
                                t!("local-device").to_string()
                            } else {
                                status.node.hostname.clone()
                            },
                            &status.ipv4,
                            lucide!(MONITOR),
                        ),
    };
    divider(ui);
    let row = ui.row().w_fill().h(ROW_H).px(16).gap(0);
    row.hover(|s| s.bg(t.accent.alpha(0.04))).children(|ui| {
                        ui.row().w(name_w).gap(6).children(|ui| {
                            ui.image(icon).size(16, 16);
                            ui.text(name).text_size(13).truncate();
                            if peer.is_none() {
                                ui.badge(t!("local-device")).primary();
                            } else if peer.is_some_and(|p| p.is_public) {
                                ui.badge(t!("public-peer"));
                            }
                            if peer.is_some_and(|p| p.overlay) {
                                ui.badge(t!("derp"));
                            }
                        });
                        ui.row().w(ip_w).justify_center().children(|ui| {
                            if let Some(ip) = ip {
                                let copy = ui
                                    .with_theme(
                                        Theme {
                                            muted: cpui::Color::hex(0xe6edf6),
                                            ..t
                                        },
                                        |ui| ui.button(ip).small().ghost().response(),
                                    );
                                if copy.hovered() {
                                    ui.set_cursor(cpui::CursorIcon::Pointer);
                                }
                                if copy.clicked() {
                                    ui.copy_text(ip);
                                    super::success(ui, t!("ip-copied"));
                                }
                            } else {
                                ui.image(lucide!(MINUS)).size(16, 16);
                            }
                        });
                        if let Some(row) = peer {
                            let (symbol, label) = if row.route.cost <= 1 {
                                (lucide!(SPLINE, theme::SUCCESS), t!("direct"))
                            } else {
                                (lucide!(GRAPH_PATH, theme::WARNING), t!("relay"))
                            };
                            ui.row().w(link_w).justify_center().children(|ui| {
                                let (_, link) = ui.row().p(4).children_with_response(|ui| {
                                    ui.image(symbol).size(16, 16).alt(&label);
                                });
                                if row.route.cost > 1 {
                                    let hop = next_hop_name(status, row.route.next_hop_peer_id);
                                    ui.tooltip(&link, format_args!("{label} · {hop}"));
                                } else if row.protocols.is_empty() {
                                    ui.tooltip(&link, &label);
                                } else {
                                    ui.tooltip(&link, format_args!("{label} · {}", row.protocols));
                                }
                            });
                            let latency = latency_ms(row);
                            let level = latency.map_or(0, |ms| {
                                signal_level(ms, row.loss_percent.unwrap_or_default())
                            });
                            ui.row().w(signal_w).justify_center().children(|ui| {
                                let (_, signal) = ui.stack().children_with_response(|ui| {
                                    let empty = match level {
                                        3 | 2 => lucide!(SIGNAL, theme::WARNING_BG),
                                        0 | 1 => lucide!(SIGNAL, theme::DANGER_BG),
                                        _ => lucide!(SIGNAL, theme::BORDER),
                                    };
                                    ui.image(empty).size(16, 16);
                                    ui.image(signal_icon(level)).size(16, 16);
                                });
                                match (latency, row.loss_percent) {
                                    (Some(ms), Some(loss)) => {
                                        ui.tooltip(&signal, format_args!("{ms}ms · {loss}%"));
                                    }
                                    (Some(ms), None) => ui.tooltip(&signal, format_args!("{ms}ms")),
                                    (None, Some(loss)) => {
                                        ui.tooltip(&signal, format_args!("{loss}%"))
                                    }
                                    (None, None) => {}
                                }
                            });
                        } else {
                            for width in [link_w, signal_w] {
                                ui.row().w(width).justify_center().children(|ui| {
                                    ui.image(lucide!(MINUS)).size(16, 16);
                                });
                            }
                        }
                        let speed = match peer {
                            Some(p) => p.tx_bps.saturating_add(p.rx_bps),
                            None => status.tx_bps.saturating_add(status.rx_bps),
                        };
                        ui.text(super::view::format_rate(speed))
                            .w(speed_w)
                            .text_align(cpui::Align::Center)
                            .tabular_nums(true)
                            .text_size(13);
                        ui.spacer();
                        ui.key((status.node.peer_id, id), |ui| {
                            let (_, info) = ui
                                .row()
                                .p(4)
                                .rounded(6)
                                .hover(|s| s.bg(t.secondary))
                                .children_with_response(|ui| {
                                    ui.image(lucide!(INFO))
                                        .size(16, 16)
                                        .alt(t!("device-details"));
                                });
                            ui.hover_card(&info)
                                .side(cpui::Side::Left)
                                .align(cpui::Align::Center)
                                .children(|ui| device_details(ui, status, peer));
                        });
    });
}

fn devices(ui: &mut Ui<'_>, status: &engine::Status, overlay_open: &mut bool) {
    let t = ui.theme();
    if !matches!(
        status.state,
        engine::State::Running | engine::State::Stopping
    ) {
        ui.column()
            .w_fill()
            .h_fill()
            .justify_center()
            .items_center()
            .gap(12)
            .children(|ui| {
                ui.image(lucide!(MONITOR_SMARTPHONE, theme::INACTIVE, 36))
                    .size(36, 36);
                ui.text(t!("devices-empty")).text_size(13).muted();
            });
        return;
    }

    let [name_w, ip_w, link_w, signal_w, speed_w] = [192, 136, 76, 52, 104];
    let mut main = vec![None];
    let mut more = Vec::new();
    for peer in &status.peers {
        if peer.overlay || peer.is_server() {
            more.push(peer);
        } else {
            main.push(Some(peer));
        }
    }
    more.sort_by_key(|peer| peer.overlay);
    let count = main.len();
    let separator = 1.0;
    let max_body =
        (ui.window_size().1 - 42.0 - 28.0 - 20.0 - 72.0 - 10.0 - 40.0).max(ROW_H + separator);
    let more_h = if more.is_empty() {
        0.0
    } else if *overlay_open {
        (ROW_H + separator) * more.len() as f32 + 36.0 + separator
    } else {
        36.0 + separator
    };
    let body_h = (count as f32 * (ROW_H + separator) + more_h).min(max_body);
    ui.column()
        .w_fill()
        .h(40.0 + body_h)
        .gap(0)
        .bg_surface()
        .border(1, t.border)
        .rounded_lg()
        .shadow_sm()
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(16)
                .gap(0)
                .h(40)
                .rounded_t_lg()
                .bg(t.muted.alpha(0.5))
                .children(|ui| {
                    ui.text(format_args!("{} · {count}", t!("devices")))
                        .w(name_w)
                        .text_size(12)
                        .muted();
                    for (label, width) in [
                        (t!("virtual-ip"), ip_w),
                        (t!("link-type"), link_w),
                        (t!("signal"), signal_w),
                        (t!("network-speed"), speed_w),
                    ] {
                        ui.text(label)
                            .w(width)
                            .text_align(cpui::Align::Center)
                            .text_size(12)
                            .muted();
                    }
                    ui.spacer();
                    ui.text(t!("details")).text_size(12).muted();
                });
            let body = ui.scroll().w_fill().h(body_h).gap(0).rounded_b_lg();
            body.children(|ui| {
                for peer in main {
                    device_row(ui, status, peer);
                }
                if !more.is_empty() {
                    divider(ui);
                    let (_, row) = ui
                        .row()
                        .w_fill()
                        .h(36)
                        .px(16)
                        .gap(6)
                        .hover(|s| s.bg(t.accent.alpha(0.04)))
                        .children_with_response(|ui| {
                            let arrow = if *overlay_open {
                                lucide!(CHEVRON_DOWN)
                            } else {
                                lucide!(CHEVRON_RIGHT)
                            };
                            ui.image(arrow).size(16, 16);
                            ui.text(t!("other-devices")).text_size(13);
                        });
                    if row.hovered() {
                        ui.set_cursor(cpui::CursorIcon::Pointer);
                    }
                    if row.clicked() {
                        *overlay_open = !*overlay_open;
                    }
                    if *overlay_open {
                        for peer in more {
                            device_row(ui, status, Some(peer));
                        }
                    }
                }
            });
        });
}

impl EasyTier {
    pub(super) fn devices_page(&mut self, ui: &mut Ui<'_>) {
        if self.config.networks.is_empty() {
            ui.column()
                .w_fill()
                .h_fill()
                .justify_center()
                .items_center()
                .gap(24)
                .children(|ui| {
                    ui.row().gap(10).children(|ui| {
                        ui.image(&self.logo).size(44, 44).alt("Linc");
                        ui.text("Linc").text_size(28).font_semibold();
                    });
                    ui.column().gap(10).items_center().children(|ui| {
                        if ui
                            .button(t!("add-network"))
                            .icon(lucide!(PLUS, theme::ON_ACCENT))
                            .primary()
                            .w(140)
                            .clicked()
                        {
                            self.page = Page::Add;
                        }
                        ui.text(t!("or")).text_size(13).muted();
                        if ui
                            .button(t!("import-clipboard"))
                            .icon(lucide!(CLIPBOARD))
                            .outline()
                            .w(140)
                            .clicked()
                        {
                            self.add.import_clipboard(ui);
                            self.page = Page::Add;
                        }
                    });
                });
            return;
        }

        let index = self.selected.min(self.config.networks.len() - 1);
        let startup = self.config.networks[index].net.meta.startup;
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
                .bg_surface()
                .border(1, t.border)
                .rounded_lg()
                .shadow_sm()
                .children(|ui| {
                    ui.column().w(140).gap(4).children(|ui| {
                        ui.text(entry.net.name())
                            .text_size(16)
                            .font_semibold()
                            .truncate();
                        match &entry.status.state {
                            engine::State::Running => {
                                let peers = &entry.status.peers;
                                if let Some(ms) = peers
                                    .iter()
                                    .filter(|p| !p.overlay && !p.is_server())
                                    .filter_map(|p| p.latency_ms)
                                    .min()
                                {
                                    ui.badge(format_args!("{} · {ms} ms", t!("connected")))
                                        .success();
                                } else {
                                    ui.badge(t!("connected")).success();
                                }
                            }
                            engine::State::Starting => {
                                ui.badge(t!("starting")).warning();
                            }
                            engine::State::Stopping => {
                                ui.badge(t!("disconnecting")).warning();
                            }
                            engine::State::Stopped => {
                                ui.badge(t!("stopped"));
                            }
                        }
                    });
                    ui.container(Style::default().w(1).h(40).bg(t.border));
                    ui.column().px(10).gap(2).children(|ui| {
                        ui.text(t!("local-ip")).text_size(12).muted();
                        let ip = entry.status.ipv4.as_deref();
                        ui.row().gap(4).children(|ui| {
                            if let Some(ip) = ip {
                                ui.text(ip).text_size(16).font_semibold();
                            } else {
                                ui.image(lucide!(MINUS)).size(16, 16);
                            }
                            if ui
                                .button("")
                                .icon(lucide!(COPY))
                                .aria_label(t!("copy-ip"))
                                .tooltip(t!("copy-ip"))
                                .ghost()
                                .small()
                                .icon_only()
                                .disabled(ip.is_none())
                                .clicked()
                                && let Some(ip) = ip
                            {
                                ui.copy_text(ip);
                                super::success(ui, t!("ip-copied"));
                            }
                        });
                    });
                    ui.spacer();
                    let connected = entry.status.state != engine::State::Stopped;
                    match network_tools(ui, &mut entry.net.meta.startup, connected) {
                        ToolsAction::Config => open_config = true,
                        ToolsAction::Share => share = true,
                        ToolsAction::None => {}
                    }
                    match &entry.status.state {
                        engine::State::Running => {
                            if ui
                                .button(t!("disconnect"))
                                .primary()
                                .icon(lucide!(POWER, theme::ON_ACCENT))
                                .clicked()
                            {
                                disconnect = true;
                            }
                        }
                        engine::State::Starting => {
                            ui.button(t!("connecting"))
                                .primary()
                                .icon(lucide!(POWER, theme::ON_ACCENT))
                                .disabled(true);
                        }
                        engine::State::Stopping => {
                            ui.button(t!("disconnecting"))
                                .primary()
                                .icon(lucide!(POWER, theme::ON_ACCENT))
                                .disabled(true);
                        }
                        _ => {
                            if ui
                                .button(t!("connect"))
                                .primary()
                                .icon(lucide!(POWER, theme::ON_ACCENT))
                                .clicked()
                            {
                                connect = true;
                            }
                        }
                    }
                });
            devices(ui, &entry.status, &mut self.overlay_open);
        });

        if open_config {
            self.edit = super::NetworkForm::from_network(&self.config.networks[index].net);
            self.page = Page::Network;
        }
        if share {
            let network = &self.config.networks[index].net;
            let shared = SharedNetwork {
                name: network.name(),
                secret: network.secret(),
                peers: network.peers(),
                public_derp: network.meta.public_derp,
            };
            let bytes = match serde_json::to_vec(&shared) {
                Ok(bytes) => bytes,
                Err(e) => return super::failure(ui, format_args!("{}: {e}", t!("share-config-failed"))),
            };
            ui.copy_text(BASE64_STANDARD.encode(bytes));
            super::success(ui, t!("share-config-copied"));
        }
        if connect {
            self.connect(index);
            self.refresh_tray();
        }
        if disconnect {
            self.disconnect(index);
        }
        if startup != self.config.networks[index].net.meta.startup {
            if let Err(e) = self.config.networks[index].net.save() {
                self.config.networks[index].net.meta.startup = startup;
                return super::failure(ui, format_args!("{e:#}"));
            }
        }
    }
}
