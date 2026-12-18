//! Standalone bridge server: serves the built web UI at `/` and the WebSocket API at `/ws`.
//!
//! Run the web UI in a browser:
//!   opentether-bridge [--demo] [--port 8060] [--static-dir crates/opentether-app/dist] [--host CAMERA_IP]

use opentether_bridge::{default_controller, platform, start};
use std::path::PathBuf;

fn find_static_dir(explicit: Option<String>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(PathBuf::from(p));
    }
    if let Ok(env) = std::env::var("OPENTETHER_STATIC") {
        if !env.is_empty() {
            let p = PathBuf::from(env);
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let candidates = ["dist", "crates/opentether-app/dist", "web-dist"];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.join("index.html").is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for c in ["dist", "web"] {
                let p = dir.join(c);
                if p.join("index.html").is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn main() {
    let mut port: u16 = 8060;
    let mut demo = false;
    let mut host: Option<String> = None;
    let mut static_dir: Option<String> = None;
    let mut open_browser = false;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                port = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(8060);
            }
            "--demo" => demo = true,
            "--host" => {
                i += 1;
                host = args.get(i).cloned();
            }
            "--static-dir" | "--static" => {
                i += 1;
                static_dir = args.get(i).cloned();
            }
            "--open" => open_browser = true,
            "--version" | "-V" => {
                println!("OpenTether bridge {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!(
                    "opentether-bridge {} [--port PORT] [--demo] [--host CAMERA_IP] [--static-dir DIR] [--open]\n\
                     Serves the built web UI at / and the WebSocket API at /ws on 127.0.0.1.",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            other => eprintln!("unknown argument: {other}"),
        }
        i += 1;
    }
    let controller = match default_controller(demo, host.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("OpenTether bridge: {e}");
            std::process::exit(1);
        }
    };
    let static_path = find_static_dir(static_dir);
    let mut bridge = match start(controller, port, static_path.clone()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("OpenTether bridge: {e}");
            std::process::exit(1);
        }
    };
    let url = format!("http://127.0.0.1:{}/", bridge.port());
    println!(
        "OpenTether bridge running at {url}  (WebSocket ws://127.0.0.1:{}/ws)",
        bridge.port()
    );
    if demo {
        println!("Demo camera mode: no hardware needed.");
    }
    if static_path.is_none() {
        println!(
            "Web UI not found yet; build with `trunk build` in crates/opentether-app or pass --static-dir."
        );
    }
    if open_browser {
        let _ = platform::open_path(std::path::Path::new(&url));
    }
    bridge.wait();
}
