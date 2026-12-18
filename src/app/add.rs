use super::{
    EasyTier, NetworkEntry, Page, SharedNetwork,
    settings::{divider, group, setting_row},
};
use crate::{config, engine, icons::lucide};
use base64::prelude::*;
use cpui::{Style, Ui};

pub(super) struct AddForm {
    name: String,
    password: String,
    node: String,
    peers: String,
    draft: Option<PeerDraft>,
    editing: bool,
    startup: bool,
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

struct PeerDraft {
    protocol: (&'static str, &'static str),
    host: String,
    port: String,
}

impl Default for AddForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            password: String::new(),
            node: String::new(),
            peers: "tcp://public.easytier.top:11010".into(),
            draft: None,
            editing: false,
            startup: false,
        }
    }
}

impl AddForm {
    fn add_button(&mut self, ui: &mut Ui<'_>) {
        if ui
            .button("添加节点")
            .icon(lucide!(PLUS, 0x2563eb))
            .link()
            .small()
            .clicked()
        {
            self.draft = Some(PeerDraft {
                protocol: PEER_PROTOCOLS[0],
                host: String::new(),
                port: PEER_PROTOCOLS[0].1.into(),
            });
        }
    }

    fn confirm_peer(&mut self) {
        let draft = self.draft.take().unwrap();
        let address = draft.host.trim();
        let (protocol, default_port) = draft.protocol;
        if !self.peers.is_empty() && !self.peers.ends_with('\n') {
            self.peers.push('\n');
        }
        if address.contains("://") {
            self.peers.push_str(address);
        } else if default_port.is_empty() {
            self.peers.push_str(&format!("{protocol}://{address}"));
        } else {
            let (host, path) =
                address.split_at(address.find(['/', '?', '#']).unwrap_or(address.len()));
            self.peers
                .push_str(&format!("{protocol}://{host}:{}{path}", draft.port));
        }
    }

    fn peer_list(&mut self, ui: &mut Ui<'_>) {
        let count = self.peers.lines().filter(|s| !s.trim().is_empty()).count();
        ui.row().w_fill().h(38).gap(9).children(|ui| {
            ui.image(lucide!(GLOBE)).size(16, 16);
            ui.text("节点地址").text_size(13);
            ui.spacer();
            if self.draft.is_some() {
                return;
            }
            if count > 2 && !self.editing {
                self.add_button(ui);
            }
            if self.draft.is_some() {
                return;
            }
            let action = if self.editing {
                "完成"
            } else {
                "批量编辑"
            };
            if ui.button(action).small().link().clicked() {
                self.editing = !self.editing;
            }
        });
        if self.editing {
            ui.textarea(&mut self.peers)
                .multiline(5)
                .w_fill()
                .h(110)
                .placeholder("每行一个节点地址");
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
                    for (i, address) in self.peers.lines().enumerate() {
                        let address = address.trim();
                        if address.is_empty() {
                            continue;
                        }
                        ui.row().w_fill().h(height).gap(10).children(|ui| {
                            ui.image(lucide!(PLUG)).size(16, 16);
                            ui.text(address).text_size(13).w_fill().truncate();
                            if ui
                                .button("移除节点")
                                .icon(lucide!(X))
                                .icon_only()
                                .small()
                                .ghost()
                                .tooltip("移除节点")
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                });
        }
        if let Some(index) = remove {
            self.peers = self
                .peers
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
                return self.add_button(ui);
            };
            let old_port = draft.protocol.1;
            let options = PEER_PROTOCOLS.map(|p| (p, p.0));
            if ui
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
                .placeholder("域名或 IP")
                .autofocus()
                .submitted();
            let needs_port = !draft.protocol.1.is_empty() && !draft.host.contains("://");
            if needs_port {
                enter |= ui
                    .text_input(&mut draft.port)
                    .w(80)
                    .max_length(5)
                    .placeholder("端口")
                    .submitted();
            }
            let invalid = draft.host.trim().is_empty()
                || (needs_port && !matches!(draft.port.parse::<u16>(), Ok(1..)));
            let add = ui
                .button("添加节点")
                .icon(lucide!(PLUS, 0x2563eb))
                .icon_only()
                .ghost()
                .small()
                .tooltip("添加节点")
                .disabled(invalid)
                .clicked();
            if ui
                .button("取消添加")
                .icon(lucide!(X))
                .icon_only()
                .ghost()
                .small()
                .tooltip("取消添加")
                .clicked()
            {
                self.draft = None;
            } else if !invalid && (enter || add) {
                self.confirm_peer();
            }
        });
    }
}

impl EasyTier {
    pub(super) fn add_network(&mut self, ui: &mut Ui<'_>) {
        let submitted = {
            let form = &mut self.add;
            let mut submit = false;
            ui.column()
                .w_fill()
                .h_fill()
                .px(16)
                .py(10)
                .gap(10)
                .children(|ui| {
                    group(ui, |ui| {
                        setting_row(ui, 39, lucide!(NETWORK), "网络名称", |ui| {
                            ui.text_input(&mut form.name)
                                .placeholder("输入要创建或加入的网络名称")
                                .max_length(32)
                                .w(326);
                        });
                        divider(ui);
                        setting_row(ui, 39, lucide!(KEY_ROUND), "网络密码", |ui| {
                            ui.text_input(&mut form.password)
                                .password()
                                .placeholder("输入网络密码")
                                .w(326);
                        });
                        divider(ui);
                        setting_row(ui, 39, lucide!(MONITOR), "本机名称", |ui| {
                            ui.text_input(&mut form.node)
                                .placeholder("留空则使用系统主机名")
                                .w(326);
                        });
                        divider(ui);
                        setting_row(ui, 39, lucide!(ROCKET), "开机自动连接", |ui| {
                            ui.switch(&mut form.startup, "");
                        });
                    });
                    group(ui, |ui| form.peer_list(ui));
                    ui.row()
                        .w_fill()
                        .h_fill()
                        .items_end()
                        .gap(8)
                        .children(|ui| {
                            ui.spacer();
                            if ui
                                .button("从剪贴板导入")
                                .icon(lucide!(CLIPBOARD))
                                .outline()
                                .clicked()
                                && let Some(text) = ui.clipboard_text()
                                && let Ok(json) = BASE64_STANDARD.decode(text.trim())
                                && let Ok(shared) = serde_json::from_slice::<SharedNetwork>(&json)
                                && !shared.name.trim().is_empty()
                                && shared.name.chars().count() <= 32
                                && shared.peers.iter().any(|peer| !peer.trim().is_empty())
                            {
                                form.name = shared.name;
                                form.password = shared.secret;
                                form.peers = shared.peers.join("\n");
                                form.draft = None;
                                form.editing = false;
                            }
                            submit = ui
                                .button("添加网络")
                                .icon(lucide!(PLUS, 0xffffff))
                                .primary()
                                .disabled(
                                    form.draft.is_some()
                                        || form.name.trim().is_empty()
                                        || form.peers.trim().is_empty(),
                                )
                                .clicked();
                        });
                });
            if submit {
                let peers: Vec<String> = form
                    .peers
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect();
                let net = config::Network {
                    id: uuid::Uuid::new_v4(),
                    name: form.name.trim().to_string(),
                    secret: form.password.clone(),
                    hostname: form.node.trim().to_string(),
                    peers,
                    startup: form.startup,
                    protocol: config::Protocol::Auto,
                    encrypted: true,
                };
                *form = AddForm::default();
                Some(net)
            } else {
                None
            }
        };

        if let Some(net) = submitted {
            self.config.networks.push(NetworkEntry {
                net,
                status: engine::Status::default(),
            });
            self.selected = self.config.networks.len() - 1;
            self.page = Page::Devices;
            self.config.save();
            self.connect(self.selected);
        }
    }
}
