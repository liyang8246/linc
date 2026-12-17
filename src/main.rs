#![windows_subsystem = "windows"]
use cpui::{App, Bitmap, Color, Options, Style, Theme, Ui};

mod paths;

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

const TABS: [(usize, &str); 3] = [(0, "家庭网络"), (1, "工作室"), (2, "游戏联机")];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Devices,
    Settings,
    Network,
    Add,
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

struct EasyTier {
    logo: Bitmap,
    add: AddForm,
    tab: usize,
    online: [bool; 3],
    startup: [bool; 3],
    page: Page,
    language: usize,
    appearance: usize,
    launch: bool,
    tray: bool,
    close_action: usize,
    log_level: usize,
    updates: bool,
    protocol: [usize; 3],
    encrypted: [bool; 3],
    reconnect: [bool; 3],
}

fn demo() -> EasyTier {
    EasyTier {
        logo: Bitmap::from_png(include_bytes!("../logo.png")).unwrap(),
        add: AddForm::default(),
        tab: 0,
        online: [true, true, false],
        startup: [true, false, false],
        page: Page::Devices,
        language: 0,
        appearance: 0,
        launch: true,
        tray: false,
        close_action: 0,
        log_level: 0,
        updates: true,
        protocol: [0, 1, 0],
        encrypted: [true; 3],
        reconnect: [true, true, false],
    }
}

fn theme() -> Theme {
    Theme {
        border: Color::hex(0xe2e8f0),
        muted_foreground: Color::hex(0x64748b),
        ..Theme::light().with_accent(Color::hex(0x2563eb))
    }
}

fn network_tools(ui: &mut Ui<'_>, startup: &mut bool, page: &mut Page) {
    let t = ui.theme();
    let tools = Theme {
        radius: 0.,
        control_height: 30.,
        foreground: t.muted_foreground,
        ..t
    };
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
                    *page = Page::Network;
                }
                ui.container(Style::default().w(1).h(30).bg(t.border));
                ui.button("分享网络")
                    .icon(lucide!(SHARE_2))
                    .icon_only()
                    .ghost()
                    .tooltip("分享网络");
            });
        });
}

fn devices(ui: &mut Ui<'_>, tab: usize, online: bool) {
    let t = ui.theme();
    let net = 144 + tab;
    if !online {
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
    let local = (lucide!(MONITOR), "DESKTOP-LI", 1, 0);
    let rows: &[_] = match tab {
        1 => &[
            local,
            (lucide!(SERVER), "Build-Server", 6, 4),
            (lucide!(HARD_DRIVE), "Studio-NAS", 12, 3),
            (lucide!(LAPTOP), "Design-Mac", 18, 4),
        ],
        2 => &[
            local,
            (lucide!(MONITOR), "Player-02", 2, 4),
            (lucide!(LAPTOP), "Legion-R9000", 7, 2),
        ],
        _ => &[
            local,
            (lucide!(HARD_DRIVE), "Synology-NAS", 2, 4),
            (lucide!(LAPTOP), "MacBook-Pro", 3, 3),
            (lucide!(SMARTPHONE), "Pixel-8", 5, 2),
            (lucide!(SERVER), "Ubuntu-Server", 8, 4),
        ],
    };
    let [name_w, ip_w, link_w] = [220, 140, 120];
    ui.column()
        .w_fill()
        .h_fill()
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
                    ui.text(format_args!("设备 · {}", rows.len()))
                        .w(name_w)
                        .text_size(12)
                        .muted();
                    ui.text("虚拟 IP").w(ip_w).text_size(12).muted();
                    ui.text("连接方式").w(link_w).text_size(12).muted();
                    ui.text("信号").text_size(12).muted();
                });
            for &(icon, name, last, bars) in rows {
                ui.container(Style::default().w_fill().h(1).bg(t.border));
                ui.row().w_fill().h_fill().px(16).gap(0).children(|ui| {
                    ui.row().w(name_w).gap(6).children(|ui| {
                        ui.image(icon).size(16, 16);
                        ui.text(name).text_size(13);
                        if last == 1 {
                            ui.badge("本机").primary();
                        }
                    });
                    ui.text(format_args!("10.{net}.0.{last}")).w(ip_w).text_size(13);
                    if last == 1 {
                        ui.text("—").w(link_w);
                        ui.text("—");
                    } else {
                        let (symbol, label, color) = if bars == 2 {
                            (lucide!(RADIO_TOWER, 0xd97706), "中继", Color::hex(0xd97706))
                        } else {
                            (lucide!(CABLE, 0x059669), "直连", Color::hex(0x059669))
                        };
                        ui.row().w(link_w).gap(6).children(|ui| {
                            ui.image(symbol).size(16, 16);
                            ui.text(label).text_size(13).text_color(color);
                        });
                        ui.row().gap(2).items_end().children(|ui| {
                            for n in 1..=4 {
                                let fill = if n <= bars { color } else { t.border };
                                ui.container(Style::default().w(3).h((4 * n) as f32).bg(fill));
                            }
                        });
                    }
                    ui.spacer();
                    ui.image(lucide!(CHEVRON_RIGHT)).size(16, 16);
                });
            }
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

fn setting_row(ui: &mut Ui<'_>, height: i32, icon: &Bitmap, label: &str, control: impl FnOnce(&mut Ui<'_>)) {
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
    fn add_network(&mut self, ui: &mut Ui<'_>) {
        let form = &mut self.add;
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
                        ui.text_input(&mut form.node).placeholder("DESKTOP-LI").w(326);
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
                            let count = form.peers.lines().filter(|line| !line.trim().is_empty()).count();
                            ui.toast(format_args!("已模拟添加「{}」· {count} 个节点", form.name.trim()))
                                .success();
                            *form = AddForm::default();
                            self.page = Page::Devices;
                        }
                    }
                });
            });
    }

    fn preferences(&mut self, ui: &mut Ui<'_>) {
        ui.column().w_fill().h_fill().p(16).gap(16).children(|ui| {
            group(ui, |ui| {
                setting(ui, lucide!(LANGUAGES), "界面语言", |ui| {
                    ui.select(
                        &mut self.language,
                        &[(0, "简体中文"), (1, "English"), (2, "繁體中文")],
                    )
                    .w(164);
                });
                divider(ui);
                setting(ui, lucide!(SUN), "外观", |ui| {
                    ui.select(&mut self.appearance, &[(0, "浅色"), (1, "深色"), (2, "跟随系统")])
                        .w(164);
                });
            });
            group(ui, |ui| {
                setting(ui, lucide!(ROCKET), "开机启动 EasyTier", |ui| {
                    ui.switch(&mut self.launch, "");
                });
                divider(ui);
                setting(ui, lucide!(PANEL_BOTTOM), "启动时最小化到托盘", |ui| {
                    ui.switch(&mut self.tray, "");
                });
                divider(ui);
                setting(ui, lucide!(X), "关闭窗口时", |ui| {
                    ui.select(
                        &mut self.close_action,
                        &[(0, "最小化到托盘"), (1, "退出 EasyTier")],
                    )
                    .w(164);
                });
            });
            group(ui, |ui| {
                setting(ui, lucide!(SCROLL_TEXT), "日志级别", |ui| {
                    ui.select(
                        &mut self.log_level,
                        &[
                            (0, "信息 (Info)"),
                            (1, "警告 (Warn)"),
                            (2, "错误 (Error)"),
                            (3, "调试 (Debug)"),
                        ],
                    )
                    .w(164);
                });
                divider(ui);
                setting(ui, lucide!(REFRESH_CW), "自动检查更新", |ui| {
                    ui.switch(&mut self.updates, "");
                });
            });
        });
    }

    fn network_config(&mut self, ui: &mut Ui<'_>) {
        let tab = self.tab;
        ui.column().w_fill().h_fill().px(20).gap(0).children(|ui| {
            ui.row().h(50).gap(6).children(|ui| {
                if ui
                    .button("返回")
                    .icon(lucide!(ARROW_LEFT))
                    .icon_only()
                    .ghost()
                    .clicked()
                {
                    self.page = Page::Devices;
                }
                ui.text(TABS[tab].1).font_semibold().text_size(15);
                ui.text("网络配置").muted().text_size(12);
            });
            group(ui, |ui| {
                setting(ui, lucide!(WIFI), "首选协议", |ui| {
                    ui.select(
                        &mut self.protocol[tab],
                        &[(0, "自动"), (1, "UDP"), (2, "TCP"), (3, "QUIC")],
                    )
                    .w(130);
                });
                divider(ui);
                setting(ui, lucide!(ROCKET), "开机自动连接", |ui| {
                    ui.switch(&mut self.startup[tab], "");
                });
                divider(ui);
                setting(ui, lucide!(REFRESH_CW), "断线自动重连", |ui| {
                    ui.switch(&mut self.reconnect[tab], "");
                });
                divider(ui);
                setting(ui, lucide!(SHIELD_CHECK), "数据加密", |ui| {
                    ui.switch(&mut self.encrypted[tab], "");
                });
            });
        });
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
    fn ui(&mut self, ui: &mut Ui<'_>) {
        #[cfg(all(windows, not(test)))]
        {
            static FRAME: std::sync::Once = std::sync::Once::new();
            FRAME.call_once(apply_frame);
        }
        let t = ui.theme();
        let panel = Color::hex(0xf8fafc);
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
                    for (index, name) in TABS {
                        let dot = if self.online[index] {
                            lucide!(DOT, 0x10b981)
                        } else {
                            lucide!(DOT, 0x94a3b8)
                        };
                        let active = self.tab == index && matches!(self.page, Page::Devices | Page::Network);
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
                            let button = ui.button(name).icon(dot);
                            if active {
                                button.clicked()
                            } else {
                                button.ghost().clicked()
                            }
                        }) {
                            self.tab = index;
                            self.page = Page::Devices;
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
                        self.page = Page::Add;
                    }
                    ui.spacer();
                    ui.button("日志")
                        .icon(lucide!(SCROLL_TEXT, 0x475569))
                        .icon_only()
                        .ghost()
                        .tooltip("日志");
                    let selected = self.page == Page::Settings;
                    if ui.with_theme(action_theme, |ui| {
                        let gear = ui.button("设置").icon_only().tooltip("设置");
                        if selected {
                            gear.icon(lucide!(SETTINGS, 0x2563eb)).clicked()
                        } else {
                            gear.icon(lucide!(SETTINGS, 0x475569)).ghost().clicked()
                        }
                    }) {
                        self.page = Page::Settings;
                    }
                    if ui
                        .button("最小化")
                        .icon(lucide!(MINUS, 0x000000))
                        .icon_only()
                        .ghost()
                        .clicked()
                    {
                        ui.minimize_window();
                    }
                    if ui
                        .button("关闭")
                        .icon(lucide!(X, 0x000000))
                        .icon_only()
                        .ghost()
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
                Page::Devices => {
                    let online = &mut self.online[self.tab];
                    let net = 144 + self.tab;
                    let ip = format!("10.{net}.0.1");
                    ui.column().w_fill().h_fill().p(10).gap(10).children(|ui| {
                        ui.row()
                            .w_fill()
                            .h(72)
                            .px(16)
                            .gap(8)
                            .bg(panel)
                            .rounded(12)
                            .children(|ui| {
                                ui.column().w(140).gap(4).children(|ui| {
                                    ui.text(TABS[self.tab].1).text_size(16).font_semibold();
                                    if *online {
                                        ui.badge("已连接").success();
                                    } else {
                                        ui.badge("未连接");
                                    }
                                });
                                ui.container(Style::default().w(1).h(40).bg(t.border));
                                ui.column().px(10).gap(2).children(|ui| {
                                    ui.text("本机虚拟 IP").text_size(12).muted();
                                    ui.row().gap(4).children(|ui| {
                                        ui.text(if *online { &ip } else { "—" })
                                            .text_size(16)
                                            .font_semibold();
                                        if ui
                                            .button("复制 IP")
                                            .icon(lucide!(COPY))
                                            .icon_only()
                                            .ghost()
                                            .small()
                                            .disabled(!*online)
                                            .tooltip("复制 IP")
                                            .clicked()
                                        {
                                            ui.copy_text(&ip);
                                            ui.toast("已复制 IP");
                                        }
                                    });
                                });
                                ui.spacer();
                                network_tools(ui, &mut self.startup[self.tab], &mut self.page);
                                if ui
                                    .button(if *online { "断开连接" } else { "连接网络" })
                                    .primary()
                                    .icon(lucide!(POWER, 0xffffff))
                                    .clicked()
                                {
                                    *online = !*online;
                                }
                            });
                        devices(ui, self.tab, *online);
                    });
                }
            }
            let online = &self.online[self.tab];
            ui.row().w_fill().h(28).px(12).gap(6).bg(panel).children(|ui| {
                ui.image(lucide!(ARROW_UP)).size(16, 16);
                ui.text(if *online {
                    ["上传 1.28 MB/s", "上传 3.16 MB/s", "上传 86 KB/s"][self.tab]
                } else {
                    "上传 0 MB/s"
                })
                .text_size(12)
                .muted();
                ui.image(lucide!(ARROW_DOWN)).size(16, 16);
                ui.text(if *online {
                    ["下载 5.64 MB/s", "下载 9.72 MB/s", "下载 142 KB/s"][self.tab]
                } else {
                    "下载 0 MB/s"
                })
                .text_size(12)
                .muted();
                ui.spacer();
                ui.text("EasyTier v2.4.5").text_size(12).muted();
            });
        });
    }
}

fn main() -> Result<(), cpui::Error> {
    let app = demo();
    let options = Options::new("EasyTier")
        .size(640, 480)
        .resizable(false)
        .decorations(false)
        .theme(theme())
        .icon(app.logo.clone());
    cpui::run(options, app)
}

#[test]
fn rocket_stays_inside_canvas() {
    let icon = lucide!(ROCKET);
    let alpha = |x: usize, y: usize| icon.rgba()[(y * 48 + x) * 4 + 3];
    assert!((0..48).all(|i| alpha(0, i) == 0 && alpha(i, 47) == 0));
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

#[test]
fn preview() {
    let mut target = cpui::Offscreen::new(640., 480., 2.).unwrap();
    let mut ctx = cpui::Context::new(theme());
    let mut app = demo();
    let mut last = Vec::new();
    for (tab, view, page) in [
        (0, Page::Devices, "preview"),
        (1, Page::Devices, "studio"),
        (2, Page::Devices, "offline"),
        (0, Page::Settings, "settings"),
        (0, Page::Add, "add"),
        (0, Page::Add, "single"),
        (0, Page::Add, "five-peers"),
        (0, Page::Add, "batch"),
    ] {
        app.add.editing = page == "batch";
        app.add.draft = (page == "single").then(String::new);
        if page == "five-peers" {
            for n in 1..=4 {
                app.add.peers.push_str(&format!("\nudp://192.0.2.{n}:11010"));
            }
            assert_eq!(app.add.peers.lines().count(), 5);
        }
        app.tab = tab;
        app.page = view;
        target.invalidate();
        ctx.frame(&mut target, &mut app);
        let pixels = &target.snapshot().pixels;
        assert!(pixels.iter().any(|&p| p != pixels[0]));
        assert!(pixels != &last, "{page} did not change");
        last.clone_from(pixels);
        if let Ok(dir) = std::env::var("PREVIEW_DIR") {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{page}.raw")),
                pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
}
