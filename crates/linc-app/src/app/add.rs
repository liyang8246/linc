use super::{
    EasyTier, NetworkEntry, Page, SharedNetwork,
    settings::{divider, group, setting_row},
};
use crate::{config, engine, icons::lucide, theme};
use base64::prelude::*;
use config::P2p;
use cpui::t;
use cpui::{Bitmap, Style, Theme, Ui};

pub(super) struct NetworkForm {
    name: String,
    password: String,
    node: String,
    ipv4: String,
    peers: AddressList,
    public_derp: bool,
    startup: bool,
    protocol: config::Protocol,
    encrypted: bool,
    compression: config::Compression,
    advanced: bool,
    options: config::Switches,
    p2p: P2p,
    subnets: AddressList,
    exit_nodes: AddressList,
    routes: AddressList,
    mtu: String,
}

const PEER_PROTOCOLS: [(&str, &str); 12] = [
    ("tcp", "11010"),
    ("udp", "11010"),
    ("derp", "443"),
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

fn derp_name_ok(name: &str) -> bool {
    let name = name.trim();
    (3..=64).contains(&name.chars().count())
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            "default" | "easytier" | "mesh" | "network" | "test" | "vpn"
        )
}

fn derp_secret_ok(secret: &str) -> bool {
    if secret.trim().is_empty() || secret.len() < 16 {
        return false;
    }
    let mut classes = [false; 4];
    for character in secret.chars() {
        let class = if character.is_lowercase() {
            0
        } else if character.is_uppercase() {
            1
        } else if character.is_numeric() {
            2
        } else {
            3
        };
        classes[class] = true;
    }
    classes.iter().filter(|present| **present).count() >= 2
}

fn random_password() -> String {
    const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    loop {
        let password: String = uuid::Uuid::new_v4()
            .into_bytes()
            .iter()
            .map(|byte| ALPHABET[*byte as usize % 62] as char)
            .collect();
        if derp_secret_ok(&password) {
            return password;
        }
    }
}

fn required_row(
    ui: &mut Ui<'_>,
    icon: &Bitmap,
    label: impl std::fmt::Display,
    required: bool,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row().w_fill().h(42).gap(9).children(|ui| {
        ui.image(icon).size(16, 16);
        ui.row().gap(2).children(|ui| {
            ui.text(label).text_size(13);
            if required {
                ui.text("*").text_size(13).text_color(theme::DANGER);
            }
        });
        ui.spacer();
        control(ui);
    });
}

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
            ipv4: String::new(),
            peers: AddressList::default(),
            public_derp: true,
            startup: false,
            protocol: config::Protocol::Auto,
            encrypted: true,
            compression: config::Compression::None,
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
            && (shared.public_derp || shared.peers.iter().any(|peer| !peer.trim().is_empty()))
        {
            self.name = shared.name;
            self.password = shared.secret;
            self.peers = AddressList::from_lines(&shared.peers);
            self.public_derp = shared.public_derp;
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
            ipv4: draft.ipv4,
            peers: AddressList::from_lines(&draft.peers),
            public_derp: net.meta.public_derp,
            protocol: draft.protocol,
            startup: net.meta.startup,
            encrypted: draft.encrypted,
            compression: draft.compression,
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
            .button(t!("advanced-settings"))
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
            setting_row(ui, 42, lucide!(MONITOR), t!("hostname"), |ui| {
                ui.text_input(&mut self.node)
                    .placeholder(t!("network-hostname-hint"))
                    .w(326);
            });
            divider(ui);
            setting_row(ui, 42, lucide!(MAP_PIN), t!("initial-ip"), |ui| {
                ui.text_input(&mut self.ipv4)
                    .placeholder(t!("initial-ip-hint"))
                    .w(326);
            });
            let s = &mut self.options;
            let mut switches = [
                (
                    &mut s.latency_first,
                    t!("latency-first"),
                    t!("latency-first-hint"),
                ),
                (&mut s.magic_dns, t!("magic-dns"), t!("magic-dns-hint")),
                (
                    &mut s.udp_broadcast_relay,
                    t!("relay-udp"),
                    t!("relay-udp-hint"),
                ),
                (&mut s.bind_device, t!("physical-adapters-only"), t!("physical-adapters-only-hint")),
                (&mut s.disable_ipv6, t!("no-ipv6"), t!("no-ipv6-hint")),
                (&mut s.disable_upnp, t!("no-upnp"), t!("no-upnp-hint")),
                (&mut s.kcp_proxy, t!("kcp-proxy"), t!("kcp-proxy-hint")),
                (&mut s.quic_proxy, t!("quic-proxy"), t!("quic-proxy-hint")),
                (
                    &mut s.disable_tcp_hole_punching,
                    t!("no-tcp"),
                    t!("no-tcp-hint"),
                ),
                (
                    &mut s.disable_udp_hole_punching,
                    t!("no-udp"),
                    t!("no-udp-hint"),
                ),
                (
                    &mut s.disable_sym_hole_punching,
                    t!("no-nat4"),
                    t!("no-nat4-hint"),
                ),
                (&mut s.udp_fec, t!("udp-fec"), t!("udp-fec-hint")),
                (&mut s.exit_node, t!("exit-node"), t!("exit-node-hint")),
                (
                    &mut self.encrypted,
                    t!("encryption"),
                    t!("encryption-hint"),
                ),
            ];
            let border = ui.theme().border.alpha(0.65);
            for pair in switches.chunks_mut(2) {
                ui.row()
                    .w_fill()
                    .h(43)
                    .border_t(1, border)
                    .gap(28)
                    .children(|ui| {
                        for (checked, label, hint) in pair {
                            ui.row().w_fill().gap(4).children(|ui| {
                                if ui.text(&*label).text_size(13).clicked() {
                                    **checked = !**checked;
                                }
                                ui.image(lucide!(CIRCLE_QUESTION_MARK))
                                    .size(14, 14)
                                    .alt(&*hint)
                                    .tooltip(&*hint);
                                ui.spacer();
                                ui.switch(checked, "").aria_label(&*label);
                            });
                        }
                    });
            }
            divider(ui);
            setting_row(ui, 42, lucide!(FILE_ARCHIVE), t!("compression"), |ui| {
                ui.select(&mut self.compression, &config::Compression::choices())
                    .w(130);
            });
            divider(ui);
            setting_row(ui, 42, lucide!(NETWORK), t!("p2p-mode"), |ui| {
                let modes = [
                    (P2p::Auto, t!("auto")),
                    (P2p::Disabled, t!("p2p-disabled")),
                    (P2p::Only, t!("p2p-only")),
                    (P2p::Lazy, t!("p2p-lazy")),
                ];
                ui.select(&mut self.p2p, &modes).w(130);
            });
            divider(ui);
            setting_row(ui, 42, lucide!(WIFI), t!("preferred-protocol"), |ui| {
                ui.select(&mut self.protocol, &config::Protocol::choices())
                    .w(130);
            });
            divider(ui);
            setting_row(ui, 42, lucide!(RULER), "MTU", |ui| {
                ui.text_input(&mut self.mtu).w(130);
            });
        });
        group(ui, |ui| self.subnets.show(ui, AddressKind::Subnet, None));
        group(ui, |ui| self.exit_nodes.show(ui, AddressKind::ExitNode, None));
        group(ui, |ui| self.routes.show(ui, AddressKind::Route, None));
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

    fn show(&mut self, ui: &mut Ui<'_>, kind: AddressKind, public_derp: Option<&mut bool>) {
        let subnet = matches!(kind, AddressKind::Subnet | AddressKind::Route);
        let peer = matches!(kind, AddressKind::Peer);
        let (title, icon, item, add_label, remove_label, placeholder) = match kind {
            AddressKind::Route => (
                t!("custom-routes"),
                lucide!(SIGNPOST),
                lucide!(ROUTE),
                t!("add-route"),
                t!("remove-route"),
                t!("cidr-hint"),
            ),
            AddressKind::Subnet => (
                t!("subnet-proxy"),
                lucide!(ROUTE),
                lucide!(NETWORK),
                t!("add-subnet"),
                t!("remove-subnet"),
                t!("cidr-hint"),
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
                t!("initial-peers"),
                lucide!(GLOBE),
                lucide!(PLUG),
                t!("add-peer"),
                t!("remove-peer"),
                t!("initial-peers-hint"),
            ),
        };
        let count = self.lines.lines().filter(|s| !s.trim().is_empty()).count();
        let derp_on = public_derp.as_deref().copied().unwrap_or(false);
        ui.row().w_fill().h(38).gap(9).children(|ui| {
            ui.image(icon).size(16, 16);
            ui.row().gap(2).children(|ui| {
                ui.text(title).text_size(13);
                if peer && !derp_on {
                    ui.text("*").text_size(13).text_color(theme::DANGER);
                }
            });
            ui.spacer();
            if self.draft.is_some() {
                return;
            }
            let action = if self.editing { t!("bulk-done") } else { t!("bulk-edit") };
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
            ui.column().w_fill().gap(0).children(|ui| {
                for (i, address) in self.lines.lines().enumerate() {
                    let address = address.trim();
                    if address.is_empty() {
                        continue;
                    }
                    ui.row().w_fill().h(36).gap(10).children(|ui| {
                        ui.image(item).size(16, 16);
                        ui.text(address).text_size(13).w_fill().truncate_middle();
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
                    AddressKind::Peer => t!("peer-host"),
                    AddressKind::ExitNode => t!("virtual-ip"),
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
                    .placeholder(t!("subnet-prefix"))
                    .submitted();
            } else if needs_port {
                enter |= ui
                    .text_input(&mut draft.port)
                    .w(80)
                    .max_length(5)
                    .placeholder(t!("peer-port"))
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
        if let Some(public_derp) = public_derp {
            divider(ui);
            ui.row().w_fill().h(42).gap(9).children(|ui| {
                ui.image(lucide!(CLOUD)).size(16, 16);
                ui.row().gap(4).children(|ui| {
                    ui.text(t!("public-derp")).text_size(13);
                    let (_, help) = ui.row().children_with_response(|ui| {
                        ui.image(lucide!(CIRCLE_QUESTION_MARK))
                            .size(14, 14)
                            .alt(t!("derp-thanks"));
                    });
                    if help.hovered() {
                        ui.set_cursor(cpui::CursorIcon::Pointer);
                    }
                    if help.clicked() {
                        ui.copy_text_with_id("derp-map-copied", engine::PUBLIC_DERP_MAP);
                    }
                    ui.tooltip(&help, t!("derp-thanks"));
                });
                ui.spacer();
                ui.switch(public_derp, "");
            });
        }
    }
}

impl EasyTier {
    pub(super) fn network_form(&mut self, ui: &mut Ui<'_>) {
        let editing = self.page == Page::Network;
        let index = self.selected;
        let mut delete_confirmed = false;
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
                        ui.text(t!("general-settings")).text_size(13);
                        group(ui, |ui| {
                            required_row(ui, lucide!(NETWORK), t!("network-name"), true, |ui| {
                                ui.text_input(&mut form.name)
                                    .placeholder(t!("network-name-hint"))
                                    .max_length(32)
                                    .w(326);
                            });
                            divider(ui);
                            required_row(ui, lucide!(KEY_ROUND), t!("network-password"), form.public_derp, |ui| {
                                ui.text_input(&mut form.password)
                                    .password()
                                    .revealable()
                                    .placeholder(t!("network-password-hint"))
                                    .w(294);
                                if ui
                                    .button(t!("random-password"))
                                    .icon(lucide!(DICES))
                                    .icon_only()
                                    .ghost()
                                    .small()
                                    .tooltip(t!("random-password"))
                                    .clicked()
                                {
                                    form.password = random_password();
                                }
                            });
                            divider(ui);
                            setting_row(ui, 42, lucide!(ROCKET), t!("connect-on-startup"), |ui| {
                                ui.switch(&mut form.startup, "");
                            });
                        });
                        group(ui, |ui| {
                            form.peers.show(ui, AddressKind::Peer, Some(&mut form.public_derp));
                        });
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
                            let delete = ui.with_theme(danger, |ui| {
                                ui.button(t!("delete-network"))
                                    .icon(lucide!(TRASH, theme::DANGER_TEXT))
                                    .response()
                            });
                            delete_confirmed = ui
                                .popconfirm(&delete, t!("delete-title"))
                                .description(t!("delete-message"))
                                .confirm(t!("delete"))
                                .danger()
                                .confirmed();
                        }
                        ui.spacer();
                        if editing {
                            if ui.button(t!("cancel")).outline().clicked() {
                                self.page = Page::Devices;
                            }
                        } else if ui
                            .button(t!("import-clipboard"))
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
                                    || (form.peers.lines.trim().is_empty()
                                        && !form.public_derp),
                            )
                            .clicked();
                    });
            });
            if submit {
                let Ok(mtu @ 1..) = form.mtu.trim().parse::<u16>() else {
                    return super::failure(ui, t!("invalid-mtu"));
                };
                if form.public_derp
                    || form
                        .peers
                        .values()
                        .iter()
                        .any(|peer| peer.starts_with("derp://"))
                {
                    if !derp_name_ok(&form.name) {
                        return super::failure(ui, t!("derp-name-required"));
                    }
                    if !derp_secret_ok(&form.password) {
                        return super::failure(ui, t!("derp-password-required"));
                    }
                }
                let draft = config::NetworkDraft {
                    name: form.name.trim().to_string(),
                    secret: form.password.clone(),
                    hostname: form.node.trim().to_string(),
                    ipv4: form.ipv4.trim().to_string(),
                    peers: form.peers.values(),
                    protocol: form.protocol,
                    encrypted: form.encrypted,
                    compression: form.compression,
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
                            public_derp: form.public_derp,
                        },
                        &draft,
                    )
                };
                match net {
                    Ok(mut net) => {
                        if editing {
                            net.meta.startup = form.startup;
                            net.meta.public_derp = form.public_derp;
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
            if delete_confirmed {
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
