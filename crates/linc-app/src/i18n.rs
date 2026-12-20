use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    System,
    ZhCn,
    EnUs,
}

static CHINESE: AtomicBool = AtomicBool::new(false);

impl Language {
    pub fn apply(self) {
        let chinese = match self {
            Self::System => cpui::preferred_languages()
                .first()
                .is_some_and(|tag| tag.starts_with("zh")),
            Self::ZhCn => true,
            Self::EnUs => false,
        };
        CHINESE.store(chinese, Ordering::Relaxed);
    }
}

pub fn locale() -> cpui::Locale {
    if chinese() {
        cpui::Locale::zh_cn()
    } else {
        cpui::Locale::en()
    }
}

pub fn chinese() -> bool {
    CHINESE.load(Ordering::Relaxed)
}

macro_rules! messages {
    ($($id:ident: $zh:literal, $en:literal;)*) => {
        $(pub fn $id() -> &'static str { if chinese() { $zh } else { $en } })*
    };
}

messages! {
    auto: "自动", "Auto";
    info: "信息 (Info)", "Info";
    warn: "警告 (Warn)", "Warn";
    error: "错误 (Error)", "Error";
    debug: "调试 (Debug)", "Debug";
    language: "语言", "Language";
    system: "跟随系统", "System";
    launch: "开机自启", "Launch at login";
    silent: "静默启动", "Start in tray";
    network_hostname_hint: "留空则使用常规设置中的本机名称", "Leave blank to use the default device name";
    easytier_settings: "EasyTier 设置", "EasyTier settings";
    off: "关闭", "Off";
    log_count: "日志数量", "Log files to keep";
    log_dir: "日志目录", "Log folder";
    open_folder: "打开目录", "Open folder";
    clear_logs: "清理日志", "Clear logs";
    clear_confirm: "删除所有历史日志？当前日志将保留。", "Delete all archived logs? The current log will be kept.";
    cleared: "历史日志已清理", "Archived logs cleared";
    restart: "日志数量已保存，重启 Linc 后生效", "Log count saved. Restart Linc to apply.";
    reconnect: "本机名称已保存，下次连接时生效", "Device name saved. Applies on next connection.";
    about: "关于", "About";
    linc_version: "Linc 版本", "Linc version";
    easytier_version: "EasyTier 版本", "EasyTier version";
    log_level: "日志级别", "Log level";
    settings: "设置", "Settings";
    minimize: "最小化", "Minimize";
    close: "关闭到托盘", "Close to tray";
    open_window: "打开主窗口", "Open Linc";
    quit: "退出", "Quit";
    settings_saved: "设置已保存", "Settings saved";
    imported: "已从剪贴板导入配置", "Configuration imported from clipboard";
    network_added: "已添加网络", "Network added";
    network_saved: "网络配置已保存", "Network settings saved";
    network_deleted: "已删除网络", "Network deleted";
    ip_copied: "已复制 IP 地址", "IP address copied";
    share_copied: "已复制网络配置，仅分享给可信的人", "Network configuration copied. Share only with people you trust.";
    startup_on: "已开启启动时自动连接", "Auto-connect enabled";
    startup_off: "已关闭启动时自动连接", "Auto-connect disabled";
    disconnected: "已断开", "Disconnected";
    connection_failed: "连接失败，请检查网络配置", "Connection failed. Check network settings.";
    add_network: "添加网络", "Add network";
    advanced: "高级设置", "Advanced settings";
    latency_first: "延迟优先", "Prefer low latency";
    latency_hint: "优先选择延迟更低的路径", "Prefer paths with lower latency";
    magic_dns: "魔法 DNS", "Magic DNS";
    dns_hint: "通过节点名称解析虚拟 IP", "Resolve virtual IPs by device name";
    relay_udp: "UDP 广播中继", "Relay UDP broadcasts";
    relay_hint: "在节点间中继 UDP 广播包", "Relay UDP broadcasts between peers";
    physical: "仅使用物理网卡", "Physical adapters only";
    physical_hint: "避免通过虚拟网卡连接其他节点", "Avoid virtual adapters when connecting to peers";
    no_ipv6: "禁用 IPv6", "Disable IPv6";
    ipv6_hint: "不使用 IPv6 建立连接", "Do not connect over IPv6";
    no_upnp: "禁用 UPnP", "Disable UPnP";
    upnp_hint: "不使用 UPnP 自动映射端口", "Do not map ports automatically with UPnP";
    kcp: "KCP 代理", "KCP proxy";
    kcp_hint: "通过 KCP 代理 TCP 流量", "Proxy TCP traffic over KCP";
    quic: "QUIC 代理", "QUIC proxy";
    quic_hint: "通过 QUIC 代理 TCP 流量", "Proxy TCP traffic over QUIC";
    no_tcp: "禁用 TCP 打洞", "Disable TCP hole punching";
    tcp_hint: "不通过 TCP 尝试穿透 NAT", "Skip TCP NAT traversal";
    no_udp: "禁用 UDP 打洞", "Disable UDP hole punching";
    udp_hint: "不通过 UDP 尝试穿透 NAT", "Skip UDP NAT traversal";
    p2p: "P2P 模式", "P2P mode";
    disabled: "禁用 P2P", "Disabled";
    only: "仅 P2P", "P2P only";
    lazy: "延迟 P2P", "Lazy P2P";
    protocol: "首选协议", "Preferred protocol";
    routes: "自定义路由", "Custom routes";
    add_route: "添加路由", "Add route";
    remove_route: "移除路由", "Remove route";
    cidr: "每行一个 CIDR 网段", "One CIDR per line";
    subnets: "子网代理", "Subnet proxy";
    add_subnet: "添加子网", "Add subnet";
    remove_subnet: "移除子网", "Remove subnet";
    peers: "初始节点", "Initial peers";
    add_peer: "添加节点", "Add peer";
    remove_peer: "移除节点", "Remove peer";
    peer_hint: "每行一个初始节点", "One peer per line";
    done: "完成", "Done";
    bulk: "批量编辑", "Bulk edit";
    subnet_hint: "网段，例如 192.168.1.0", "Subnet, e.g. 192.168.1.0";
    host: "域名或 IP", "Domain or IP";
    prefix: "掩码", "Prefix";
    port: "端口", "Port";
    cancel_add: "取消添加", "Cancel";
    general: "常规设置", "General";
    name: "网络名称", "Network name";
    name_hint: "输入要创建或加入的网络名称", "Network to create or join";
    password: "网络密码", "Network password";
    password_hint: "输入网络密码", "Enter network password";
    hostname: "本机名称", "Device name";
    hostname_hint: "留空使用系统主机名", "System hostname";
    startup: "随软件启动", "Connect when Linc starts";
    encryption: "数据加密", "Encrypt traffic";
    delete_network: "删除网络", "Delete network";
    cancel: "取消", "Cancel";
    import: "从剪贴板导入", "Import from clipboard";
    save: "保存", "Save";
    delete_title: "删除网络？", "Delete network?";
    delete: "删除", "Delete";
    invalid_mtu: "MTU 必须为 1–65535", "MTU must be between 1 and 65535";
    invalid_network: "请检查初始节点、子网和路由格式", "Check peer URLs, subnet and route formats";
    invalid_clipboard: "剪贴板中没有有效的网络配置", "No valid network on the clipboard";
    configure: "网络配置", "Network settings";
    share: "分享网络", "Share network";
    ipv4: "虚拟 IPv4 地址", "Virtual IPv4 address";
    proxy: "代理网段", "Proxied subnets";
    link: "连接", "Connection";
    local: "本机", "Local";
    direct: "直连", "Direct";
    relay: "中继", "Relay";
    nat_unknown: "NAT 未知", "Unknown NAT";
    public_ip: "公网", "Public IP";
    no_pat: "无 PAT", "No PAT";
    cone: "全锥形", "Full cone";
    restricted: "地址受限", "Address restricted";
    port_restricted: "端口受限", "Port restricted";
    symmetric: "对称型", "Symmetric";
    firewall: "对称防火墙", "Symmetric firewall";
    inc: "对称递增", "Symmetric (increasing)";
    dec: "对称递减", "Symmetric (decreasing)";
    hop: "下一跳", "Next hop";
    quality: "质量", "Quality";
    upload: "上传", "Upload";
    download: "下载", "Download";
    core: "内核", "Core";
    empty: "连接网络后可查看设备", "Connect to a network to view devices";
    ip: "虚拟 IP", "Virtual IP";
    link_type: "连接方式", "Link";
    signal: "信号", "Signal";
    speed: "网速", "Speed";
    details: "信息", "Info";
    public: "公共", "Public";
    device_details: "设备详情", "Device details";
    or: "或", "or";
    connected: "已连接", "Connected";
    starting: "连接中", "Connecting";
    stopped: "未连接", "Disconnected";
    local_ip: "本机虚拟 IP", "Local virtual IP";
    copy: "复制 IP", "Copy IP";
    disconnect: "断开连接", "Disconnect";
    connecting: "连接中...", "Connecting...";
    connect: "连接网络", "Connect";
    latency: "延迟", "Latency";
    loss: "丢包", "Loss";
    devices: "设备", "Devices";
    peer: "节点", "Peer";
}

pub fn delete_message(name: &str) -> String {
    if chinese() {
        format!("将删除「{name}」并断开连接，此操作无法撤销。")
    } else {
        format!("Disconnect and delete “{name}”? This cannot be undone.")
    }
}
