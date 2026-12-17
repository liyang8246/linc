use super::*;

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
        logo: Bitmap::from_png(include_bytes!("../../logo.png")).unwrap(),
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
    let mut ctx = cpui::Context::new(view::light_theme());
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
                app.add
                    .peers
                    .push_str(&format!("\nudp://192.0.2.{n}:11010"));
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
                pixels
                    .iter()
                    .flat_map(|p| p.to_le_bytes())
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
}
