use anyhow::Result;
use cpui::{Context, Offscreen};
use easytier::proto::{
    api::{instance::Route, manage::MyNodeInfo},
    common::Ipv4Inet,
};
use linc_app::{
    app::{EasyTier, Page},
    config::{Config, LogLevel, Network, NetworkDraft, NetworkEntry, NetworkMeta, Settings},
    engine::{Peer, State, Status},
    i18n::Language,
    theme,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

fn inet(address: &str) -> Ipv4Inet {
    format!("{address}/24").parse().unwrap()
}

fn peer(
    peer_id: u32,
    name: &str,
    is_public: bool,
    ipv4: Option<&str>,
    cost: i32,
    latency_ms: u64,
    loss_percent: Option<u8>,
    bps: u64,
) -> Peer {
    Peer {
        name: name.into(),
        is_public,
        ipv4: ipv4.map(str::to_owned),
        route: Route {
            peer_id,
            ipv4_addr: ipv4.map(inet),
            next_hop_peer_id: if cost > 1 { 2 } else { 0 },
            cost,
            hostname: name.into(),
            ..Default::default()
        },
        protocols: String::new(),
        overlay: false,
        tx_bytes: None,
        rx_bytes: None,
        tx_bps: bps * 1024,
        rx_bps: 0,
        loss_percent,
        latency_ms: Some(latency_ms),
    }
}

fn config() -> Result<Config> {
    let draft = NetworkDraft {
        name: "家庭网络".into(),
        hostname: "书房主机".into(),
        peers: vec!["tcp://public.easytier.top:11010".into()],
        ..Default::default()
    };
    let network = Network::new(
        Uuid::new_v4(),
        NetworkMeta {
            startup: false,
            public_derp: false,
        },
        &draft,
    )?;
    let status = Status {
        state: State::Running,
        ipv4: Some("10.144.0.1".into()),
        node: MyNodeInfo {
            virtual_ipv4: Some(inet("10.144.0.1")),
            hostname: "书房主机".into(),
            version: "2.7.1".into(),
            peer_id: 1,
            ..Default::default()
        },
        peers: vec![
            peer(2, "公益服务器", true, None, 1, 18, None, 14),
            peer(3, "阿里云中继", false, None, 1, 28, None, 80),
            peer(4, "办公室主机", false, Some("10.144.0.2"), 2, 60, None, 124),
            peer(5, "手机", false, Some("10.144.0.3"), 1, 160, None, 56),
        ],
        tx_bps: 180 * 1024,
        rx_bps: 94 * 1024,
    };
    Ok(Config {
        settings: Settings {
            language: Language::ZhCn,
            hostname: "书房主机".into(),
            log_level: LogLevel::Info,
            log_count: 10,
            launch: false,
            silent: false,
        },
        networks: vec![NetworkEntry {
            net: network,
            status,
        }],
    })
}

fn render(page: Page, path: &Path) -> Result<()> {
    let mut app = EasyTier::preview(config()?, page, 0)?;
    let mut target = Offscreen::new(640.0, 480.0, 2.0)?;
    let mut ctx = Context::new(theme::light());
    let mut output = ctx.frame(&mut target, &mut app);
    while output.repaint {
        std::thread::sleep(Duration::from_millis(16));
        output = ctx.frame(&mut target, &mut app);
    }
    let snapshot = target.snapshot();
    let (width, height) = (snapshot.width, snapshot.height);
    let radius = 24.0;
    let mut rgba = Vec::with_capacity(snapshot.pixels.len() * 4);
    for y in 0..height {
        for x in 0..width {
            let pixel = snapshot.pixels[(y * width + x) as usize];
            let dx = inset(x, width, radius);
            let dy = inset(y, height, radius);
            let coverage = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            let alpha = (coverage * (pixel >> 24) as f32).round() as u8;
            rgba.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, alpha]);
        }
    }
    Ok(std::fs::write(
        path,
        cpui_render::png::encode(width, height, &rgba),
    )?)
}

fn inset(position: u32, length: u32, radius: f32) -> f32 {
    let position = position as f32 + 0.5;
    if position < radius {
        radius - position
    } else if position > length as f32 - radius {
        position - (length as f32 - radius)
    } else {
        0.0
    }
}

fn main() -> Result<()> {
    Language::ZhCn.install();
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/screenshots"));
    std::fs::create_dir_all(&dir)?;
    let dir = Path::new(&dir);
    render(Page::Devices, &dir.join("network.png"))?;
    render(Page::Settings, &dir.join("settings.png"))?;
    Ok(())
}
