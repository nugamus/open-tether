//! OpenTether bridge: owns the `opentether-core` controller and exposes a local WebSocket API
//! plus static web assets.
//!
//! Protocol:
//! - `GET /ws` WebSocket (same-origin with the web UI served at `/`)
//! - Client -> server text JSON:
//!   `{"type":"action","id":1,"action":"set","args":{"key":"iso","value":800}}`
//! - Server -> client text JSON:
//!   `{"type":"state","state":{...}}` (pushed ~5x/s and on connect)
//!   `{"type":"result","id":1,"result":"ok","data":...}` (action results; errors are strings)
//!   `{"type":"frame","info":{...}}` (live-view header info, followed immediately by a binary)
//! - Server -> client binary WebSocket messages: raw JPEG live-view frames.

pub mod platform;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use opentether_core::{Config, Controller, Snapshot};
use serde_json::{json, Map, Value};
use std::net::TcpListener as StdTcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, Notify};

/// Load config and start the controller (demo or real camera).
pub fn default_controller(demo: bool, host: Option<&str>) -> Result<Arc<Controller>, String> {
    let mut cfg = Config::load();
    if let Some(h) = host {
        cfg.camera_host = Some(h.to_string());
        cfg.auto_connect = true;
        if !demo {
            cfg.save().map_err(|e| format!("cannot save config: {e}"))?;
        }
    }
    Ok(Controller::start(cfg, demo))
}

enum OutMsg {
    Text(String),
    Binary(Vec<u8>),
}

#[derive(Clone)]
enum ServerEvent {
    Snapshot(Arc<Snapshot>),
    Frame {
        info: Option<opentether_core::LvInfo>,
        jpeg: Arc<Vec<u8>>,
    },
}

#[derive(Clone)]
struct AppState {
    controller: Arc<Controller>,
    static_dir: Option<PathBuf>,
    events: broadcast::Sender<ServerEvent>,
    shutdown: Arc<Notify>,
    stop: Arc<AtomicBool>,
}

struct BridgeInner {
    port: u16,
    shutdown: Arc<Notify>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    controller: Arc<Controller>,
}

/// Running bridge server. Dropping it shuts the server down.
pub struct Bridge {
    inner: BridgeInner,
}

impl Bridge {
    pub fn port(&self) -> u16 {
        self.inner.port
    }

    pub fn controller(&self) -> &Arc<Controller> {
        &self.inner.controller
    }

    /// Ask the server to stop and wait for its thread to finish.
    pub fn shutdown(&mut self) {
        self.inner.stop.store(true, Ordering::Relaxed);
        self.inner.shutdown.notify_waiters();
        if let Some(t) = self.inner.thread.take() {
            let _ = t.join();
        }
    }

    /// Block until the server stops (Ctrl+C or `quit` action).
    pub fn wait(&mut self) {
        if let Some(t) = self.inner.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.inner.stop.store(true, Ordering::Relaxed);
        self.inner.shutdown.notify_waiters();
        if let Some(t) = self.inner.thread.take() {
            let _ = t.join();
        }
    }
}

/// Start the bridge on `127.0.0.1:<port>` (port 0 picks an ephemeral port).
pub fn start(controller: Arc<Controller>, port: u16, static_dir: Option<PathBuf>) -> Result<Bridge, String> {
    let std_listener = StdTcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("cannot bind 127.0.0.1:{port}: {e}"))?;
    let bound_port = std_listener.local_addr().map_err(|e| e.to_string())?.port();
    std_listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let static_dir = static_dir.filter(|d| d.is_dir());

    let shutdown = Arc::new(Notify::new());
    let stop = Arc::new(AtomicBool::new(false));
    let (events_tx, _) = broadcast::channel::<ServerEvent>(64);
    let state = AppState {
        controller: controller.clone(),
        static_dir,
        events: events_tx,
        shutdown: shutdown.clone(),
        stop: stop.clone(),
    };
    let thread_state = state.clone();

    let handle = thread::Builder::new()
        .name("opentether-bridge".to_string())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .build()
            {
                Ok(rt) => rt,
                Err(_) => return,
            };
            rt.block_on(async move {
                let listener = match tokio::net::TcpListener::from_std(std_listener) {
                    Ok(l) => l,
                    Err(_) => return,
                };
                let app = Router::new()
                    .route("/ws", any(ws_handler))
                    .fallback(static_handler)
                    .with_state(thread_state.clone());

                // State snapshot broadcaster (~5 Hz).
                {
                    let st = thread_state.clone();
                    tokio::spawn(async move {
                        let mut tick = tokio::time::interval(Duration::from_millis(200));
                        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                        loop {
                            tick.tick().await;
                            if st.stop.load(Ordering::Relaxed) {
                                break;
                            }
                            let snap = Arc::new(st.controller.snapshot());
                            let _ = st.events.send(ServerEvent::Snapshot(snap));
                        }
                    });
                }
                // Live-view frame broadcaster.
                {
                    let st = thread_state.clone();
                    tokio::spawn(async move {
                        let mut last_id = st.controller.frame_id();
                        loop {
                            if st.stop.load(Ordering::Relaxed) {
                                break;
                            }
                            let ctl = st.controller.clone();
                            let res = tokio::task::spawn_blocking(move || {
                                ctl.wait_frame(last_id, Duration::from_millis(250))
                            })
                            .await;
                            match res {
                                Ok(Some((id, jpeg))) => {
                                    if id <= last_id {
                                        continue;
                                    }
                                    last_id = id;
                                    let info = st.controller.lv_info();
                                    let _ = st.events.send(ServerEvent::Frame { info, jpeg });
                                }
                                Ok(None) => continue,
                                Err(_) => break,
                            }
                        }
                    });
                }
                // Ctrl+C stops the standalone bridge.
                {
                    let st = thread_state.clone();
                    tokio::spawn(async move {
                        if tokio::signal::ctrl_c().await.is_ok() {
                            st.stop.store(true, Ordering::Relaxed);
                            st.shutdown.notify_waiters();
                        }
                    });
                }
                let shutdown = thread_state.shutdown.clone();
                let serve = axum::serve(listener, app).with_graceful_shutdown(async move {
                    shutdown.notified().await;
                });
                let _ = serve.await;
            });
            // Dropping rt waits for spawned tasks; stop flag + notify above lets them end.
        })
        .map_err(|e| format!("cannot start bridge thread: {e}"))?;

    Ok(Bridge {
        inner: BridgeInner {
            port: bound_port,
            shutdown,
            stop,
            thread: Some(handle),
            controller,
        },
    })
}

// ---------------------------------------------------------------------------
// WebSocket
// ---------------------------------------------------------------------------

async fn ws_handler(ws: WebSocketUpgrade, State(st): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, st))
}

async fn handle_socket(socket: WebSocket, st: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<OutMsg>();

    // Writer task: drains outgoing messages to the socket.
    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let res = match msg {
                OutMsg::Text(t) => sender.send(Message::Text(t.into())).await,
                OutMsg::Binary(b) => sender.send(Message::Binary(b.into())).await,
            };
            if res.is_err() {
                break;
            }
        }
    });

    // Forward broadcasts (state snapshots, live-view frames) to this client.
    let tx_fwd = tx.clone();
    let mut events_rx = st.events.subscribe();
    let forwarder = tokio::spawn(async move {
        loop {
            match events_rx.recv().await {
                Ok(ServerEvent::Snapshot(snap)) => {
                    let msg = json!({"type": "state", "state": &*snap}).to_string();
                    if tx_fwd.send(OutMsg::Text(msg)).is_err() {
                        break;
                    }
                }
                Ok(ServerEvent::Frame { info, jpeg }) => {
                    let mut meta = Map::new();
                    meta.insert("type".into(), Value::String("frame".into()));
                    if let Some(info) = info {
                        meta.insert("info".into(), serde_json::to_value(info).unwrap_or(Value::Null));
                    }
                    if tx_fwd
                        .send(OutMsg::Text(Value::Object(meta).to_string()))
                        .is_err()
                    {
                        break;
                    }
                    if tx_fwd.send(OutMsg::Binary((*jpeg).clone())).is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    // Send the initial state right away so the UI paints without waiting for the next tick.
    {
        let snap = st.controller.snapshot();
        let msg = json!({"type": "state", "state": snap}).to_string();
        let _ = tx.send(OutMsg::Text(msg));
    }

    while let Some(Ok(msg)) = receiver.next().await {
        match msg {
            Message::Text(text) => {
                let st2 = st.clone();
                let tx2 = tx.clone();
                let text = text.to_string();
                tokio::spawn(async move {
                    let res = tokio::task::spawn_blocking(move || handle_action_text(&st2, &text)).await;
                    let out = match res {
                        Ok(out) => out,
                        Err(e) => json!({"type": "error", "message": format!("action task failed: {e}")}),
                    };
                    let _ = tx2.send(OutMsg::Text(out.to_string()));
                });
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    forwarder.abort();
    writer.abort();
}

/// Parse one action message and run it, returning the JSON response to send back.
fn handle_action_text(st: &AppState, text: &str) -> Value {
    let msg: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return json!({"type": "error", "message": format!("invalid JSON: {e}")}),
    };
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    if msg.get("type").and_then(Value::as_str) != Some("action") {
        return json!({"type": "error", "id": id, "message": "expected {\"type\":\"action\"}"});
    }
    let Some(action) = msg.get("action").and_then(Value::as_str) else {
        return json!({"type": "error", "id": id, "message": "missing action"});
    };
    let args = msg.get("args").cloned().unwrap_or(Value::Null);
    let out = dispatch(st, action, &args);
    let mut resp = Map::new();
    resp.insert("type".into(), Value::String("result".into()));
    resp.insert("id".into(), id);
    resp.insert("result".into(), Value::String(out.result));
    if let Some(data) = out.data {
        resp.insert("data".into(), data);
    }
    Value::Object(resp)
}

struct ActionResult {
    result: String,
    data: Option<Value>,
}

impl ActionResult {
    fn text(s: impl Into<String>) -> Self {
        Self {
            result: s.into(),
            data: None,
        }
    }
    fn json(result: &str, data: Value) -> Self {
        Self {
            result: result.to_string(),
            data: Some(data),
        }
    }
}

fn arg_bool(args: &Value, key: &str, default: bool) -> bool {
    match args.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.as_str(), "1" | "true" | "on" | "yes"),
        _ => default,
    }
}

fn arg_i64(args: &Value, key: &str, default: i64) -> i64 {
    match args.get(key) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(default),
        Some(Value::String(s)) => s.parse::<i64>().unwrap_or(default),
        Some(Value::Bool(b)) => *b as i64,
        _ => default,
    }
}

fn arg_f64(args: &Value, key: &str, default: f64) -> f64 {
    match args.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(default),
        _ => default,
    }
}

fn arg_str(args: &Value, key: &str) -> Option<String> {
    match args.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn dispatch(st: &AppState, action: &str, args: &Value) -> ActionResult {
    let ctl = &st.controller;
    match action {
        "set" => {
            let Some(key) = arg_str(args, "key") else {
                return ActionResult::text("error: missing key");
            };
            let Some(raw) = args.get("value") else {
                return ActionResult::text("error: missing value");
            };
            let value = match raw {
                Value::Number(n) => {
                    if let Some(i) = n.as_i64() {
                        opentether_core::PropValue::Int(i)
                    } else {
                        opentether_core::PropValue::Int(n.as_f64().unwrap_or(0.0).round() as i64)
                    }
                }
                Value::String(s) => match s.parse::<i64>() {
                    Ok(i) => opentether_core::PropValue::Int(i),
                    Err(_) => opentether_core::PropValue::Str(s.clone()),
                },
                Value::Bool(b) => opentether_core::PropValue::Int(*b as i64),
                other => opentether_core::PropValue::Str(other.to_string()),
            };
            ActionResult::text(ctl.set_setting(&key, value))
        }
        "af" => ActionResult::text(ctl.autofocus()),
        "af-cancel" => ActionResult::text(ctl.cancel_autofocus()),
        "afarea" => {
            let x = arg_f64(args, "x", 0.0);
            let y = arg_f64(args, "y", 0.0);
            ActionResult::text(ctl.set_af_area(x, y))
        }
        "mf" => {
            let dir = arg_i64(args, "direction", 1) as i32;
            let amount = arg_i64(args, "amount", 10) as i32;
            ActionResult::text(ctl.manual_focus(dir, amount))
        }
        "ae-lock" => ActionResult::text(ctl.set_ae_lock(arg_bool(args, "on", false))),
        "shoot" => ActionResult::text(ctl.shoot(arg_bool(args, "af", true))),
        "record" => ActionResult::text(ctl.toggle_recording()),
        "liveview" => {
            ctl.set_liveview(arg_bool(args, "on", false));
            ActionResult::text("ok")
        }
        "keep-awake" => {
            ctl.set_keep_awake(arg_bool(args, "on", true));
            ActionResult::text("ok")
        }
        "destination" => {
            let dest = arg_str(args, "destination");
            let lv = args
                .get("lv_during_transfer")
                .map(|_| arg_bool(args, "lv_during_transfer", false));
            let jpeg = args
                .get("send_jpeg_only")
                .map(|_| arg_bool(args, "send_jpeg_only", false));
            let folder = arg_str(args, "folder");
            ctl.set_destination(dest.as_deref(), folder.as_deref(), lv, jpeg);
            ActionResult::text("ok")
        }
        "browse" => {
            let start = ctl.snapshot().folder;
            match platform::pick_folder(&start) {
                Some(folder) => {
                    ctl.set_destination(None, Some(&folder), None, None);
                    ActionResult::text(folder)
                }
                None => ActionResult::text("cancelled"),
            }
        }
        "openfolder" => {
            let folder = PathBuf::from(ctl.snapshot().folder);
            if let Err(e) = std::fs::create_dir_all(&folder) {
                return ActionResult::text(format!("error: {e}"));
            }
            match platform::open_path(&folder) {
                Ok(()) => ActionResult::text("ok"),
                Err(e) => ActionResult::text(format!("error: {e}")),
            }
        }
        "open-photo" => {
            if ctl.is_demo() {
                return ActionResult::text("demo mode: no files");
            }
            let Some(name) = arg_str(args, "name") else {
                return ActionResult::text("not found");
            };
            match ctl.photo_path(&name) {
                Ok(path) => match platform::open_path(&path) {
                    Ok(()) => ActionResult::text("ok"),
                    Err(e) => ActionResult::text(format!("error: {e}")),
                },
                Err(e) => ActionResult::text(e),
            }
        }
        "pair" => {
            let Some(host) = arg_str(args, "host") else {
                return ActionResult::text("error: missing host");
            };
            match ctl.pair(&host) {
                Ok(name) => ActionResult::text(name),
                Err(e) => ActionResult::text(format!("error: {e}")),
            }
        }
        "use" => {
            let Some(host) = arg_str(args, "host") else {
                return ActionResult::text("error: missing host");
            };
            ctl.use_host(&host);
            ActionResult::text("ok")
        }
        "forget" => {
            ctl.forget();
            ActionResult::text("ok")
        }
        "vendor-service" => ActionResult::text(ctl.set_vendor_service(arg_bool(args, "running", false))),
        "disconnect" => {
            ctl.disconnect();
            ActionResult::text("ok")
        }
        "connect" => {
            ctl.reconnect();
            ActionResult::text("ok")
        }
        "discover" => {
            let cams = ctl.discover();
            ActionResult::json("ok", json!(cams))
        }
        "diagnostics" => {
            let diag = ctl.diagnostics();
            ActionResult::json("ok", json!(diag))
        }
        "quit" => {
            st.stop.store(true, Ordering::Relaxed);
            st.shutdown.notify_waiters();
            ActionResult::text("ok")
        }
        other => ActionResult::text(format!("unknown action: {other}")),
    }
}

// ---------------------------------------------------------------------------
// Static files
// ---------------------------------------------------------------------------

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "json" => "application/json",
        "map" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

async fn static_handler(State(st): State<AppState>, uri: Uri) -> Response {
    let path = uri.path();
    if path == "/ws" {
        return (StatusCode::BAD_REQUEST, "WebSocket endpoint").into_response();
    }
    let Some(dir) = st.static_dir.clone() else {
        if path == "/" || path == "/index.html" {
            let body = "<!doctype html><meta charset=utf-8><title>OpenTether bridge</title>\
                <body style=\"font:14px system-ui;background:#1b1b1b;color:#e8e8e8;padding:24px\">\
                <h2>OpenTether bridge is running</h2>\
                <p>The web UI has not been built yet. Build it with <code>trunk build</code> in \
                <code>rust/crates/opentether-app</code> (or <code>trunk build --release</code>) and pass \
                <code>--static-dir crates/opentether-app/dist</code> to <code>opentether-bridge</code>.</p>\
                <p>WebSocket endpoint: <code>/ws</code></p></body>";
            return (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                body,
            )
                .into_response();
        }
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let rel = path.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if rel.split(['/', '\\']).any(|part| part == "..") {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    let mut file = dir.join(rel);
    if file.is_dir() {
        file = file.join("index.html");
    }
    match tokio::fs::read(&file).await {
        Ok(bytes) => {
            let mime = mime_for(&file);
            let cache = if mime.starts_with("text/html") || mime.starts_with("text/javascript") {
                "no-store"
            } else {
                "no-cache"
            };
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, cache)],
                bytes,
            )
                .into_response()
        }
        Err(_) if rel == "index.html" => {
            (StatusCode::NOT_FOUND, "index.html not found in static dir").into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}
