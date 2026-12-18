//! OpenTether egui/eframe app.
//!
//! Desktop: starts an embedded bridge (or connects to `--bridge-url`) and opens the panel window.
//! Web: connects to the bridge WebSocket (same origin by default, or `?ws=ws://host:port/ws`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bridge;
mod clock;
mod connection;
mod liveview;
mod panel;
mod protocol;
mod theme;

use app::App;

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut demo = false;
    let mut port: u16 = 0; // 0 = ephemeral port for the embedded bridge
    let mut host: Option<String> = None;
    let mut bridge_url: Option<String> = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--demo" => demo = true,
            "--port" => {
                i += 1;
                if let Some(p) = args.get(i).and_then(|s| s.parse().ok()) {
                    port = p;
                }
            }
            "--host" => {
                i += 1;
                host = args.get(i).cloned();
            }
            "--bridge-url" => {
                i += 1;
                bridge_url = args.get(i).cloned();
            }
            "--version" | "-V" => {
                println!("OpenTether {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!(
                    "opentether-app {} [--demo] [--port PORT] [--host CAMERA_IP] [--bridge-url ws://127.0.0.1:8060/ws]\n\
                     Desktop app with an embedded bridge (WebSocket on 127.0.0.1). Use --demo for a simulated camera.",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            other => eprintln!("unknown argument: {other}"),
        }
        i += 1;
    }

    let mut bridge_handle = None;
    let ws_url = match bridge_url {
        Some(url) => url,
        None => {
            let controller = match opentether_bridge::default_controller(demo, host.as_deref()) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("OpenTether: {e}");
                    std::process::exit(1);
                }
            };
            match opentether_bridge::start(controller, port, None) {
                Ok(bridge) => {
                    let url = format!("ws://127.0.0.1:{}/ws", bridge.port());
                    bridge_handle = Some(bridge);
                    url
                }
                Err(e) => {
                    eprintln!("OpenTether: {e}");
                    std::process::exit(1);
                }
            }
        }
    };

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("OpenTether")
        .with_inner_size([440.0, 1000.0])
        .with_min_inner_size([360.0, 560.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "OpenTether",
        options,
        Box::new(move |cc| {
            let app = App::new(cc, ws_url.clone(), bridge_handle.take());
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        eprintln!("OpenTether: {e}");
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        let Some(window) = web_sys::window() else { return };
        let location = window.location();
        let host = location.host().unwrap_or_default();
        let protocol = location.protocol().unwrap_or_else(|_| "http:".to_string());
        let ws_proto = if protocol == "https:" { "wss" } else { "ws" };
        let mut url = format!("{ws_proto}://{host}/ws");
        let search = location.search().unwrap_or_default();
        for part in search.trim_start_matches('?').split('&') {
            if let Some(v) = part.strip_prefix("ws=") {
                if !v.is_empty() {
                    url = percent_decode(v);
                }
            }
        }
        let Some(canvas) = window
            .document()
            .and_then(|d| d.get_element_by_id("the_canvas_id"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        else {
            return;
        };
        let app_url = url.clone();
        let creator: eframe::AppCreator<'static> =
            Box::new(move |cc| Ok(Box::new(App::new(cc, app_url.clone(), None))));
        let runner = eframe::WebRunner::new();
        let _ = runner.start(canvas, eframe::WebOptions::default(), creator).await;
    });
}

#[cfg(target_arch = "wasm32")]
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
