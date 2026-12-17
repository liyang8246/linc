#![windows_subsystem = "windows"]
use cpui::{App, AppControl, Bitmap, Color, Options, Style, Theme, Ui};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

mod config;
mod engine;
mod paths;
mod platform;

// CPUI 的自定义按钮图标只接受 Bitmap，按使用尺寸的 3 倍栅格化。
fn rasterize(path: &str, rgb: u32, size: u32) -> Bitmap {
    use zeno::{Cap, Join, Mask, Stroke, Transform};
    let side = size * 3;
    let scale = side as f32 / 24.;
    let width = if path == paths::DOT { 9.6 } else { 1.7 };
    let (mask, _) = Mask::new(path)
        .size(side, side)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Stroke::new(width).join(Join::Round).cap(Cap::Round))
        .render();
    let [_, r, g, b] = rgb.to_be_bytes();
    let rgba: Vec<_> = mask.into_iter().flat_map(|a| [r, g, b, a]).collect();
    Bitmap::from_rgba(side, side, rgba).unwrap()
}

macro_rules! lucide {
    ($name:ident) => {
        lucide!($name, 0x64748b)
    };
    ($name:ident, $rgb:expr) => {
        lucide!($name, $rgb, 16)
    };
    ($name:ident, $rgb:expr, $size:expr) => {{
        static ICON: std::sync::LazyLock<Bitmap> =
            std::sync::LazyLock::new(|| rasterize(paths::$name, $rgb, $size));
        &*ICON
    }};
}

/// Lucide 的 signal 系列只画有信号的格子；低等级图标缺的格子用过暗的完整 signal 垫底。
fn signal_icon(level: u8, rgb: u32) -> &'static Bitmap {
    match (level, rgb) {
        (0, 0x059669) => lucide!(SIGNAL_ZERO, 0x059669),
        (1, 0x059669) => lucide!(SIGNAL_LOW, 0x059669),
        (2, 0x059669) => lucide!(SIGNAL_MEDIUM, 0x059669),
        (3, 0x059669) => lucide!(SIGNAL_HIGH, 0x059669),
        (4, 0x059669) => lucide!(SIGNAL, 0x059669),
        (0, 0xd97706) => lucide!(SIGNAL_ZERO, 0xd97706),
        (1, 0xd97706) => lucide!(SIGNAL_LOW, 0xd97706),
        (2, 0xd97706) => lucide!(SIGNAL_MEDIUM, 0xd97706),
        (3, 0xd97706) => lucide!(SIGNAL_HIGH, 0xd97706),
        (4, 0xd97706) => lucide!(SIGNAL, 0xd97706),
        _ => lucide!(SIGNAL_ZERO),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Devices,
    Settings,
    Network,
    Add,
    Logs,
}

#[derive(Clone, Copy)]
enum Action {
    Select(usize),
    Page(Page),
}

#[derive(Clone, Copy)]
enum ToolsAction {
    None,
    Config,
    Share,
}

struct AddForm {
    name: String,
    password: String,
    node: String,
    peers: String,
    draft: Option<String>,
    editing: bool,
    startup: bool,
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

struct Paths {
    config: PathBuf,
    log_dir: PathBuf,
    log_file: PathBuf,
}

struct NetworkEntry {
    net: config::Network,
    status: engine::Status,
}

struct EasyTier {
    logo: Bitmap,
    add: AddForm,
    networks: Vec<NetworkEntry>,
    selected: usize,
    page: Page,
    settings: config::Settings,
    paths: Option<Paths>,
    engine: Option<engine::Engine>,
    events: Option<Receiver<engine::Event>>,
    engine_started: bool,
    log_text: String,
    pending_toast: Option<String>,
}

fn light_theme() -> Theme {
    Theme {
        border: Color::hex(0xe2e8f0),
        muted_foreground: Color::hex(0x64748b),
        ..Theme::light().with_accent(Color::hex(0x2563eb))
    }
}

fn format_rate(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B/s")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

fn network_tools(ui: &mut Ui<'_>, startup: &mut bool) -> ToolsAction {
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
        .w(94)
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
            .border(1, t.border)
            .rounded(12)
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
    // 表格随行数收缩；超过窗口可用高度时限制在 42+28 之外，由列表内部滚动。
    let max_body = (ui.window_size().1 - 42.0 - 28.0 - 20.0 - 72.0 - 10.0 - 40.0).max(row_h + separator);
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
                .bg(Color::hex(0xf8fafc))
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
                            // 延迟换算成 0~4 格信号；没拿到延迟时只显示底图。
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

fn group(ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>)) {
    let border = ui.theme().border;
    ui.column()
        .w_fill()
        .gap(0)
        .px(15)
        .py(1)
        .border(1, border)
        .rounded(10)
        .children(content);
}

fn divider(ui: &mut Ui<'_>) {
    ui.container(Style::default().w_fill().h(1).bg(ui.theme().border));
}

fn setting(ui: &mut Ui<'_>, icon: &Bitmap, label: &str, control: impl FnOnce(&mut Ui<'_>)) {
    setting_row(ui, 47, icon, label, control);
}

fn setting_row(
    ui: &mut Ui<'_>,
    height: i32,
    icon: &Bitmap,
    label: &str,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row().w_fill().h(height).gap(9).children(|ui| {
        ui.image(icon).size(16, 16);
        ui.text(label).text_size(13);
        ui.spacer();
        control(ui);
    });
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
            self.draft = Some(String::new());
        }
    }

    fn confirm_peer(&mut self) {
        let Some(address) = self.draft.as_deref().map(str::trim) else {
            return;
        };
        if address.is_empty() {
            return;
        }
        if !self.peers.is_empty() && !self.peers.ends_with('\n') {
            self.peers.push('\n');
        }
        self.peers.push_str(address);
        self.draft = None;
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
            let action = if self.editing { "完成" } else { "批量编辑" };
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
            let Some(address) = &mut self.draft else {
                return self.add_button(ui);
            };
            let enter = ui
                .text_input(address)
                .w_fill()
                .placeholder("tcp://host:11010")
                .autofocus()
                .submitted();
            let add = ui
                .button("添加节点")
                .icon(lucide!(PLUS, 0x2563eb))
                .icon_only()
                .ghost()
                .small()
                .tooltip("添加节点")
                .disabled(address.trim().is_empty())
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
            } else if enter || add {
                self.confirm_peer();
            }
        });
    }
}

impl EasyTier {
    fn new(config: config::Config, paths: Paths) -> Self {
        Self {
            logo: Bitmap::from_png(include_bytes!("../logo.png")).unwrap(),
            add: AddForm::default(),
            networks: config
                .networks
                .into_iter()
                .map(|net| NetworkEntry {
                    net,
                    status: engine::Status::default(),
                })
                .collect(),
            selected: 0,
            page: Page::Devices,
            settings: config.settings,
            paths: Some(paths),
            engine: None,
            events: None,
            engine_started: false,
            log_text: String::new(),
            pending_toast: None,
        }
    }

    fn persist(&mut self) {
        let Some(paths) = &self.paths else {
            return;
        };
        let config = config::Config {
            networks: self.networks.iter().map(|entry| entry.net.clone()).collect(),
            settings: self.settings.clone(),
        };
        if let Err(error) = config::save(&paths.config, &config) {
            self.pending_toast = Some(error);
        }
    }

    fn connect(&mut self, index: usize) {
        let Some(entry) = self.networks.get_mut(index) else {
            return;
        };
        entry.status = engine::Status {
            state: engine::State::Starting,
            ..Default::default()
        };
        if let Some(engine) = &self.engine {
            engine.start_network(&entry.net);
        }
    }

    fn disconnect(&mut self, index: usize) {
        let Some(entry) = self.networks.get_mut(index) else {
            return;
        };
        if let Some(engine) = &self.engine {
            engine.stop_network(&entry.net.id);
        }
        entry.status = engine::Status::default();
    }

    fn restart(&mut self, index: usize) {
        // 引擎的 Start 会先删掉同 id 的旧实例，再按新配置重建。
        self.connect(index);
    }

    fn active(&self, index: usize) -> bool {
        self.networks.get(index).is_some_and(|entry| {
            matches!(
                entry.status.state,
                engine::State::Starting | engine::State::Running
            )
        })
    }

    fn reload_logs(&mut self) {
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

    fn devices_page(&mut self, ui: &mut Ui<'_>) {
        if self.networks.is_empty() {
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

        let index = self.selected.min(self.networks.len() - 1);
        let before = self.networks[index].net.clone();
        let panel = Color::hex(0xf8fafc);
        let mut connect = false;
        let mut disconnect = false;
        let mut open_config = false;
        let mut share = false;

        ui.column().w_fill().h_fill().p(10).gap(10).children(|ui| {
            let t = ui.theme();
            let entry = &mut self.networks[index];
            ui.row()
                .w_fill()
                .h(72)
                .px(16)
                .gap(8)
                .bg(panel)
                .rounded(12)
                .children(|ui| {
                    ui.column().w(140).gap(4).children(|ui| {
                        ui.text(entry.net.name.as_str())
                            .text_size(16)
                            .font_semibold();
                        match &entry.status.state {
                            engine::State::Running => {
                                ui.badge("已连接").success();
                            }
                            engine::State::Starting => {
                                ui.badge("连接中").warning();
                            }
                            engine::State::Failed(_) => {
                                ui.badge("连接失败").danger();
                            }
                            engine::State::Stopped => {
                                ui.badge("未连接");
                            }
                        }
                    });
                    ui.container(Style::default().w(1).h(40).bg(t.border));
                    ui.column().px(10).gap(2).children(|ui| {
                        ui.text("本机虚拟 IP").text_size(12).muted();
                        let ip = entry
                            .status
                            .ipv4
                            .clone()
                            .unwrap_or_else(|| "—".to_string());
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
                                ui.toast("已复制 IP");
                            }
                        });
                    });
                    ui.spacer();
                    match network_tools(ui, &mut entry.net.startup) {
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

        // 按钮动作在这里统一处理，避免在渲染闭包里跨字段借用 self。
        if open_config {
            self.page = Page::Network;
        }
        if share {
            let network = &self.networks[index].net;
            ui.copy_text(format_args!(
                "网络名称: {}\n网络密码: {}",
                network.name, network.secret
            ));
            ui.toast("已复制网络名称和密码");
        }
        if connect {
            self.connect(index);
        }
        if disconnect {
            self.disconnect(index);
        }
        if before != self.networks[index].net {
            let needs_restart = before.runtime_differs(&self.networks[index].net);
            self.persist();
            if needs_restart && self.active(index) {
                self.restart(index);
            }
        }
    }

    fn add_network(&mut self, ui: &mut Ui<'_>) {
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
                    ui.row().w_fill().h_fill().items_end().children(|ui| {
                        ui.spacer();
                        if ui
                            .button("添加网络")
                            .primary()
                            .w(96)
                            .disabled(form.draft.is_some())
                            .clicked()
                        {
                            if form.name.trim().is_empty() {
                                ui.toast("请输入网络名称");
                            } else if form.peers.trim().is_empty() {
                                ui.toast("请输入节点地址");
                            } else {
                                submit = true;
                            }
                        }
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
                    id: uuid::Uuid::new_v4().to_string(),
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
            self.networks.push(NetworkEntry {
                net,
                status: engine::Status::default(),
            });
            self.selected = self.networks.len() - 1;
            self.page = Page::Devices;
            self.persist();
            self.connect(self.selected);
        }
    }

    fn preferences(&mut self, ui: &mut Ui<'_>) {
        let before = self.settings.clone();
        ui.column().w_fill().h_fill().p(16).gap(16).children(|ui| {
            group(ui, |ui| {
                setting(ui, lucide!(ROCKET), "开机启动 Linc", |ui| {
                    ui.switch(&mut self.settings.launch, "");
                });
            });
            group(ui, |ui| {
                setting(ui, lucide!(SCROLL_TEXT), "日志级别", |ui| {
                    ui.select(&mut self.settings.log_level, &config::LogLevel::ALL).w(164);
                });
            });
        });

        if self.settings != before {
            if self.settings.log_level != before.log_level
                && let Some(engine) = &self.engine
            {
                engine.set_log_level(self.settings.log_level);
            }
            self.persist();
        }
    }

    fn network_config(&mut self, ui: &mut Ui<'_>) {
        if self.networks.is_empty() {
            self.page = Page::Devices;
            return;
        }
        let index = self.selected.min(self.networks.len() - 1);
        let before = self.networks[index].net.clone();
        let mut back = false;
        let mut ask_delete = false;
        ui.column()
            .w_fill()
            .h_fill()
            .px(20)
            .gap(0)
            .children(|ui| {
                ui.row().h(50).gap(6).children(|ui| {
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
                    let net = &mut self.networks[index].net;
                    ui.text(net.name.as_str()).font_semibold().text_size(15);
                    ui.text("网络配置").muted().text_size(12);
                });
                let net = &mut self.networks[index].net;
                group(ui, |ui| {
                    setting(ui, lucide!(WIFI), "首选协议", |ui| {
                        ui.select(&mut net.protocol, &config::Protocol::ALL).w(130);
                    });
                    divider(ui);
                    setting(ui, lucide!(ROCKET), "开机自动连接", |ui| {
                        ui.switch(&mut net.startup, "");
                    });
                    divider(ui);
                    setting(ui, lucide!(SHIELD_CHECK), "数据加密", |ui| {
                        ui.switch(&mut net.encrypted, "");
                    });
                });
                ui.container(Style::default().h(16));
                group(ui, |ui| {
                    ui.row().w_fill().h(47).gap(9).children(|ui| {
                        ui.spacer();
                        if ui
                            .button("删除网络")
                            .icon(lucide!(X, 0xdc2626))
                            .danger()
                            .small()
                            .clicked()
                        {
                            ask_delete = true;
                        }
                    });
                });
            });

        if back {
            self.page = Page::Devices;
            return;
        }
        if ask_delete {
            ui.open_dialog("delete-network");
        }
        let confirmed = ui
            .alert_dialog("delete-network", "删除网络？")
            .description(format_args!(
                "将删除「{}」并断开连接，此操作无法撤销。",
                before.name
            ))
            .confirm("删除")
            .danger()
            .confirmed();
        if confirmed {
            self.disconnect(index);
            self.networks.remove(index);
            if self.selected >= self.networks.len() {
                self.selected = self.networks.len().saturating_sub(1);
            }
            self.page = Page::Devices;
            self.persist();
            ui.toast("已删除网络");
            return;
        }
        if before != self.networks[index].net {
            let needs_restart = before.runtime_differs(&self.networks[index].net);
            self.persist();
            if needs_restart && self.active(index) {
                self.restart(index);
                ui.toast("配置已更新，正在重新连接");
            }
        }
    }

    fn logs_page(&mut self, ui: &mut Ui<'_>) {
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

#[cfg(all(windows, not(test)))]
fn apply_frame() {
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Dwm::*,
        System::Threading::GetCurrentThreadId,
        UI::{Controls::MARGINS, WindowsAndMessaging::*},
    };
    // CPUI 不暴露 HWND；只处理当前 UI 线程的主窗口，跳过工具窗口。
    unsafe extern "system" fn style(hwnd: HWND, _: isize) -> i32 {
        unsafe {
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW == 0 {
                return 1;
            }
            // 将非客户区延伸 1px，让 DWM 绘制阴影，不恢复系统标题栏。
            let margins = MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            };
            DwmExtendFrameIntoClientArea(hwnd, &margins);
            for (attr, value) in [
                (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND),
                (DWMWA_BORDER_COLOR, 0x00e1d5cb), // COLORREF: #cbd5e1
            ] {
                DwmSetWindowAttribute(
                    hwnd,
                    attr as u32,
                    (&raw const value).cast(),
                    size_of_val(&value) as u32,
                );
            }
        }
        0
    }
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), Some(style), 0);
    }
}

impl App for EasyTier {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if !self.engine_started {
            self.engine_started = true;
            if let Some(paths) = &self.paths {
                let (engine, events) =
                    engine::Engine::start(app.waker(), paths.log_dir.clone(), self.settings.log_level);
                self.engine = Some(engine);
                self.events = Some(events);
                let startup: Vec<usize> = self
                    .networks
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.net.startup)
                    .map(|(index, _)| index)
                    .collect();
                for index in startup {
                    self.connect(index);
                }
            }
        }

        let mut incoming = Vec::new();
        if let Some(events) = &self.events {
            while let Ok(event) = events.try_recv() {
                incoming.push(event);
            }
        }
        for event in incoming {
            match event {
                engine::Event::Notice(message) => self.pending_toast = Some(message),
                engine::Event::Snapshot(entries) => {
                    for (id, status) in entries {
                        let Some(entry) = self.networks.iter_mut().find(|entry| entry.net.id == id)
                        else {
                            continue;
                        };
                        let newly_failed = matches!(
                            (&entry.status.state, &status.state),
                            (_, engine::State::Failed(_))
                        ) && entry.status.state != status.state;
                        if newly_failed
                            && let engine::State::Failed(error) = &status.state
                        {
                            self.pending_toast = Some(format!("{}: {error}", entry.net.name));
                        }
                        entry.status = status;
                    }
                }
            }
        }
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        #[cfg(all(windows, not(test)))]
        {
            static FRAME: std::sync::Once = std::sync::Once::new();
            FRAME.call_once(apply_frame);
        }
        if let Some(message) = self.pending_toast.take() {
            ui.toast(message);
        }
        let t = ui.theme();
        let panel = Color::hex(0xf8fafc);
        let mut action = None;
        ui.column().w_fill().h_fill().gap(0).children(|ui| {
            ui.row()
                .w_fill()
                .h(42)
                .px(10)
                .gap(4)
                .bg(panel)
                .drag_window()
                .children(|ui| {
                    ui.row().pr(6).children(|ui| {
                        ui.image(&self.logo).size(26, 26).alt("EasyTier");
                    });
                    for (index, entry) in self.networks.iter().enumerate() {
                        let dot = match &entry.status.state {
                            engine::State::Running => lucide!(DOT, 0x10b981),
                            engine::State::Starting => lucide!(DOT, 0xf59e0b),
                            engine::State::Failed(_) => lucide!(DOT, 0xef4444),
                            engine::State::Stopped => lucide!(DOT, 0x94a3b8),
                        };
                        let active = self.selected == index
                            && matches!(self.page, Page::Devices | Page::Network);
                        let tab_theme = Theme {
                            secondary: Color::hex(0xdbeafe),
                            secondary_foreground: t.accent,
                            foreground: Color::hex(0x475569),
                            control_height: 24.,
                            spacing: 3.,
                            font_size: 13.,
                            ..t
                        };
                        if ui.with_theme(tab_theme, |ui| {
                            let button = ui.button(entry.net.name.as_str()).icon(dot);
                            if active { button.clicked() } else { button.ghost().clicked() }
                        }) {
                            action = Some(Action::Select(index));
                        }
                    }
                    let action_theme = Theme {
                        secondary: Color::hex(0xe6efff),
                        control_height: 28.,
                        ..t
                    };
                    if ui.with_theme(action_theme, |ui| {
                        let add = ui.button("添加网络").icon_only().tooltip("添加网络");
                        if self.page == Page::Add {
                            add.icon(lucide!(PLUS, 0x2563eb)).clicked()
                        } else {
                            add.icon(lucide!(PLUS, 0x475569)).ghost().clicked()
                        }
                    }) {
                        action = Some(Action::Page(Page::Add));
                    }
                    ui.spacer();
                    if ui
                        .button("日志")
                        .icon(lucide!(SCROLL_TEXT, 0x475569))
                        .icon_only()
                        .ghost()
                        .tooltip("日志")
                        .clicked()
                    {
                        action = Some(Action::Page(Page::Logs));
                    }
                    let selected = self.page == Page::Settings;
                    if ui.with_theme(action_theme, |ui| {
                        let gear = ui.button("设置").icon_only().tooltip("设置");
                        if selected {
                            gear.icon(lucide!(SETTINGS, 0x2563eb)).clicked()
                        } else {
                            gear.icon(lucide!(SETTINGS, 0x475569)).ghost().clicked()
                        }
                    }) {
                        action = Some(Action::Page(Page::Settings));
                    }
                    if ui
                        .button("最小化")
                        .icon(lucide!(MINUS, 0x000000))
                        .icon_only()
                        .ghost()
                        .tooltip("最小化")
                        .clicked()
                    {
                        ui.minimize_window();
                    }
                    if ui
                        .button("关闭")
                        .icon(lucide!(X, 0x000000))
                        .icon_only()
                        .ghost()
                        .tooltip("关闭")
                        .clicked()
                    {
                        ui.close_window();
                    }
                });
            match self.page {
                Page::Add => ui.with_theme(
                    Theme {
                        control_height: 30.,
                        ..t
                    },
                    |ui| self.add_network(ui),
                ),
                Page::Settings => ui.with_theme(
                    Theme {
                        control_height: 30.,
                        ..t
                    },
                    |ui| self.preferences(ui),
                ),
                Page::Network => self.network_config(ui),
                Page::Logs => self.logs_page(ui),
                Page::Devices => self.devices_page(ui),
            }
            let (tx, rx) = self
                .networks
                .get(self.selected)
                .filter(|entry| matches!(entry.status.state, engine::State::Running))
                .map(|entry| (entry.status.tx_bps, entry.status.rx_bps))
                .unwrap_or((0, 0));
            ui.row()
                .w_fill()
                .h(28)
                .px(12)
                .gap(6)
                .bg(panel)
                .children(|ui| {
                    ui.image(lucide!(ARROW_UP)).size(16, 16);
                    ui.text(format_args!("上传 {}", format_rate(tx)))
                        .text_size(12)
                        .muted();
                    ui.image(lucide!(ARROW_DOWN)).size(16, 16);
                    ui.text(format_args!("下载 {}", format_rate(rx)))
                        .text_size(12)
                        .muted();
                    ui.spacer();
                    ui.text(format_args!("EasyTier v{}", easytier::VERSION))
                        .text_size(12)
                        .muted();
                });
        });
        if let Some(action) = action {
            match action {
                Action::Select(index) => {
                    self.selected = index;
                    self.page = Page::Devices;
                }
                Action::Page(page) => {
                    self.page = page;
                    if page == Page::Logs {
                        self.reload_logs();
                    }
                }
            }
        }
    }
}

fn main() -> Result<(), cpui::Error> {
    platform::ensure_elevated();
    let config_path = config::config_path();
    let (loaded, warning) = config::load(&config_path);
    let log_dir = config::log_dir();
    let log_file = log_dir.join("easytier.log");
    let mut app = EasyTier::new(
        loaded,
        Paths {
            config: config_path,
            log_dir,
            log_file,
        },
    );
    if warning.is_some() {
        app.pending_toast = warning;
    }
    let options = Options::new("EasyTier")
        .size(640, 480)
        .resizable(false)
        .decorations(false)
        .theme(light_theme())
        .icon(app.logo.clone());
    cpui::run(options, app)
}

#[test]
fn rocket_stays_inside_canvas() {
    let icon = lucide!(ROCKET);
    let alpha = |x: usize, y: usize| icon.rgba()[(y * 48 + x) * 4 + 3];
    assert!((0..48).all(|i| alpha(0, i) == 0 && alpha(47, i) == 0));
    assert!(alpha(8, 24) > 0);
}

#[test]
fn single_peer() {
    let mut form = AddForm::default();
    form.draft = Some("  udp://192.0.2.1:11010  ".into());
    form.confirm_peer();
    assert_eq!(
        form.peers,
        "tcp://public.easytier.top:11010\nudp://192.0.2.1:11010"
    );
    assert!(form.draft.is_none() && !form.editing);
}

#[cfg(test)]
fn example() -> EasyTier {
    let home = NetworkEntry {
        net: config::Network {
            id: "0d9c52b1-0000-4000-8000-000000000001".into(),
            name: "家庭网络".into(),
            secret: "demo".into(),
            hostname: "DESKTOP-LI".into(),
            peers: vec!["tcp://public.easytier.top:11010".into()],
            startup: true,
            protocol: config::Protocol::Auto,
            encrypted: true,
        },
        status: engine::Status {
            state: engine::State::Running,
            ipv4: Some("10.144.0.1".into()),
            hostname: Some("DESKTOP-LI".into()),
            peers: vec![
                engine::Peer {
                    name: "Synology-NAS".into(),
                    ipv4: Some("10.144.0.2".into()),
                    cost: 1,
                    latency_ms: Some(12),
                },
                engine::Peer {
                    name: "MacBook-Pro".into(),
                    ipv4: Some("10.144.0.3".into()),
                    cost: 2,
                    latency_ms: Some(95),
                },
                engine::Peer {
                    name: "PublicServer_108468cc7eec".into(),
                    ipv4: None,
                    cost: 1,
                    latency_ms: Some(8),
                },
            ],
            tx_bps: 1_280_000,
            rx_bps: 5_640_000,
        },
    };
    let studio = NetworkEntry {
        net: config::Network {
            id: "0d9c52b1-0000-4000-8000-000000000002".into(),
            name: "工作室".into(),
            secret: "demo".into(),
            hostname: String::new(),
            peers: vec!["udp://192.0.2.10:11010".into()],
            startup: false,
            protocol: config::Protocol::Udp,
            encrypted: false,
        },
        status: engine::Status::default(),
    };
    EasyTier {
        logo: Bitmap::from_png(include_bytes!("../logo.png")).unwrap(),
        add: AddForm::default(),
        networks: vec![home, studio],
        selected: 0,
        page: Page::Devices,
        settings: config::Settings::default(),
        paths: None,
        engine: None,
        events: None,
        engine_started: false,
        log_text: String::new(),
        pending_toast: None,
    }
}

#[test]
fn preview() {
    let mut target = cpui::Offscreen::new(640., 480., 2.).unwrap();
    let mut ctx = cpui::Context::new(light_theme());
    let mut last = Vec::new();
    for (selected, view, name) in [
        (0usize, Page::Devices, "preview"),
        (1, Page::Devices, "offline"),
        (0, Page::Settings, "settings"),
        (0, Page::Add, "add"),
        (0, Page::Add, "single"),
        (0, Page::Add, "five-peers"),
        (0, Page::Add, "batch"),
        (0, Page::Network, "network"),
        (0, Page::Logs, "logs"),
    ] {
        let mut app = example();
        app.selected = selected;
        app.page = view;
        app.log_text = "2026-01-01 INFO easytier started\n".into();
        if name == "single" {
            app.add.draft = Some(String::new());
        }
        if name == "batch" {
            app.add.editing = true;
        }
        if name == "five-peers" {
            for n in 1..=4 {
                app.add.peers.push_str(&format!("\nudp://192.0.2.{n}:11010"));
            }
            assert_eq!(app.add.peers.lines().count(), 5);
        }
        target.invalidate();
        ctx.frame(&mut target, &mut app);
        let pixels = &target.snapshot().pixels;
        assert!(pixels.iter().any(|&p| p != pixels[0]));
        assert!(pixels != &last, "{name} did not change");
        last.clone_from(pixels);
        if let Ok(dir) = std::env::var("PREVIEW_DIR") {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{name}.raw")),
                pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
}
