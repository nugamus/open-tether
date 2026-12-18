//! Application state, event handling, shortcuts and window orchestration.

use crate::bridge::{BridgeClient, BridgeEvent};
use crate::liveview::LiveViewState;
use crate::protocol::{Diagnostics, DiscoveredCamera, Snapshot};
use crate::theme;
use eframe::egui::{self, Key};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Photo,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    Normal,
    Mode,
    Iso,
    Ev,
}

pub struct TileDef {
    pub key: &'static str,
    pub cap: &'static str,
    pub kind: TileKind,
}

pub struct PickerState {
    pub key: String,
    pub anchor_bottom: f32,
    pub opened_at: f64,
    pub slider_value: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpKind {
    Shortcuts,
    About,
}

pub enum Pending {
    Af,
    AfCancel,
    Shoot,
    SetSetting,
    FocusArea,
    Pair,
    Discover,
    Diagnostics,
    VendorService,
    Browse,
    OpenPhoto(String),
    Mf,
    AeLock,
    Other,
}

#[cfg(not(target_arch = "wasm32"))]
pub type EmbeddedBridge = opentether_bridge::Bridge;
#[cfg(target_arch = "wasm32")]
pub type EmbeddedBridge = ();

pub struct App {
    pub bridge: BridgeClient,
    #[allow(dead_code)]
    pub bridge_handle: Option<EmbeddedBridge>,
    pub snap: Option<Rc<Snapshot>>,
    pub online: bool,
    pub loaded: bool,
    pub tab: Tab,
    pub last_selector: Option<String>,
    pub toast: Option<(String, f64)>,
    pub af_busy: bool,
    pub af_state: String,
    pub af_ok: bool,
    pub af_state_until: Option<f64>,
    /// App-side self-timer countdown (0 = off, 3/5/10 seconds), like SnapBridge's remote timer.
    pub self_timer_secs: u32,
    pub countdown_deadline: Option<f64>,
    pub picker: Option<PickerState>,
    pub sheet_open: bool,
    pub auto_opened: bool,
    pub cameras: Vec<DiscoveredCamera>,
    pub diagnostics: Option<Diagnostics>,
    pub last_scan: Option<f64>,
    pub discover_pending: bool,
    pub diag_pending: bool,
    pub ip_input: String,
    pub pair_busy: Option<String>,
    pub confirm_forget: bool,
    pub sections_open: [bool; 4],
    pub pending: HashMap<u64, Pending>,
    pub live: LiveViewState,
    pub live_open: bool,
    pub help: Option<HelpKind>,
    pub quit_requested: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        bridge_url: String,
        bridge_handle: Option<EmbeddedBridge>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            bridge: BridgeClient::new(bridge_url),
            bridge_handle,
            snap: None,
            online: false,
            loaded: false,
            tab: Tab::Photo,
            last_selector: None,
            toast: None,
            af_busy: false,
            af_state: "Ready".to_string(),
            af_ok: false,
            af_state_until: None,
            self_timer_secs: 0,
            countdown_deadline: None,
            picker: None,
            sheet_open: false,
            auto_opened: false,
            cameras: Vec::new(),
            diagnostics: None,
            last_scan: None,
            discover_pending: false,
            diag_pending: false,
            ip_input: String::new(),
            pair_busy: None,
            confirm_forget: false,
            sections_open: [true; 4],
            pending: HashMap::new(),
            live: LiveViewState::default(),
            live_open: false,
            help: None,
            quit_requested: false,
        }
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), crate::clock::now_ms() + 5000.0));
    }

    pub fn send(&mut self, action: &str, args: Value, pending: Pending) -> u64 {
        let id = self.bridge.send_action(action, args);
        self.pending.insert(id, pending);
        id
    }

    pub(crate) fn connected(&self) -> bool {
        self.snap
            .as_ref()
            .map(|s| s.status == "connected")
            .unwrap_or(false)
    }

    pub(crate) fn lv_on(&self) -> bool {
        self.snap.as_ref().map(|s| s.lv).unwrap_or(false)
    }

    // ---- actions ---------------------------------------------------------

    pub fn action_af(&mut self) {
        if !self.connected() {
            return;
        }
        if self.af_busy {
            self.send("af-cancel", json!({}), Pending::AfCancel);
            return;
        }
        self.af_busy = true;
        self.af_state = "Focusing…".to_string();
        self.af_ok = false;
        self.af_state_until = None;
        self.send("af", json!({}), Pending::Af);
    }

    pub fn timer_remaining(&self) -> Option<u32> {
        let deadline = self.countdown_deadline?;
        let now = crate::clock::now_ms();
        if now >= deadline {
            None
        } else {
            Some(((deadline - now) / 1000.0).ceil().max(1.0) as u32)
        }
    }

    pub fn cycle_self_timer(&mut self) {
        self.self_timer_secs = match self.self_timer_secs {
            0 => 3,
            3 => 5,
            5 => 10,
            _ => 0,
        };
        if self.countdown_deadline.is_some() {
            self.countdown_deadline = None;
        }
    }

    pub fn action_shoot(&mut self) {
        if !self.connected() {
            return;
        }
        if self.countdown_deadline.is_some() {
            self.countdown_deadline = None;
            self.notify("Self-timer cancelled");
            return;
        }
        if self.tab == Tab::Photo && self.self_timer_secs > 0 {
            self.countdown_deadline = Some(crate::clock::now_ms() + self.self_timer_secs as f64 * 1000.0);
            return;
        }
        self.action_shoot_now();
    }

    pub fn action_shoot_now(&mut self) {
        if !self.connected() {
            return;
        }
        if self.tab == Tab::Video {
            self.send("record", json!({}), Pending::Shoot);
        } else {
            self.send("shoot", json!({ "af": 1 }), Pending::Shoot);
        }
    }

    pub fn action_toggle_liveview(&mut self) {
        if !self.connected() {
            return;
        }
        let on = !self.lv_on();
        self.send(
            "liveview",
            json!({ "on": if on { 1 } else { 0 } }),
            Pending::Other,
        );
        if on {
            self.live_open = true;
        }
    }

    pub fn action_set(&mut self, key: &str, value: Value) {
        self.send("set", json!({ "key": key, "value": value }), Pending::SetSetting);
    }

    pub fn action_keep_awake(&mut self, on: bool) {
        self.send(
            "keep-awake",
            json!({ "on": if on { 1 } else { 0 } }),
            Pending::SetSetting,
        );
    }

    pub fn action_destination(&mut self, args: Value) {
        self.send("destination", args, Pending::SetSetting);
    }

    pub fn action_open_photo(&mut self, name: &str) {
        self.send(
            "open-photo",
            json!({ "name": name }),
            Pending::OpenPhoto(name.to_string()),
        );
    }

    pub fn action_browse(&mut self) {
        self.send("browse", json!({}), Pending::Browse);
    }

    pub fn action_open_folder(&mut self) {
        self.send("openfolder", json!({}), Pending::Other);
    }

    pub fn action_pair(&mut self, host: &str) {
        self.pair_busy = Some(host.to_string());
        self.send("pair", json!({ "host": host }), Pending::Pair);
    }

    pub fn action_use(&mut self, host: &str) {
        self.send("use", json!({ "host": host }), Pending::Other);
    }

    pub fn action_forget(&mut self) {
        self.send("forget", json!({}), Pending::Other);
        self.confirm_forget = false;
    }

    pub fn action_disconnect(&mut self) {
        self.send("disconnect", json!({}), Pending::Other);
    }

    pub fn action_connect(&mut self) {
        self.send("connect", json!({}), Pending::Other);
    }

    pub fn action_discover(&mut self) {
        if self.discover_pending {
            return;
        }
        self.discover_pending = true;
        self.send("discover", json!({}), Pending::Discover);
    }

    pub fn action_diagnostics(&mut self) {
        if self.diag_pending {
            return;
        }
        self.diag_pending = true;
        self.send("diagnostics", json!({}), Pending::Diagnostics);
    }

    pub fn action_vendor_service(&mut self, running: bool) {
        self.send(
            "vendor-service",
            json!({ "running": if running { 1 } else { 0 } }),
            Pending::VendorService,
        );
    }

    pub fn action_manual_focus(&mut self, direction: i32, amount: i32) {
        if !self.connected() || !self.lv_on() {
            return;
        }
        self.send(
            "mf",
            json!({ "direction": direction, "amount": amount }),
            Pending::Mf,
        );
    }

    pub fn action_ae_lock(&mut self, on: bool) {
        if !self.connected() || !self.lv_on() {
            return;
        }
        self.send(
            "ae-lock",
            json!({ "on": if on { 1 } else { 0 } }),
            Pending::AeLock,
        );
    }

    pub fn action_quit(&mut self, ctx: &egui::Context) {
        self.send("quit", json!({}), Pending::Other);
        self.quit_requested = true;
        #[cfg(not(target_arch = "wasm32"))]
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    pub fn open_connection_sheet(&mut self) {
        self.sheet_open = true;
        self.confirm_forget = false;
        self.picker = None;
        self.scan_now();
    }

    fn scan_now(&mut self) {
        self.last_scan = None;
        self.discover_pending = false;
        self.diag_pending = false;
        self.action_discover();
        self.action_diagnostics();
        self.last_scan = Some(crate::clock::now_ms());
    }

    pub fn auto_iso_on(&self) -> bool {
        self.snap
            .as_ref()
            .and_then(|s| s.settings.get("iso_auto"))
            .and_then(|s| s.value.as_i64())
            == Some(1)
    }

    // ---- events ----------------------------------------------------------

    pub fn handle_event(&mut self, ev: BridgeEvent, ctx: &egui::Context) {
        match ev {
            BridgeEvent::Connected => {
                self.online = true;
            }
            BridgeEvent::Disconnected(_) => {
                self.online = false;
                self.discover_pending = false;
                self.diag_pending = false;
            }
            BridgeEvent::State(s) => {
                let s = *s;
                self.online = true;
                self.loaded = true;
                self.live.header = s.lv_info.clone();
                if !s.lv {
                    self.live.reset_stream();
                }
                if s.status != "connected" && self.af_busy {
                    self.af_busy = false;
                    self.af_state = "Ready".to_string();
                }
                // Follow the camera's photo/video selector.
                if let Some(sel) = s.settings.get("selector").map(|x| x.label.clone()) {
                    if self.last_selector.as_deref() != Some(sel.as_str()) {
                        self.last_selector = Some(sel.clone());
                        let want = if sel == "video" { Tab::Video } else { Tab::Photo };
                        if want != self.tab {
                            self.tab = want;
                            self.picker = None;
                        }
                    }
                }
                // First run: nothing else to do until a camera is paired.
                if self.loaded && !s.paired && !self.sheet_open && !self.auto_opened {
                    self.auto_opened = true;
                    self.sheet_open = true;
                    self.last_scan = None;
                }
                self.snap = Some(Rc::new(s));
            }
            BridgeEvent::FrameInfo(info) => {
                self.live.header = info;
            }
            BridgeEvent::Frame(bytes) => {
                self.live.pending_jpeg = Some(bytes);
            }
            BridgeEvent::ActionResult { id, result, data } => {
                self.handle_result(id, result, data);
            }
            BridgeEvent::Error(msg) => {
                self.notify(msg);
            }
        }
        let _ = ctx;
    }

    fn handle_result(&mut self, id: u64, result: String, data: Option<Value>) {
        let Some(pending) = self.pending.remove(&id) else {
            return;
        };
        match pending {
            Pending::Af => {
                self.af_busy = false;
                self.af_ok = result == "focused";
                self.af_state = if self.af_ok { "In focus" } else { "No focus" }.to_string();
                self.af_state_until = Some(crate::clock::now_ms() + 1800.0);
                if result != "focused" {
                    self.notify(result);
                }
            }
            Pending::AfCancel => {
                // The running AF action will report "AF cancelled".
            }
            Pending::Shoot => {
                let allowed = [
                    "photo taken",
                    "recording",
                    "stopped",
                    "bulb started",
                    "bulb stopped",
                ];
                if !allowed.contains(&result.as_str()) {
                    self.notify(result);
                }
            }
            Pending::SetSetting => {
                if result != "ok" {
                    self.notify(result);
                }
            }
            Pending::FocusArea => {
                if result == "ok" {
                    if self.connected() {
                        self.af_busy = true;
                        self.af_state = "Focusing…".to_string();
                        self.af_ok = false;
                        self.af_state_until = None;
                        self.send("af", json!({}), Pending::Af);
                    }
                } else {
                    self.notify(format!("AF area: {result}"));
                }
            }
            Pending::Pair => {
                self.pair_busy = None;
                if result.starts_with("error") {
                    self.notify(result);
                } else {
                    self.notify(format!("Paired with {result}"));
                }
                self.last_scan = None;
            }
            Pending::Discover => {
                self.discover_pending = false;
                if let Some(data) = data {
                    if let Ok(cams) = serde_json::from_value::<Vec<DiscoveredCamera>>(data) {
                        self.cameras = cams;
                    }
                }
            }
            Pending::Diagnostics => {
                self.diag_pending = false;
                if let Some(data) = data {
                    if let Ok(d) = serde_json::from_value::<Diagnostics>(data) {
                        self.diagnostics = Some(d);
                    }
                }
            }
            Pending::VendorService => {
                if result.starts_with("error") {
                    self.notify(result);
                }
                self.last_scan = None;
                self.diag_pending = false;
            }
            Pending::Browse => {
                if result.starts_with("error") {
                    self.notify(result);
                }
            }
            Pending::OpenPhoto(name) => {
                if result != "ok" {
                    self.notify(format!("Can't open {name}: {result}"));
                }
            }
            Pending::Mf | Pending::AeLock => {
                if result != "ok" {
                    self.notify(result);
                }
            }
            Pending::Other => {
                if result.starts_with("error") {
                    self.notify(result);
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        // Ignore modifier combinations (Ctrl/Alt/Cmd/Shift) and key repeats.
        let blocked = ctx.input(|inp| {
            inp.modifiers.ctrl
                || inp.modifiers.alt
                || inp.modifiers.command
                || inp.modifiers.mac_cmd
                || inp.modifiers.shift
        });
        if blocked {
            return;
        }
        let pressed = |key: Key| {
            ctx.input(|inp| {
                inp.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key
                    )
                })
            })
        };
        let (space, f, l, esc, h, g, z, i, br_open, br_close, a) = (
            pressed(Key::Space),
            pressed(Key::F),
            pressed(Key::L),
            pressed(Key::Escape),
            pressed(Key::H),
            pressed(Key::G),
            pressed(Key::Z),
            pressed(Key::I),
            pressed(Key::OpenBracket),
            pressed(Key::CloseBracket),
            pressed(Key::A),
        );
        if esc {
            if self.picker.is_some() {
                self.picker = None;
            } else if self.help.is_some() {
                self.help = None;
            } else if self.sheet_open {
                if self.snap.as_ref().map(|s| s.paired).unwrap_or(false) {
                    self.sheet_open = false;
                }
            }
        }
        if space {
            self.action_shoot();
        }
        if f {
            self.action_af();
        }
        if l {
            self.action_toggle_liveview();
        }
        if self.live_open {
            if h {
                self.live.overlays.hist = !self.live.overlays.hist;
            }
            if g {
                self.live.overlays.grid = !self.live.overlays.grid;
            }
            if z {
                self.live.overlays.zebra = !self.live.overlays.zebra;
            }
            if i {
                self.live.overlays.info = !self.live.overlays.info;
            }
            if a {
                let on = self
                    .snap
                    .as_ref()
                    .and_then(|s| s.settings.get("ae_lock"))
                    .and_then(|s| s.value.as_i64())
                    == Some(1);
                self.action_ae_lock(!on);
            }
            if br_open {
                self.action_manual_focus(-1, 10);
            }
            if br_close {
                self.action_manual_focus(1, 10);
            }
        }
    }

    fn update_timers(&mut self) {
        let now = crate::clock::now_ms();
        if let Some((_, until)) = &self.toast {
            if now >= *until {
                self.toast = None;
            }
        }
        if let Some(until) = self.af_state_until {
            if now >= until && !self.af_busy {
                self.af_state = "Ready".to_string();
                self.af_ok = false;
                self.af_state_until = None;
            }
        }
        if let Some(deadline) = self.countdown_deadline {
            if !self.connected() {
                self.countdown_deadline = None;
            } else if now >= deadline {
                self.countdown_deadline = None;
                if self.tab == Tab::Photo {
                    self.action_shoot_now();
                }
            }
        }
        if self.sheet_open {
            let due = self.last_scan.map(|t| now - t >= 2000.0).unwrap_or(true);
            if due && !self.discover_pending && !self.diag_pending {
                self.action_discover();
                self.action_diagnostics();
                self.last_scan = Some(now);
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let events = self.bridge.poll(&ctx);
        for ev in events {
            self.handle_event(ev, &ctx);
        }
        self.live.process(&ctx);
        self.update_timers();
        self.handle_shortcuts(&ctx);

        crate::panel::show_main(self, ui);

        if let Some(help) = self.help {
            self.show_help(&ctx, help);
        }

        if self.live_open {
            let id = egui::ViewportId::from_hash_of("opentether-liveview");
            let builder = egui::ViewportBuilder::default()
                .with_title("Live view — OpenTether")
                .with_inner_size([1280.0, 820.0])
                .with_min_inner_size([480.0, 320.0]);
            let mut close_requested = false;
            ctx.show_viewport_immediate(id, builder, |ui, _class| {
                if ui.input(|i| i.viewport().close_requested()) {
                    close_requested = true;
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(egui::Color32::BLACK)
                            .inner_margin(egui::Margin::same(0)),
                    )
                    .show(ui, |ui| {
                        self.live_view_ui(ui);
                    });
            });
            if close_requested {
                self.live_open = false;
            }
        }

        // Live-view frames wake the UI via the WebSocket wakeup + decode worker; only timed
        // UI (countdown, scanning, AF status, reconnects) needs a wakeup timer.
        let repaint_ms = if self.countdown_deadline.is_some()
            || self.sheet_open
            || self.af_busy
            || self.af_state_until.is_some()
            || !self.bridge.is_connected()
        {
            100
        } else if self.toast.is_some() {
            250
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }
}
