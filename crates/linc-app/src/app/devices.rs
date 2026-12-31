use super::{EasyTier, Page, SharedNetwork, settings::divider};
use crate::{
    config::NetworkEntry,
    engine,
    icons::{lucide, signal_icon},
    theme,
};
use base64::prelude::*;
use cpui::t;
use cpui::{Align, Sizing, Style, Theme, Ui};
use easytier::common::config::ConfigLoader as _;
use easytier::proto::common::NatType;

const ROW_H: f32 = 46.0;
const ROUTE_ROW_H: f32 = 43.0;
const NAME_W: i32 = 192;
const ROUTE_TARGET_W: i32 = 192;
const ROUTE_LINK_W: i32 = 64;
const ROUTE_LATENCY_W: i32 = 65;
const DEVICE_WIDTHS: [i32; 4] = [136, 76, 52, 104];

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
    let [ip_w, link_w, signal_w, speed_w] = DEVICE_WIDTHS;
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
                        ui.row().w(NAME_W).gap(6).children(|ui| {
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

fn table_tabs(
    ui: &mut Ui<'_>,
    width: i32,
    show_routes: &mut bool,
    count: usize,
    route_count: usize,
) {
    let t = ui.theme();
    let base = Theme {
        control_height_sm: 32.,
        font_size_sm: 12.,
        ..t
    };
    let mut device_clicked = false;
    let mut route_clicked = false;
    ui.row().w(width).h_fill().gap(10).children(|ui| {
        let device_theme = if *show_routes {
            Theme {
                accent: t.muted_foreground,
                accent_hover: t.accent,
                ..base
            }
        } else {
            Theme {
                accent: t.accent,
                accent_hover: t.accent,
                ..base
            }
        };
        let response = ui.with_theme(device_theme, |ui| {
            ui.button(format_args!("{} · {count}", t!("devices")))
                .link()
                .small()
                .response()
        });
        if *show_routes && response.hovered() {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        device_clicked = response.clicked();
        ui.container(Style::default().w(1).h(11).bg(t.border_strong));
        let route_theme = if *show_routes {
            Theme {
                accent: t.accent,
                accent_hover: t.accent,
                ..base
            }
        } else {
            Theme {
                accent: t.muted_foreground,
                accent_hover: t.accent,
                ..base
            }
        };
        let response = ui.with_theme(route_theme, |ui| {
            ui.button(format_args!("{} · {route_count}", t!("routes")))
                .link()
                .small()
                .response()
        });
        if !*show_routes && response.hovered() {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        route_clicked = response.clicked();
    });
    if device_clicked {
        *show_routes = false;
    } else if route_clicked {
        *show_routes = true;
    }
}

fn table_header(ui: &mut Ui<'_>, show_routes: &mut bool, count: usize, route_count: usize) {
    let t = ui.theme();
    ui.row()
        .w_fill()
        .px(16)
        .gap(0)
        .h(40)
        .rounded_t_lg()
        .bg(t.muted.alpha(0.5))
        .children(|ui| {
            let left_w = if *show_routes { ROUTE_TARGET_W } else { NAME_W };
            table_tabs(ui, left_w, show_routes, count, route_count);
            if *show_routes {
                ui.text(t!("link-type"))
                    .w(ROUTE_LINK_W)
                    .text_align(Align::Center)
                    .text_size(12)
                    .muted();
                ui.text(t!("link-path"))
                    .w(Sizing::FILL)
                    .text_align(Align::Center)
                    .text_size(12)
                    .muted();
                ui.row()
                    .w(ROUTE_LATENCY_W)
                    .pr(6)
                    .justify_end()
                    .children(|ui| {
                        ui.text(t!("latency")).text_size(12).muted();
                    });
            } else {
                for (label, width) in [
                    (t!("virtual-ip"), DEVICE_WIDTHS[0]),
                    (t!("link-type"), DEVICE_WIDTHS[1]),
                    (t!("signal"), DEVICE_WIDTHS[2]),
                    (t!("network-speed"), DEVICE_WIDTHS[3]),
                ] {
                    ui.text(label)
                        .w(width)
                        .text_align(Align::Center)
                        .text_size(12)
                        .muted();
                }
                ui.spacer();
                ui.text(t!("details")).text_size(12).muted();
            }
        });
}

fn route_row(
    ui: &mut Ui<'_>,
    status: &engine::Status,
    peer: &engine::Peer,
    address: &str,
    subnet: bool,
    latency_first: bool,
) {
    let t = ui.theme();
    let r = &peer.route;
    let (next, hops, ms) = match (
        latency_first,
        r.next_hop_peer_id_latency_first,
        r.cost_latency_first,
        r.path_latency_latency_first,
    ) {
        (true, Some(next), Some(hops), Some(ms)) => (next, hops, ms),
        _ => (r.next_hop_peer_id, r.cost, r.path_latency),
    };
    let relay = hops > 1;
    divider(ui);
    let row = ui
        .row()
        .w_fill()
        .h(ROUTE_ROW_H)
        .px(16)
        .gap(0)
        .hover(|s| s.bg(t.accent.alpha(0.04)));
    row.children(|ui| {
        ui.row().w(ROUTE_TARGET_W).gap(8).children(|ui| {
            let icon = if subnet {
                lucide!(NETWORK, theme::ACCENT)
            } else {
                lucide!(MONITOR)
            };
            ui.image(icon).size(15, 15);
            ui.text(address)
                .text_size(13)
                .tabular_nums(true)
                .truncate_middle()
                .tooltip(address);
        });
        ui.row().w(ROUTE_LINK_W).justify_center().children(|ui| {
            let (icon, label) = if relay {
                (lucide!(GRAPH_PATH, theme::WARNING), t!("relay"))
            } else {
                (lucide!(SPLINE, theme::SUCCESS), t!("direct"))
            };
            ui.image(icon).size(15, 15).alt(&label);
        });
        ui.row()
            .w(Sizing::FILL)
            .min_w(0)
            .gap(8)
            .justify_center()
            .children(|ui| {
                ui.text(t!("local-device")).text_size(12).muted();
                ui.image(lucide!(ARROW_RIGHT, theme::INACTIVE)).size(15, 15);
                if relay {
                    let hop = next_hop_name(status, next);
                    ui.text(&hop)
                        .text_size(12)
                        .text_color(theme::WARNING_TEXT)
                        .truncate();
                    ui.image(lucide!(ARROW_RIGHT, theme::INACTIVE)).size(15, 15);
                }
                ui.text(&peer.name).text_size(13).truncate();
            });
        ui.row()
            .w(ROUTE_LATENCY_W)
            .pr(6)
            .gap(3)
            .justify_end()
            .children(|ui| {
                if ms > 0 {
                    ui.text(ms).text_size(13).tabular_nums(true);
                    ui.text("ms").text_size(12).muted();
                } else {
                    ui.image(lucide!(MINUS)).size(16, 16);
                }
            });
    });
}

fn devices(ui: &mut Ui<'_>, entry: &NetworkEntry, show_routes: &mut bool, overlay_open: &mut bool) {
    let status = &entry.status;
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

    let mut main = Vec::new();
    let mut more = Vec::new();
    for peer in &status.peers {
        if peer.overlay || peer.is_server() {
            more.push(peer);
        } else {
            main.push(peer);
        }
    }
    more.sort_by_key(|peer| peer.overlay);
    let count = main.len() + 1;
    let mut routes = Vec::new();
    for peer in &status.peers {
        if let Some(ip) = &peer.ipv4 {
            routes.push((peer, format!("{ip}/32"), false));
        }
        for cidr in &peer.route.proxy_cidrs {
            routes.push((peer, cidr.clone(), true));
        }
    }
    routes.sort_by_key(|(_, _, subnet)| !*subnet);
    let route_count = routes.len();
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
    ui.column()
        .w_fill()
        .gap(0)
        .bg_surface()
        .border(1, t.border)
        .rounded_lg()
        .shadow_sm()
        .children(|ui| {
            table_header(ui, show_routes, count, route_count);
            if *show_routes {
                let body_h = (route_count.max(1) as f32 * (ROUTE_ROW_H + separator)).min(max_body);
                ui.key("routes", |ui| {
                    let body = ui.scroll().w_fill().h(body_h).gap(0).rounded_b_lg();
                    body.children(|ui| {
                        if route_count == 0 {
                            divider(ui);
                            ui.row()
                                .w_fill()
                                .h(ROUTE_ROW_H)
                                .justify_center()
                                .children(|ui| {
                                    ui.text(t!("routes-empty")).text_size(13).muted();
                                });
                        }
                        let latency_first = entry.net.config.get_flags().latency_first;
                        for (peer, address, subnet) in &routes {
                            route_row(ui, status, peer, address, *subnet, latency_first);
                        }
                    });
                });
                return;
            }
            let body_h = (count as f32 * (ROW_H + separator) + more_h).min(max_body);
            let body = ui.scroll().w_fill().h(body_h).gap(0).rounded_b_lg();
            body.children(|ui| {
                device_row(ui, status, None);
                for peer in main {
                    device_row(ui, status, Some(peer));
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
            devices(ui, entry, &mut self.show_routes, &mut self.overlay_open);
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
