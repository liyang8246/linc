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
    peers: AddressList,
    startup: bool,
    advanced: bool,
    options: [bool; 26],
    subnets: AddressList,
    tun: String,
    mtu: String,
    receive_limit: String,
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

impl Default for AddForm {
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
            advanced: false,
            options: ADVANCED.map(|(_, checked, _)| checked),
            subnets: AddressList::default(),
            tun: String::new(),
            mtu: "1380".into(),
            receive_limit: String::new(),
        }
    }
}

const ADVANCED: [(&str, bool, &str); 26] = [
    ("开启延迟优先模式", false, "优先选择延迟更低的路径"),
    ("使用用户态协议栈", false, "在用户空间处理网络协议"),
    ("禁用 IPv6", false, "不使用 IPv6 建立连接"),
    ("自动获取公网 IPv6", false, "自动探测本机公网 IPv6 地址"),
    ("启用 KCP 代理", false, "通过 KCP 代理 TCP 流量"),
    ("禁用 KCP 输入", false, "拒绝传入的 KCP 代理连接"),
    ("启用 QUIC 代理", false, "通过 QUIC 代理 TCP 流量"),
    ("禁用 QUIC 输入", false, "拒绝传入的 QUIC 代理连接"),
    ("禁用 P2P", false, "不主动建立点对点连接"),
    ("仅 P2P", false, "只通过点对点连接传输数据"),
    ("延迟 P2P", false, "有流量时再尝试直连"),
    ("仅使用物理网卡", true, "避免通过虚拟网卡连接其他节点"),
    ("无 TUN 模式", false, "不创建 TUN 虚拟网卡"),
    ("启用出口节点", false, "允许其他节点通过本机访问外网"),
    ("转发 RPC 包", false, "为其他节点转发 RPC 数据包"),
    ("需要 P2P", false, "要求建立点对点连接"),
    ("启用多线程", true, "使用多个线程处理网络任务"),
    ("系统转发", false, "交由操作系统转发数据包"),
    ("禁用加密", false, "不加密网络数据"),
    ("禁用 TCP 打洞", false, "不通过 TCP 尝试穿透 NAT"),
    ("禁用 UDP 打洞", false, "不通过 UDP 尝试穿透 NAT"),
    ("UDP 广播中继", false, "在节点间中继 UDP 广播包"),
    ("禁用 UPnP", false, "不使用 UPnP 自动映射端口"),
    ("禁用对称 NAT 打洞", false, "不尝试穿透对称型 NAT"),
    ("启用魔法 DNS", false, "通过节点名称解析虚拟 IP"),
    ("启用私有模式", false, "限制其他网络的节点加入"),
];

impl AddForm {
    fn advanced_settings(&mut self, ui: &mut Ui<'_>) {
        let arrow = if self.advanced {
            lucide!(CHEVRON_DOWN)
        } else {
            lucide!(CHEVRON_RIGHT)
        };
        if ui.button("高级设置").icon(arrow).small().ghost().clicked() {
            self.advanced = !self.advanced;
        }
        if !self.advanced {
            return;
        }
        group(ui, |ui| {
            for (row, pair) in self.options.chunks_mut(2).enumerate() {
                if row > 0 {
                    divider(ui);
                }
                ui.row().w_fill().h(39).gap(28).children(|ui| {
                    for (col, checked) in pair.iter_mut().enumerate() {
                        let (label, _, hint) = ADVANCED[row * 2 + col];
                        ui.row().w_fill().children(|ui| {
                            let text = ui.text(label).text_size(13).response();
                            ui.tooltip(&text, hint);
                            ui.spacer();
                            ui.switch(checked, "");
                        });
                    }
                });
            }
        });
        group(ui, |ui| self.subnets.show(ui, true));
        group(ui, |ui| {
            setting_row(ui, 39, lucide!(ETHERNET_PORT), "TUN 接口名称", |ui| {
                ui.text_input(&mut self.tun).placeholder("自动生成").w(326);
            });
            divider(ui);
            setting_row(ui, 39, lucide!(RULER), "MTU", |ui| {
                ui.text_input(&mut self.mtu).w(326);
            });
            divider(ui);
            setting_row(ui, 39, lucide!(GAUGE), "实例接收限速", |ui| {
                ui.text_input(&mut self.receive_limit)
                    .placeholder("不限速")
                    .w(326);
            });
        });
    }
}

impl AddressList {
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

    fn show(&mut self, ui: &mut Ui<'_>, subnet: bool) {
        let (title, icon, item, add_label, remove_label, placeholder) = if subnet {
            (
                "子网代理",
                lucide!(ROUTE),
                lucide!(NETWORK),
                "添加子网",
                "移除子网",
                "每行一个 CIDR 网段",
            )
        } else {
            (
                "初始节点",
                lucide!(GLOBE),
                lucide!(PLUG),
                "添加节点",
                "移除节点",
                "每行一个初始节点",
            )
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
                    "网段，例如 192.168.1.0"
                } else {
                    "域名或 IP"
                })
                .autofocus()
                .submitted();
            let needs_port = !subnet && !draft.protocol.1.is_empty() && !draft.host.contains("://");
            if subnet {
                ui.text("/").muted();
                enter |= ui.text_input(&mut draft.prefix).w(80).max_length(3).placeholder("掩码").submitted();
            } else if needs_port {
                enter |= ui
                    .text_input(&mut draft.port)
                    .w(80)
                    .max_length(5)
                    .placeholder("端口")
                    .submitted();
            }
            let invalid = if subnet {
                !matches!((draft.host.trim().parse::<std::net::IpAddr>(), draft.prefix.parse::<u8>()),
                    (Ok(ip), Ok(bits)) if bits <= if ip.is_ipv4() { 32 } else { 128 })
            } else {
                draft.host.trim().is_empty() || (needs_port && !matches!(draft.port.parse::<u16>(), Ok(1..)))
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
                self.confirm(subnet);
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
                    ui.scroll().w_fill().h_fill().gap(10).children(|ui| {
                        ui.text("常规设置").muted().text_size(12);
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
                            setting_row(ui, 39, lucide!(ROCKET), "随软件启动连接", |ui| {
                                ui.switch(&mut form.startup, "");
                            });
                        });
                        group(ui, |ui| form.peers.show(ui, false));
                        form.advanced_settings(ui);
                    });
                    ui.row().w_fill().h(34).gap(8).children(|ui| {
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
                            form.peers = AddressList {
                                lines: shared.peers.join("\n"),
                                ..Default::default()
                            };
                        }
                        submit = ui
                            .button("添加网络")
                            .icon(lucide!(PLUS, 0xffffff))
                            .primary()
                            .disabled(
                                form.peers.draft.is_some()
                                    || form.name.trim().is_empty()
                                    || form.peers.lines.trim().is_empty(),
                            )
                            .clicked();
                    });
                });
            if submit {
                let peers: Vec<String> = form
                    .peers
                    .lines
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
