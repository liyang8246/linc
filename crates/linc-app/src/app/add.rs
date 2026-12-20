use super::{
    EasyTier, NetworkEntry, Page, SharedNetwork,
    settings::{divider, group, setting_row},
};
use crate::i18n as tr;
use crate::{config, engine, icons::lucide};
use base64::prelude::*;
use config::P2p;
use cpui::{Style, Ui};
use easytier::common::config::NetworkConfigExt;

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
        let advanced = config::Advanced::default();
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
            options: advanced.switches,
            p2p: advanced.p2p,
            subnets: AddressList::default(),
            routes: AddressList::default(),
            mtu: advanced.mtu.to_string(),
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
            super::success(ui, tr::imported());
        } else {
            ui.toast(tr::invalid_clipboard())
                .danger()
                .icon(lucide!(CIRCLE_ALERT));
        }
    }

    pub(super) fn from_network(net: &config::Network) -> Self {
        Self {
            name: net.name.clone(),
            password: net.secret.clone(),
            node: net.hostname.clone(),
            peers: AddressList::from_lines(&net.peers),
            protocol: net.protocol,
            startup: net.startup,
            encrypted: net.encrypted,
            advanced: false,
            options: net.advanced.switches.clone(),
            p2p: net.advanced.p2p,
            mtu: net.advanced.mtu.to_string(),
            subnets: AddressList::from_lines(&net.advanced.subnets),
            routes: AddressList::from_lines(&net.advanced.routes),
        }
    }

    fn advanced_settings(&mut self, ui: &mut Ui<'_>) {
        let arrow = if self.advanced {
            lucide!(CHEVRON_DOWN)
        } else {
            lucide!(CHEVRON_RIGHT)
        };
        if ui
            .button(tr::advanced())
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
                    tr::latency_first(),
                    tr::latency_hint(),
                ),
                (&mut s.magic_dns, tr::magic_dns(), tr::dns_hint()),
                (
                    &mut s.udp_broadcast_relay,
                    tr::relay_udp(),
                    tr::relay_hint(),
                ),
                (&mut s.bind_device, tr::physical(), tr::physical_hint()),
                (&mut s.disable_ipv6, tr::no_ipv6(), tr::ipv6_hint()),
                (&mut s.disable_upnp, tr::no_upnp(), tr::upnp_hint()),
                (&mut s.kcp_proxy, tr::kcp(), tr::kcp_hint()),
                (&mut s.quic_proxy, tr::quic(), tr::quic_hint()),
                (
                    &mut s.disable_tcp_hole_punching,
                    tr::no_tcp(),
                    tr::tcp_hint(),
                ),
                (
                    &mut s.disable_udp_hole_punching,
                    tr::no_udp(),
                    tr::udp_hint(),
                ),
            ];
            for (row, pair) in switches.chunks_mut(2).enumerate() {
                if row > 0 {
                    divider(ui);
                }
                ui.row().w_fill().h(39).gap(28).children(|ui| {
                    for (checked, label, hint) in pair {
                        ui.row().w_fill().children(|ui| {
                            let text = ui.text(*label).text_size(13).response();
                            ui.tooltip(&text, *hint);
                            ui.spacer();
                            ui.switch(checked, "");
                        });
                    }
                });
            }
            divider(ui);
            setting_row(ui, 39, lucide!(NETWORK), tr::p2p(), |ui| {
                let modes = [
                    (P2p::Auto, tr::auto()),
                    (P2p::Disabled, tr::disabled()),
                    (P2p::Only, tr::only()),
                    (P2p::Lazy, tr::lazy()),
                ];
                ui.select(&mut self.p2p, &modes).w(130);
            });
            divider(ui);
            setting_row(ui, 39, lucide!(WIFI), tr::protocol(), |ui| {
                ui.select(&mut self.protocol, &config::Protocol::choices())
                    .w(130);
            });
            divider(ui);
            setting_row(ui, 39, lucide!(RULER), "MTU", |ui| {
                ui.text_input(&mut self.mtu).w(130);
            });
        });
        group(ui, |ui| self.subnets.show(ui, AddressKind::Subnet));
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

    fn add_button(&mut self, ui: &mut Ui<'_>, label: &str) {
        if ui
            .button(label)
            .icon(lucide!(PLUS, 0x2563eb))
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

    fn confirm(&mut self, subnet: bool) {
        let draft = self.draft.take().unwrap();
        let address = draft.host.trim();
        let (protocol, default_port) = draft.protocol;
        if !self.lines.is_empty() && !self.lines.ends_with('\n') {
            self.lines.push('\n');
        }
        if subnet {
            self.lines.push_str(&format!("{address}/{}", draft.prefix));
        } else if address.contains("://") {
            self.lines.push_str(address);
        } else if default_port.is_empty() {
            self.lines.push_str(&format!("{protocol}://{address}"));
        } else {
            let (host, path) =
                address.split_at(address.find(['/', '?', '#']).unwrap_or(address.len()));
            self.lines
                .push_str(&format!("{protocol}://{host}:{}{path}", draft.port));
        }
    }

    fn show(&mut self, ui: &mut Ui<'_>, kind: AddressKind) {
        let subnet = !matches!(kind, AddressKind::Peer);
        let (title, icon, item, add_label, remove_label, placeholder) = match kind {
            AddressKind::Route => (
                tr::routes(),
                lucide!(SIGNPOST),
                lucide!(ROUTE),
                tr::add_route(),
                tr::remove_route(),
                tr::cidr(),
            ),
            AddressKind::Subnet => (
                tr::subnets(),
                lucide!(ROUTE),
                lucide!(NETWORK),
                tr::add_subnet(),
                tr::remove_subnet(),
                tr::cidr(),
            ),
            AddressKind::Peer => (
                tr::peers(),
                lucide!(GLOBE),
                lucide!(PLUG),
                tr::add_peer(),
                tr::remove_peer(),
                tr::peer_hint(),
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
                self.add_button(ui, add_label);
            }
            if self.draft.is_some() {
                return;
            }
            let action = if self.editing { tr::done() } else { tr::bulk() };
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
                                .button(remove_label)
                                .icon(lucide!(X))
                                .icon_only()
                                .small()
                                .ghost()
                                .tooltip(remove_label)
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
                return self.add_button(ui, add_label);
            };
            let old_port = draft.protocol.1;
            let options = PEER_PROTOCOLS.map(|p| (p, p.0));
            if !subnet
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
                .placeholder(if subnet {
                    tr::subnet_hint()
                } else {
                    tr::host()
                })
                .autofocus()
                .submitted();
            let needs_port = !subnet && !draft.protocol.1.is_empty() && !draft.host.contains("://");
            if subnet {
                ui.text("/").muted();
                enter |= ui
                    .text_input(&mut draft.prefix)
                    .w(80)
                    .max_length(3)
                    .placeholder(tr::prefix())
                    .submitted();
            } else if needs_port {
                enter |= ui
                    .text_input(&mut draft.port)
                    .w(80)
                    .max_length(5)
                    .placeholder(tr::port())
                    .submitted();
            }
            let invalid = if subnet {
                !matches!(
                    (
                        draft.host.trim().parse::<std::net::Ipv4Addr>(),
                        draft.prefix.parse::<u8>()
                    ),
                    (Ok(_), Ok(0..=32))
                )
            } else {
                draft.host.trim().is_empty()
                    || (needs_port && !matches!(draft.port.parse::<u16>(), Ok(1..)))
            };
            let add = ui
                .button(add_label)
                .icon(lucide!(PLUS, 0x2563eb))
                .icon_only()
                .ghost()
                .small()
                .tooltip(add_label)
                .disabled(invalid)
                .clicked();
            if ui
                .button(tr::cancel_add())
                .icon(lucide!(X))
                .icon_only()
                .ghost()
                .small()
                .tooltip(tr::cancel_add())
                .clicked()
            {
                self.draft = None;
            } else if !invalid && (enter || add) {
                self.confirm(subnet);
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
            ui.column()
                .w_fill()
                .h_fill()
                .px(16)
                .py(10)
                .gap(10)
                .children(|ui| {
                    ui.scroll().w_fill().h_fill().gap(10).children(|ui| {
                        ui.text(tr::general()).text_sm();
                        group(ui, |ui| {
                            setting_row(ui, 39, lucide!(NETWORK), tr::name(), |ui| {
                                ui.text_input(&mut form.name)
                                    .placeholder(tr::name_hint())
                                    .max_length(32)
                                    .w(326);
                            });
                            divider(ui);
                            setting_row(ui, 39, lucide!(KEY_ROUND), tr::password(), |ui| {
                                ui.text_input(&mut form.password)
                                    .password()
                                    .placeholder(tr::password_hint())
                                    .w(326);
                            });
                            divider(ui);
                            setting_row(ui, 39, lucide!(MONITOR), tr::hostname(), |ui| {
                                ui.text_input(&mut form.node)
                                    .placeholder(tr::network_hostname_hint())
                                    .w(326);
                            });
                            divider(ui);
                            setting_row(ui, 39, lucide!(ROCKET), tr::startup(), |ui| {
                                ui.switch(&mut form.startup, "");
                            });
                            if editing {
                                divider(ui);
                                setting_row(
                                    ui,
                                    39,
                                    lucide!(SHIELD_CHECK),
                                    tr::encryption(),
                                    |ui| {
                                        ui.switch(&mut form.encrypted, "");
                                    },
                                );
                            }
                        });
                        group(ui, |ui| form.peers.show(ui, AddressKind::Peer));
                        form.advanced_settings(ui);
                    });
                    ui.row().w_fill().h(34).gap(8).children(|ui| {
                        if editing {
                            ask_delete = ui
                                .button(tr::delete_network())
                                .icon(lucide!(TRASH, 0xffffff))
                                .danger()
                                .clicked();
                        }
                        ui.spacer();
                        if editing {
                            if ui.button(tr::cancel()).outline().clicked() {
                                self.page = Page::Devices;
                            }
                        } else if ui
                            .button(tr::import())
                            .icon(lucide!(CLIPBOARD))
                            .outline()
                            .clicked()
                        {
                            form.import_clipboard(ui);
                        }
                        submit = ui
                            .button(if editing {
                                tr::save()
                            } else {
                                tr::add_network()
                            })
                            .icon(if editing {
                                lucide!(CHECK, 0xffffff)
                            } else {
                                lucide!(PLUS, 0xffffff)
                            })
                            .primary()
                            .disabled(
                                form.peers.draft.is_some()
                                    || form.routes.draft.is_some()
                                    || form.subnets.draft.is_some()
                                    || form.name.trim().is_empty()
                                    || form.peers.lines.trim().is_empty(),
                            )
                            .clicked();
                    });
                });
            if submit {
                let Ok(mtu @ 1..) = form.mtu.trim().parse::<u16>() else {
                    ui.toast(tr::invalid_mtu())
                        .danger()
                        .icon(lucide!(CIRCLE_ALERT));
                    return;
                };
                let net = config::Network {
                    id: if editing {
                        self.config.networks[index].net.id
                    } else {
                        uuid::Uuid::new_v4()
                    },
                    name: form.name.trim().to_string(),
                    secret: form.password.clone(),
                    hostname: form.node.trim().to_string(),
                    peers: form.peers.values(),
                    startup: form.startup,
                    protocol: form.protocol,
                    encrypted: form.encrypted,
                    advanced: config::Advanced {
                        switches: form.options.clone(),
                        mtu,
                        p2p: form.p2p,
                        subnets: form.subnets.values(),
                        routes: form.routes.values(),
                    },
                };
                if engine::network_config(&net, "Linc").gen_config().is_err() {
                    ui.toast(tr::invalid_network())
                        .danger()
                        .icon(lucide!(CIRCLE_ALERT));
                    return;
                }
                *form = NetworkForm::default();
                Some(net)
            } else {
                None
            }
        };

        if editing {
            if let Some(net) = submitted {
                self.config.networks[index].net = net;
                self.config.save();
                self.refresh_tray();
                super::success(ui, tr::network_saved());
                self.page = Page::Devices;
                return;
            }
            if ask_delete {
                ui.open_dialog("delete-network");
            }
            let confirmed = ui
                .alert_dialog("delete-network", tr::delete_title())
                .description(tr::delete_message(&self.config.networks[index].net.name))
                .confirm(tr::delete())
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
                self.refresh_tray();
                super::success(ui, tr::network_deleted());
            }
        } else if let Some(net) = submitted {
            self.config.networks.push(NetworkEntry {
                net,
                status: engine::Status::default(),
            });
            self.selected = self.config.networks.len() - 1;
            self.page = Page::Devices;
            self.config.save();
            self.refresh_tray();
            super::success(ui, tr::network_added());
        }
    }
}
