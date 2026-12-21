use super::{
    EasyTier, NetworkEntry, Page, SharedNetwork,
    settings::{divider, group, setting_row},
};
use crate::{config, engine, icons::lucide, theme};
use base64::prelude::*;
use config::P2p;
use cpui::t;
use cpui::{Style, Theme, Ui};

pub(super) struct NetworkForm {
    name: String,
    password: String,
    node: String,
    peers: AddressList,
    startup: bool,
    protocol: config::Protocol,
    encrypted: bool,
    advanced: bool,
    options: config::Switches,
    p2p: P2p,
    subnets: AddressList,
    exit_nodes: AddressList,
    routes: AddressList,
    mtu: String,
}

const PEER_PROTOCOLS: [(&str, &str); 11] = [
    ("tcp", "11010"),
    ("udp", "11010"),
    ("wg", "11011"),
    ("ws", "11011"),
    ("wss", "11012"),
    ("quic", "11012"),
    ("faketcp", "11013"),
    ("http", "80"),
    ("https", "443"),
    ("txt", ""),
    ("srv", ""),
];

enum AddressKind {
    Peer,
    Subnet,
    ExitNode,
    Route,
}

#[derive(Default)]
struct AddressList {
    lines: String,
    draft: Option<AddressDraft>,
    editing: bool,
}

struct AddressDraft {
    protocol: (&'static str, &'static str),
    host: String,
    port: String,
    prefix: String,
}

impl Default for NetworkForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            password: String::new(),
            node: String::new(),
            peers: AddressList {
                lines: "tcp://public.easytier.top:11010".into(),
                ..Default::default()
            },
            startup: false,
            protocol: config::Protocol::Auto,
            encrypted: true,
            advanced: false,
            options: config::Switches::default(),
            p2p: config::P2p::Auto,
            subnets: AddressList::default(),
            exit_nodes: AddressList::default(),
            routes: AddressList::default(),
            mtu: "1380".into(),
        }
    }
}

impl NetworkForm {
    pub(super) fn import_clipboard(&mut self, ui: &mut Ui<'_>) {
        if let Some(text) = ui.clipboard_text()
            && let Ok(json) = BASE64_STANDARD.decode(text.trim())
            && let Ok(shared) = serde_json::from_slice::<SharedNetwork>(&json)
            && !shared.name.trim().is_empty()
            && shared.name.chars().count() <= 32
            && shared.peers.iter().any(|peer| !peer.trim().is_empty())
        {
            self.name = shared.name;
            self.password = shared.secret;
            self.peers = AddressList::from_lines(&shared.peers);
        } else {
            super::failure(ui, t!("invalid-clipboard"));
        }
    }

    pub(super) fn from_network(net: &config::Network) -> Self {
        let draft = net.draft();
        Self {
            name: draft.name,
            password: draft.secret,
            node: draft.hostname,
            peers: AddressList::from_lines(&draft.peers),
            protocol: draft.protocol,
            startup: net.meta.startup,
            encrypted: draft.encrypted,
            advanced: false,
            options: draft.switches,
            p2p: draft.p2p,
            mtu: draft.mtu.to_string(),
            subnets: AddressList::from_lines(&draft.subnets),
            exit_nodes: AddressList::from_lines(&draft.exit_nodes),
            routes: AddressList::from_lines(&draft.routes),
        }
    }

    fn advanced_settings(&mut self, ui: &mut Ui<'_>) {
        let arrow = if self.advanced {
            lucide!(CHEVRON_DOWN)
        } else {
            lucide!(CHEVRON_RIGHT)
        };
        if ui
            .button(t!("advanced"))
            .icon(arrow)
            .small()
            .ghost()
            .clicked()
        {
            self.advanced = !self.advanced;
        }
        if !self.advanced {
            return;
        }
        group(ui, |ui| {
            let s = &mut self.options;
            let mut switches = [
                (
                    &mut s.latency_first,
                    t!("latency-first"),
                    t!("latency-hint"),
                ),
                (&mut s.magic_dns, t!("magic-dns"), t!("dns-hint")),
                (
                    &mut s.udp_broadcast_relay,
                    t!("relay-udp"),
                    t!("relay-hint"),
                ),
                (&mut s.bind_device, t!("physical"), t!("physical-hint")),
                (&mut s.disable_ipv6, t!("no-ipv6"), t!("ipv6-hint")),
                (&mut s.disable_upnp, t!("no-upnp"), t!("upnp-hint")),
                (&mut s.kcp_proxy, t!("kcp"), t!("kcp-hint")),
                (&mut s.quic_proxy, t!("quic"), t!("quic-hint")),
                (
                    &mut s.disable_tcp_hole_punching,
                    t!("no-tcp"),
                    t!("tcp-hint"),
                ),
                (
                    &mut s.disable_udp_hole_punching,
                    t!("no-udp"),
                    t!("udp-hint"),
                ),
                (&mut s.exit_node, t!("exit-node"), t!("exit-hint")),
                (
                    &mut s.multi_thread,
                    t!("multi-thread"),
                    t!("multi-thread-hint"),
                ),
            ];
            for (row, pair) in switches.chunks_mut(2).enumerate() {
                if row > 0 {
                    divider(ui);
                }
                ui.row().w_fill().h(42).gap(28).children(|ui| {
                    for (checked, label, hint) in pair {
                        ui.row().w_fill().children(|ui| {
                            let text = ui.text(&*label).text_size(13).response();
                            ui.tooltip(&text, &*hint);
                            ui.spacer();
                            ui.switch(checked, "");
                        });
                    }
                });
            }
            divider(ui);
            setting_row(ui, 42, lucide!(NETWORK), t!("p2p"), |ui| {
                let modes = [
                    (P2p::Auto, t!("auto")),
                    (P2p::Disabled, t!("disabled")),
                    (P2p::Only, t!("only")),
                    (P2p::Lazy, t!("lazy")),
                ];
                ui.select(&mut self.p2p, &modes).w(130);
            });
            divider(ui);
            setting_row(ui, 42, lucide!(WIFI), t!("protocol"), |ui| {
                ui.select(&mut self.protocol, &config::Protocol::choices())
                    .w(130);
            });
            divider(ui);
            setting_row(ui, 42, lucide!(RULER), "MTU", |ui| {
                ui.text_input(&mut self.mtu).w(130);
            });
        });
        group(ui, |ui| self.subnets.show(ui, AddressKind::Subnet));
        group(ui, |ui| self.exit_nodes.show(ui, AddressKind::ExitNode));
        group(ui, |ui| self.routes.show(ui, AddressKind::Route));
    }
}

impl AddressList {
    fn from_lines(lines: &[String]) -> Self {
        Self {
            lines: lines.join("\n"),
            ..Default::default()
        }
    }

    fn values(&self) -> Vec<String> {
        self.lines
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn add_button(&mut self, ui: &mut Ui<'_>, label: impl std::fmt::Display) {
        if ui
            .button(label)
            .icon(lucide!(PLUS, theme::ACCENT))
            .link()
            .small()
            .clicked()
        {
            self.draft = Some(AddressDraft {
                protocol: PEER_PROTOCOLS[0],
                host: String::new(),
                port: PEER_PROTOCOLS[0].1.into(),
                prefix: "24".into(),
            });
        }
    }

    fn confirm(&mut self, kind: AddressKind) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let address = draft.host.trim();
        let (protocol, default_port) = draft.protocol;
        if !self.lines.is_empty() && !self.lines.ends_with('\n') {
            self.lines.push('\n');
        }
        if matches!(kind, AddressKind::Subnet | AddressKind::Route) {
            self.lines.push_str(&format!("{address}/{}", draft.prefix));
        } else if matches!(kind, AddressKind::ExitNode) || address.contains("://") {
            self.lines.push_str(address);
        } else if default_port.is_empty() {
            self.lines.push_str(&format!("{protocol}://{address}"));
        } else {
            let (host, path) =
                address.split_at(address.find(['/', '?', '#']).unwrap_or(address.len()));
            self.lines
                .push_str(&format!("{protocol}://{host}:{}{path}", draft.port));
        }
        if matches!(kind, AddressKind::ExitNode) {
            debug_assert_eq!(self.lines.lines().last(), Some(address));
        }
    }

    fn show(&mut self, ui: &mut Ui<'_>, kind: AddressKind) {
        let subnet = matches!(kind, AddressKind::Subnet | AddressKind::Route);
        let peer = matches!(kind, AddressKind::Peer);
        let (title, icon, item, add_label, remove_label, placeholder) = match kind {
            AddressKind::Route => (
                t!("routes"),
                lucide!(SIGNPOST),
                lucide!(ROUTE),
                t!("add-route"),
                t!("remove-route"),
                t!("cidr"),
            ),
            AddressKind::Subnet => (
                t!("subnets"),
                lucide!(ROUTE),
                lucide!(NETWORK),
                t!("add-subnet"),
                t!("remove-subnet"),
                t!("cidr"),
            ),
            AddressKind::ExitNode => (
                t!("exit-nodes"),
                lucide!(CIRCLE_ARROW_UP_RIGHT_EXIT),
                lucide!(SERVER),
                t!("add-exit-node"),
                t!("remove-exit-node"),
                t!("exit-nodes-hint"),
            ),
            AddressKind::Peer => (
                t!("peers"),
                lucide!(GLOBE),
                lucide!(PLUG),
                t!("add-peer"),
                t!("remove-peer"),
                t!("peer-hint"),
            ),
        };
        let count = self.lines.lines().filter(|s| !s.trim().is_empty()).count();
        ui.row().w_fill().h(38).gap(9).children(|ui| {
            ui.image(icon).size(16, 16);
            ui.text(title).text_size(13);
            ui.spacer();
            if self.draft.is_some() {
                return;
            }
            if count > 2 && !self.editing {
                self.add_button(ui, &add_label);
            }
            if self.draft.is_some() {
                return;
            }
            let action = if self.editing { t!("done") } else { t!("bulk") };
            if ui.button(action).small().link().clicked() {
                self.editing = !self.editing;
            }
        });
        if self.editing {
            ui.textarea(&mut self.lines)
                .multiline(5)
                .w_fill()
                .h(110)
                .placeholder(placeholder);
            ui.container(Style::default().h(8));
            return;
        }

        let mut remove = None;
        if count > 0 {
            divider(ui);
            let height = match count {
                1 => 44,
                2 => 36,
                _ => 26,
            };
            let visible = if self.draft.is_some() { 3 } else { 5 };
            ui.scroll()
                .w_fill()
                .h(height * count.min(visible) as i32)
                .gap(0)
                .children(|ui| {
                    for (i, address) in self.lines.lines().enumerate() {
                        let address = address.trim();
                        if address.is_empty() {
                            continue;
                        }
                        ui.row().w_fill().h(height).gap(10).children(|ui| {
                            ui.image(item).size(16, 16);
                            ui.text(address).text_size(13).w_fill().truncate();
                            if ui
                                .button(&remove_label)
                                .icon(lucide!(X))
                                .icon_only()
                                .small()
                                .ghost()
                                .tooltip(&remove_label)
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                });
        }
        if let Some(index) = remove {
            self.lines = self
                .lines
                .lines()
                .enumerate()
                .filter_map(|(i, s)| (i != index).then_some(s))
                .collect::<Vec<_>>()
                .join("\n");
        }
        if count > 2 && self.draft.is_none() {
            return;
        }
        divider(ui);
        ui.row().w_fill().h(42).gap(8).children(|ui| {
            let Some(draft) = &mut self.draft else {
                return self.add_button(ui, &add_label);
            };
            let old_port = draft.protocol.1;
            let options = PEER_PROTOCOLS.map(|p| (p, p.0));
            if peer
                && ui
                    .combobox(&mut draft.protocol, &options)
                    .w(106)
                    .disabled(draft.host.contains("://"))
                    .changed()
                && draft.port == old_port
            {
                draft.port = draft.protocol.1.into();
            }
            let mut enter = ui
                .text_input(&mut draft.host)
                .w_fill()
                .placeholder(match kind {
                    AddressKind::Peer => t!("host"),
                    AddressKind::ExitNode => t!("ip"),
                    AddressKind::Subnet | AddressKind::Route => t!("subnet-hint"),
                })
                .autofocus()
                .submitted();
            let needs_port = peer && !draft.protocol.1.is_empty() && !draft.host.contains("://");
            if subnet {
                ui.text("/").muted();
                enter |= ui
                    .text_input(&mut draft.prefix)
                    .w(80)
                    .max_length(3)
                    .placeholder(t!("prefix"))
                    .submitted();
            } else if needs_port {
                enter |= ui
                    .text_input(&mut draft.port)
                    .w(80)
                    .max_length(5)
                    .placeholder(t!("port"))
                    .submitted();
            }
            let invalid = match kind {
                AddressKind::Subnet | AddressKind::Route => !matches!(
                    (
                        draft.host.trim().parse::<std::net::Ipv4Addr>(),
                        draft.prefix.parse::<u8>()
                    ),
                    (Ok(_), Ok(0..=32))
                ),
                AddressKind::ExitNode => draft.host.trim().parse::<std::net::IpAddr>().is_err(),
                AddressKind::Peer => {
                    draft.host.trim().is_empty()
                        || (needs_port && !matches!(draft.port.parse::<u16>(), Ok(1..)))
                }
            };
            let add = ui
                .button(&add_label)
                .icon(lucide!(PLUS, theme::ACCENT))
                .icon_only()
                .ghost()
                .small()
                .tooltip(&add_label)
                .disabled(invalid)
                .clicked();
            if ui
                .button(t!("cancel-add"))
                .icon(lucide!(X))
                .icon_only()
                .ghost()
                .small()
                .tooltip(t!("cancel-add"))
                .clicked()
            {
                self.draft = None;
            } else if !invalid && (enter || add) {
                self.confirm(kind);
            }
        });
    }
}

impl EasyTier {
    pub(super) fn network_form(&mut self, ui: &mut Ui<'_>) {
        let editing = self.page == Page::Network;
        let index = self.selected;
        let mut ask_delete = false;
        let submitted = {
            let form = if editing {
                &mut self.edit
            } else {
                &mut self.add
            };
            let mut submit = false;
            ui.column().w_fill().h_fill().gap(0).children(|ui| {
                ui.scroll().w_fill().h_fill().children(|ui| {
                    ui.column().w_fill().px(16).py(10).gap(10).children(|ui| {
                        ui.text(t!("general")).text_size(13);
                        group(ui, |ui| {
                            setting_row(ui, 42, lucide!(NETWORK), t!("name"), |ui| {
                                ui.text_input(&mut form.name)
                                    .placeholder(t!("name-hint"))
                                    .max_length(32)
                                    .w(326);
                            });
                            divider(ui);
                            setting_row(ui, 42, lucide!(KEY_ROUND), t!("password"), |ui| {
                                ui.text_input(&mut form.password)
                                    .password()
                                    .placeholder(t!("password-hint"))
                                    .w(326);
                            });
                            divider(ui);
                            setting_row(ui, 42, lucide!(MONITOR), t!("hostname"), |ui| {
                                ui.text_input(&mut form.node)
                                    .placeholder(t!("network-hostname-hint"))
                                    .w(326);
                            });
                            divider(ui);
                            setting_row(ui, 42, lucide!(ROCKET), t!("startup"), |ui| {
                                ui.switch(&mut form.startup, "");
                            });
                            if editing {
                                divider(ui);
                                setting_row(
                                    ui,
                                    42,
                                    lucide!(SHIELD_CHECK),
                                    t!("encryption"),
                                    |ui| {
                                        ui.switch(&mut form.encrypted, "");
                                    },
                                );
                            }
                        });
                        group(ui, |ui| form.peers.show(ui, AddressKind::Peer));
                        form.advanced_settings(ui);
                    });
                });
                divider(ui);
                ui.row()
                    .w_fill()
                    .h(46)
                    .px(16)
                    .gap(8)
                    .bg_surface()
                    .children(|ui| {
                        if editing {
                            let danger = Theme {
                                secondary: theme::DANGER_BG,
                                secondary_foreground: theme::DANGER_TEXT,
                                ..ui.theme()
                            };
                            ask_delete = ui.with_theme(danger, |ui| {
                                ui.button(t!("delete-network"))
                                    .icon(lucide!(TRASH, theme::DANGER_TEXT))
                                    .clicked()
                            });
                        }
                        ui.spacer();
                        if editing {
                            if ui.button(t!("cancel")).outline().clicked() {
                                self.page = Page::Devices;
                            }
                        } else if ui
                            .button(t!("import"))
                            .icon(lucide!(CLIPBOARD))
                            .outline()
                            .clicked()
                        {
                            form.import_clipboard(ui);
                        }
                        submit = ui
                            .button(if editing {
                                t!("save")
                            } else {
                                t!("add-network")
                            })
                            .icon(if editing {
                                lucide!(CHECK, theme::ON_ACCENT)
                            } else {
                                lucide!(PLUS, theme::ON_ACCENT)
                            })
                            .primary()
                            .disabled(
                                form.peers.draft.is_some()
                                    || form.routes.draft.is_some()
                                    || form.exit_nodes.draft.is_some()
                                    || form.subnets.draft.is_some()
                                    || form.name.trim().is_empty()
                                    || form.peers.lines.trim().is_empty(),
                            )
                            .clicked();
                    });
            });
            if submit {
                let Ok(mtu @ 1..) = form.mtu.trim().parse::<u16>() else {
                    return super::failure(ui, t!("invalid-mtu"));
                };
                let draft = config::NetworkDraft {
                    name: form.name.trim().to_string(),
                    secret: form.password.clone(),
                    hostname: form.node.trim().to_string(),
                    peers: form.peers.values(),
                    protocol: form.protocol,
                    encrypted: form.encrypted,
                    switches: form.options.clone(),
                    p2p: form.p2p,
                    mtu,
                    subnets: form.subnets.values(),
                    exit_nodes: form.exit_nodes.values(),
                    routes: form.routes.values(),
                };
                let net = if editing {
                    self.config.networks[index].net.with_draft(&draft)
                } else {
                    config::Network::new(
                        uuid::Uuid::new_v4(),
                        config::NetworkMeta {
                            startup: form.startup,
                        },
                        &draft,
                    )
                };
                match net {
                    Ok(mut net) => {
                        if editing {
                            net.meta.startup = form.startup;
                        }
                        Some(net)
                    }
                    Err(_) => {
                        return super::failure(ui, t!("invalid-network"));
                    }
                }
            } else {
                None
            }
        };

        if editing {
            if let Some(net) = submitted {
                if self.config.networks[index].status.state != engine::State::Stopped {
                    return super::failure(ui, t!("disconnect-first"));
                }
                if let Err(e) = net.save() {
                    return super::failure(ui, format_args!("{e:#}"));
                }
                self.config.networks[index].net = net;
                self.edit = NetworkForm::default();
                self.refresh_tray();
                self.page = Page::Devices;
                return;
            }
            if ask_delete {
                ui.open_dialog("delete-network");
            }
            let confirmed = ui
                .alert_dialog("delete-network", t!("delete-title"))
                .description(t!("delete-message"))
                .confirm(t!("delete"))
                .danger()
                .confirmed();
            if confirmed {
                if self.config.networks[index].status.state != engine::State::Stopped {
                    return super::failure(ui, t!("disconnect-first"));
                }
                if let Err(e) = self.config.networks[index].net.delete() {
                    return super::failure(ui, format_args!("{e:#}"));
                }
                self.config.networks.remove(index);
                self.edit = NetworkForm::default();
                if self.selected >= self.config.networks.len() {
                    self.selected = self.config.networks.len().saturating_sub(1);
                }
                self.page = Page::Devices;
                self.refresh_tray();
                super::success(ui, t!("network-deleted"));
            }
        } else if let Some(net) = submitted {
            if let Err(e) = net.save() {
                return super::failure(ui, format_args!("{e:#}"));
            }
            self.config.networks.push(NetworkEntry {
                net,
                status: engine::Status::default(),
            });
            self.add = NetworkForm::default();
            self.selected = self.config.networks.len() - 1;
            self.reveal_tab = true;
            self.page = Page::Devices;
            self.refresh_tray();
            super::success(ui, t!("network-added"));
        }
    }
}
