//! High-level camera controller shared by the bridge: connection lifecycle, live view,
//! settings, events, capture/movie, downloads and discovery/pairing.
//!
//! All camera operations are serialized through the
//! single `cam` mutex (the PTP/IP command channel); the background worker owns reconnects,
//! event polling, live-view streaming and the transfer queue.

use crate::camera::{CameraOps, Connector, EventSink, OpResult, RealConnector};
use crate::config::{self, Config};
use crate::demo::{DemoCam, DemoConnector};
use crate::diagnostics::{self, Diagnostics};
use crate::discovery::{self, DiscoveredCamera};
use crate::lv::{self, LvInfo};
use crate::props::{self, PropValue, SettingView};
use crate::ptpip::PtpError;
use crate::storage::{self, StorageInfo};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// Operation codes
pub const GET_DEVICE_INFO: u16 = 0x1001;
pub const OPEN_SESSION: u16 = 0x1002;
pub const CLOSE_SESSION: u16 = 0x1003;
pub const GET_STORAGE_IDS: u16 = 0x1004;
pub const GET_STORAGE_INFO: u16 = 0x1005;
pub const GET_NUM_OBJECTS: u16 = 0x1006;
pub const GET_OBJECT_INFO: u16 = 0x1008;
pub const GET_PROP_DESC: u16 = 0x1014;
pub const GET_PROP_VALUE: u16 = 0x1015;
pub const SET_PROP_VALUE: u16 = 0x1016;
pub const GET_PARTIAL_OBJECT: u16 = 0x101B;
pub const NEXT_TRANSFER: u16 = 0x9010;
pub const GET_PARTIAL_OBJECT_EX: u16 = 0x9431;
pub const AF_DRIVE: u16 = 0x90C1;
pub const GET_EVENT: u16 = 0x90C7;
pub const DEVICE_READY: u16 = 0x90C8;
pub const START_LV: u16 = 0x9201;
pub const END_LV: u16 = 0x9202;
pub const GET_LV: u16 = 0x9203;
pub const GET_LV_EX: u16 = 0x9428;
pub const MF_DRIVE: u16 = 0x9204;
pub const CHANGE_AF_AREA: u16 = 0x9205;
pub const AF_DRIVE_CANCEL: u16 = 0x9206;
pub const CAPTURE_REC_IN_MEDIA: u16 = 0x9207;
pub const START_MOVIE: u16 = 0x920A;
pub const END_MOVIE: u16 = 0x920B;
pub const TERMINATE_CAPTURE: u16 = 0x920C;
pub const CHANGE_AE_LOCK: u16 = 0x9426;

pub const OK: u16 = 0x2001;
pub const DEVICE_BUSY: u16 = 0x2019;
pub const OUT_OF_FOCUS: u16 = 0xA002;
pub const NOT_LIVE_VIEW: u16 = 0xA00B;
pub const MF_STEP_END: u16 = 0xA00C;
pub const MF_STEP_SMALL: u16 = 0xA00E;
pub const BULB_RELEASE_BUSY: u16 = 0xA200;
pub const BULB_TIMEOUT: i64 = 0xFFFF_FFFF;

pub const APPLICATION_MODE: u16 = 0xD1F0;
pub const MOVIE_REC_PROHIBIT: u16 = 0xD0A4;
pub const MOVIE_PROHIBIT_BITS: &[(u8, &str)] = &[
    (0, "no card"),
    (1, "card error"),
    (2, "card unformatted"),
    (3, "card full"),
    (9, "movie in SDRAM"),
    (10, "movie recording"),
    (11, "card protected"),
    (12, "enlarged live view"),
    (13, "still image live view"),
    (14, "not application mode"),
    (15, "movie log output"),
];

pub const OBJECT_ADDED: u16 = 0x4002;
pub const PROP_CHANGED: u16 = 0x4006;
pub const STORE_INFO_CHANGED: u16 = 0x400C;
pub const MOVIE_INTERRUPTED: u16 = 0xC105;
pub const MOVIE_COMPLETE: u16 = 0xC108;
pub const MOVIE_STARTED: u16 = 0xC10A;

pub const CHUNK_SOLO: u64 = 8 << 20;
pub const CHUNK_SHARED: u64 = 512 << 10;

const UNEXPECTED_RC: u16 = 0x2002;

pub(crate) fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn time_hm() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct RecentItem {
    pub name: String,
    pub size: u64,
    pub time: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferView {
    pub name: String,
    pub done: u64,
    pub size: u64,
    pub speed: f64,
}

#[derive(Debug, Clone, Default)]
struct TransferState {
    handle: u32,
    name: String,
    size: u64,
    done: u64,
    buf: Vec<u8>,
    start: f64,
    speed: f64,
}

impl TransferState {
    fn view(&self) -> TransferView {
        TransferView {
            name: self.name.clone(),
            done: self.done,
            size: self.size,
            speed: self.speed,
        }
    }
}

/// State snapshot pushed to the UI.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub status: String,
    pub message: String,
    pub camera: Option<String>,
    pub host: Option<String>,
    pub paired: bool,
    pub settings: BTreeMap<String, SettingView>,
    pub lv: bool,
    pub fps: f64,
    pub recording: bool,
    pub bulb: bool,
    pub destination: String,
    pub folder: String,
    pub last_saved: Option<String>,
    pub recent: Vec<RecentItem>,
    pub queued: usize,
    pub lv_info: Option<LvInfo>,
    pub storage: Option<StorageInfo>,
    pub transfer: Option<TransferView>,
    pub lv_during_transfer: bool,
    pub send_jpeg_only: bool,
    pub keep_awake: bool,
}

struct State {
    status: String,
    message: String,
    settings: BTreeMap<String, SettingView>,
    lv_on: bool,
    fps: f64,
    recording: bool,
    bulb: bool,
    bulb_started: f64,
    af_cancelled: bool,
    app_mode_prev: Option<i64>,
    refresh_all_pending: bool,
    storage_stale: bool,
    storage: Option<StorageInfo>,
    last_saved: Option<String>,
    recent: Vec<RecentItem>,
    stale_props: BTreeSet<u16>,
    lv_info: Option<LvInfo>,
    transfer: Option<TransferState>,
}

impl State {
    fn new() -> Self {
        Self {
            status: "disconnected".to_string(),
            message: String::new(),
            settings: BTreeMap::new(),
            lv_on: false,
            fps: 0.0,
            recording: false,
            bulb: false,
            bulb_started: 0.0,
            af_cancelled: false,
            app_mode_prev: None,
            refresh_all_pending: false,
            storage_stale: false,
            storage: None,
            last_saved: None,
            recent: Vec::new(),
            stale_props: BTreeSet::new(),
            lv_info: None,
            transfer: None,
        }
    }
}

#[derive(Default)]
struct QueueState {
    queued: usize,
    queued_shots: HashSet<u32>,
    seen_handles: HashSet<u32>,
    remote_until: f64,
}

#[derive(Default)]
struct FrameState {
    bytes: Option<Arc<Vec<u8>>>,
    id: u64,
}

struct Shared {
    cfg: Mutex<Config>,
    cam: Mutex<Option<Box<dyn CameraOps>>>,
    state: Mutex<State>,
    queue: Mutex<QueueState>,
    pending_events: Arc<Mutex<VecDeque<(u16, Vec<u32>)>>>,
    frame: Mutex<FrameState>,
    frame_cv: Condvar,
    connector: Box<dyn Connector>,
    demo: bool,
    connect_paused: AtomicBool,
    shutdown: AtomicBool,
    cam_dead: AtomicBool,
    dead_msg: Mutex<Option<String>>,
}

/// Bridge-facing controller handle. Cheap to wrap in `Arc`; all methods take `&self`.
pub struct Controller {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Controller {
    /// Start the controller and its background worker.
    pub fn start(cfg: Config, demo: bool) -> Arc<Self> {
        let shared = Arc::new(Shared::new(cfg, demo));
        let worker_shared = shared.clone();
        let worker = thread::Builder::new()
            .name("opentether-worker".to_string())
            .spawn(move || worker_loop(worker_shared))
            .ok();
        Arc::new(Self { shared, worker })
    }

    /// Create a controller without a background worker (tests and embedding).
    pub fn new_without_worker(cfg: Config, connector: Box<dyn Connector>, demo: bool) -> Arc<Self> {
        let mut shared = Shared::new(cfg, demo);
        shared.connector = connector;
        Arc::new(Self {
            shared: Arc::new(shared),
            worker: None,
        })
    }

    fn sh(&self) -> &Shared {
        &self.shared
    }

    // ------------------------------------------------------------------
    // State / UI snapshot
    // ------------------------------------------------------------------

    pub fn snapshot(&self) -> Snapshot {
        let cfg = self.sh().cfg.lock().unwrap().clone();
        let st = self.sh().state.lock().unwrap();
        let q = self.sh().queue.lock().unwrap();
        Snapshot {
            status: st.status.clone(),
            message: st.message.clone(),
            camera: cfg.camera_name.clone(),
            host: cfg.camera_host.clone(),
            paired: cfg.camera_host.is_some(),
            settings: st.settings.clone(),
            lv: st.lv_on,
            fps: (st.fps * 10.0).round() / 10.0,
            recording: st.recording,
            bulb: st.bulb,
            destination: cfg.destination.clone(),
            folder: cfg.folder.clone(),
            last_saved: st.last_saved.clone(),
            recent: st.recent.clone(),
            queued: q.queued,
            lv_info: st.lv_info.clone(),
            storage: st.storage.clone(),
            transfer: st.transfer.as_ref().map(TransferState::view),
            lv_during_transfer: cfg.lv_during_transfer,
            send_jpeg_only: cfg.send_jpeg_only,
            keep_awake: cfg.keep_awake,
        }
    }

    pub fn is_demo(&self) -> bool {
        self.sh().demo
    }

    // ------------------------------------------------------------------
    // Live-view frame access (bridge -> WebSocket binary frames)
    // ------------------------------------------------------------------

    pub fn frame_id(&self) -> u64 {
        self.sh().frame.lock().unwrap().id
    }

    /// Parsed live-view header of the latest frame (if any).
    pub fn lv_info(&self) -> Option<LvInfo> {
        self.sh().state.lock().unwrap().lv_info.clone()
    }

    /// Wait up to `timeout` for a frame newer than `last_id`.
    pub fn wait_frame(&self, last_id: u64, timeout: Duration) -> Option<(u64, Arc<Vec<u8>>)> {
        let sh = self.sh();
        let f = sh.frame.lock().unwrap();
        if f.id != last_id {
            if let Some(b) = &f.bytes {
                return Some((f.id, b.clone()));
            }
        }
        let (f, _) = sh.frame_cv.wait_timeout(f, timeout).unwrap();
        if f.id != last_id {
            if let Some(b) = &f.bytes {
                return Some((f.id, b.clone()));
            }
        }
        None
    }

    // ------------------------------------------------------------------
    // Connection management
    // ------------------------------------------------------------------

    pub fn disconnect(&self) {
        self.sh().cfg.lock().unwrap().auto_connect = false;
        self.sh().disconnect_internal("disconnected", "");
    }

    pub fn reconnect(&self) {
        self.sh().cfg.lock().unwrap().auto_connect = true;
        let mut st = self.sh().state.lock().unwrap();
        st.status = "disconnected".to_string();
    }

    pub fn forget(&self) {
        if self.sh().demo {
            return;
        }
        self.sh().connect_paused.store(true, Ordering::Relaxed);
        self.sh().disconnect_internal("disconnected", "");
        {
            let mut c = self.sh().cfg.lock().unwrap();
            c.camera_host = None;
            c.camera_name = None;
            c.camera_guid = None;
            let _ = c.save();
        }
        self.sh().connect_paused.store(false, Ordering::Relaxed);
    }

    pub fn use_host(&self, host: &str) {
        self.sh().connect_paused.store(true, Ordering::Relaxed);
        self.sh().disconnect_internal("disconnected", "");
        {
            let mut c = self.sh().cfg.lock().unwrap();
            c.camera_host = Some(host.to_string());
            c.auto_connect = true;
            if !self.sh().demo {
                let _ = c.save();
            }
        }
        self.sh().connect_paused.store(false, Ordering::Relaxed);
    }

    pub fn pair(&self, host: &str) -> Result<String, String> {
        if self.sh().demo {
            self.sh().disconnect_internal("disconnected", "");
            self.sh().use_demo_host(host);
            return Ok("Z 6 (demo)".to_string());
        }
        self.sh().connect_paused.store(true, Ordering::Relaxed);
        self.sh().disconnect_internal("disconnected", "");
        let (guid_hex, comp_name) = {
            let c = self.sh().cfg.lock().unwrap();
            (
                c.guid.clone().unwrap_or_default(),
                c.computer_name.clone().unwrap_or_default(),
            )
        };
        let guid = config::hex_decode(&guid_hex);
        let result = self.sh().connector.pair(host, &guid, &comp_name);
        self.sh().connect_paused.store(false, Ordering::Relaxed);
        let cam_name = result.map_err(|e| e.to_string())?;
        {
            let mut c = self.sh().cfg.lock().unwrap();
            c.camera_host = Some(host.to_string());
            c.camera_name = Some(config::strip_serial(&cam_name));
            c.auto_connect = true;
            let _ = c.save();
        }
        Ok(cam_name)
    }

    pub fn discover(&self) -> Vec<DiscoveredCamera> {
        if self.sh().demo {
            return vec![DiscoveredCamera {
                name: "Z 6 (demo)".to_string(),
                host: "192.0.2.60".to_string(),
                apps: Some("WT3T".to_string()),
                paired: true,
                current: true,
                link_local: false,
                ..Default::default()
            }];
        }
        let (camera_guid, camera_host) = {
            let c = self.sh().cfg.lock().unwrap();
            (c.camera_guid.clone(), c.camera_host.clone())
        };
        let mut cams = discovery::discover(1.5, None);
        for cam in &mut cams {
            cam.paired = match (&camera_guid, &cam.guid) {
                (Some(paired), Some(guid)) => !paired.is_empty() && paired.eq_ignore_ascii_case(guid),
                _ => false,
            };
            cam.current = camera_host.as_deref() == Some(cam.host.as_str());
            cam.link_local = cam.host.starts_with("169.254.");
        }
        cams
    }

    pub fn diagnostics(&self) -> Diagnostics {
        if self.sh().demo {
            return Diagnostics {
                local_ip: Some("192.0.2.10".to_string()),
                nikon_service: "absent".to_string(),
                camera_host: Some("192.0.2.60".to_string()),
                camera_reachable: Some(true),
                same_subnet: Some(true),
            };
        }
        let host = self.sh().cfg.lock().unwrap().camera_host.clone();
        let connected = self.sh().state.lock().unwrap().status == "connected";
        diagnostics::report(host.as_deref(), connected)
    }

    pub fn set_vendor_service(&self, running: bool) -> String {
        if !running {
            self.sh().disconnect_internal("disconnected", "");
        }
        if self.sh().demo {
            "absent".to_string()
        } else {
            diagnostics::set_nikon_service(running)
        }
    }

    // ------------------------------------------------------------------
    // Downloads / destination
    // ------------------------------------------------------------------

    pub fn set_destination(
        &self,
        destination: Option<&str>,
        folder: Option<&str>,
        lv_during_transfer: Option<bool>,
        send_jpeg_only: Option<bool>,
    ) {
        let mut c = self.sh().cfg.lock().unwrap();
        if let Some(d) = destination {
            if d == "card" || d == "both" {
                c.destination = d.to_string();
            }
        }
        if let Some(lv) = lv_during_transfer {
            c.lv_during_transfer = lv;
        }
        if let Some(j) = send_jpeg_only {
            c.send_jpeg_only = j;
        }
        if let Some(f) = folder {
            if !f.is_empty() {
                c.folder = f.to_string();
            }
        }
        if !self.sh().demo {
            let _ = c.save();
        }
    }

    /// Enable/disable the periodic keep-awake heartbeat while connected.
    pub fn set_keep_awake(&self, on: bool) {
        let mut c = self.sh().cfg.lock().unwrap();
        c.keep_awake = on;
        if !self.sh().demo {
            let _ = c.save();
        }
    }

    /// Validate that `name` is an existing file directly inside the destination folder.
    pub fn photo_path(&self, name: &str) -> Result<PathBuf, String> {
        let folder = PathBuf::from(&self.sh().cfg.lock().unwrap().folder);
        let folder = std::fs::canonicalize(&folder).map_err(|_| "not found".to_string())?;
        let candidate = std::fs::canonicalize(folder.join(name)).map_err(|_| "not found".to_string())?;
        if candidate.parent() != Some(folder.as_path()) || !candidate.is_file() {
            return Err("not found".to_string());
        }
        Ok(candidate)
    }

    // ------------------------------------------------------------------
    // Settings
    // ------------------------------------------------------------------

    pub fn set_setting(&self, key: &str, value: PropValue) -> String {
        let Some(code) = props::code_for_key(key) else {
            return format!("error: unknown setting {key}");
        };
        let dtype = {
            let st = self.sh().state.lock().unwrap();
            st.settings.get(key).map(|s| s.dtype)
        };
        if !self.has_cam() {
            return "not connected".to_string();
        }
        let Some(dtype) = dtype else {
            return "not connected".to_string();
        };
        let data = match props::encode(dtype, &value) {
            Ok(d) => d,
            Err(e) => return format!("error: {e}"),
        };
        let rc = match self
            .sh()
            .cam_op(SET_PROP_VALUE, &[code as u32], Some(&data), None)
        {
            Ok(r) => r.rc,
            Err(e) => return format!("error: {e}"),
        };
        self.sh().refresh(code);
        if rc == OK {
            "ok".to_string()
        } else {
            format!("camera refused (0x{rc:04X})")
        }
    }

    // ------------------------------------------------------------------
    // Actions
    // ------------------------------------------------------------------

    pub fn set_liveview(&self, on: bool) {
        let lv_on = self.sh().state.lock().unwrap().lv_on;
        if self.has_cam() && !on && lv_on {
            self.sh().stop_live_view_ops();
        }
        let mut st = self.sh().state.lock().unwrap();
        if !on {
            st.lv_info = None;
        }
        st.lv_on = on;
    }

    pub fn autofocus(&self) -> String {
        if !self.has_cam() {
            return "not connected".to_string();
        }
        self.sh().state.lock().unwrap().af_cancelled = false;
        let rc = match self.sh().cam_op(AF_DRIVE, &[], None, None) {
            Ok(r) => r.rc,
            Err(e) => return format!("error: {e}"),
        };
        if rc != OK {
            return format!("AF not possible (0x{rc:04X})");
        }
        let rc = self.sh().wait_ready(10.0);
        let cancelled = self.sh().state.lock().unwrap().af_cancelled;
        if cancelled {
            return "AF cancelled".to_string();
        }
        if rc == OK {
            "focused".to_string()
        } else if rc == OUT_OF_FOCUS {
            "could not focus".to_string()
        } else {
            format!("AF 0x{rc:04X}")
        }
    }

    pub fn cancel_autofocus(&self) -> String {
        if !self.has_cam() {
            return "not connected".to_string();
        }
        self.sh().state.lock().unwrap().af_cancelled = true;
        match self.sh().cam_op(AF_DRIVE_CANCEL, &[], None, None) {
            Ok(r) if r.rc == OK => "ok".to_string(),
            Ok(r) => format!("camera refused (0x{:04X})", r.rc),
            Err(e) => format!("error: {e}"),
        }
    }

    /// Move the live-view AF point (whole-image/sensor coordinates).
    pub fn set_af_area(&self, x: f64, y: f64) -> String {
        if !self.has_cam() {
            return "not connected".to_string();
        }
        if !self.sh().state.lock().unwrap().lv_on {
            return "live view is off".to_string();
        }
        let x = x.round() as i64 as u32;
        let y = y.round() as i64 as u32;
        match self.sh().cam_op(CHANGE_AF_AREA, &[x, y], None, None) {
            Ok(r) if r.rc == OK => "ok".to_string(),
            Ok(r) => format!("camera refused (0x{:04X})", r.rc),
            Err(e) => format!("error: {e}"),
        }
    }

    /// Manual focus step (`MfDrive` 0x9204); direction < 0 = flag 1, > 0 = flag 2.
    pub fn manual_focus(&self, direction: i32, amount: i32) -> String {
        if !self.has_cam() {
            return "not connected".to_string();
        }
        if !self.sh().state.lock().unwrap().lv_on {
            return "live view is off".to_string();
        }
        let amount = amount.abs().max(1) as u32;
        let flag = if direction < 0 { 1 } else { 2 };
        let rc = match self.sh().cam_op(MF_DRIVE, &[flag, amount], None, None) {
            Ok(r) => r.rc,
            Err(e) => return format!("error: {e}"),
        };
        if rc != OK {
            return format!("MF refused (0x{rc:04X})");
        }
        let rc = self.sh().wait_ready(10.0);
        if rc == OK {
            "ok".to_string()
        } else if rc == MF_STEP_END {
            "focus at limit".to_string()
        } else if rc == MF_STEP_SMALL {
            "focus step too small".to_string()
        } else {
            format!("MF 0x{rc:04X}")
        }
    }

    pub fn set_ae_lock(&self, on: bool) -> String {
        if !self.has_cam() {
            return "not connected".to_string();
        }
        if !self.sh().state.lock().unwrap().lv_on {
            return "live view is off".to_string();
        }
        let rc = match self
            .sh()
            .cam_op(CHANGE_AE_LOCK, &[if on { 1 } else { 0 }], None, None)
        {
            Ok(r) => r.rc,
            Err(e) => return format!("error: {e}"),
        };
        if rc != OK {
            return format!("camera refused (0x{rc:04X})");
        }
        self.sh().refresh_value(0xD105);
        "ok".to_string()
    }

    pub fn shoot(&self, af: bool) -> String {
        let sh = self.sh();
        if !self.has_cam() {
            return "not connected".to_string();
        }
        let (bulb, started) = {
            let st = sh.state.lock().unwrap();
            (st.bulb, st.bulb_started)
        };
        if bulb {
            // Second press ends a Bulb/Time exposure. SnapBridge sends (1084, elapsed_ms / 100).
            let elapsed_ms = (((now_secs() - started) * 1000.0) as i64).max(0);
            let rc = match sh.cam_op(TERMINATE_CAPTURE, &[1084, (elapsed_ms / 100) as u32], None, None) {
                Ok(r) => r.rc,
                Err(e) => return format!("error: {e}"),
            };
            if rc != OK {
                return format!("bulb stop refused (0x{rc:04X})");
            }
            sh.state.lock().unwrap().bulb = false;
            sh.queue.lock().unwrap().remote_until = now_secs() + 10.0;
            let rc = sh.wait_ready(30.0);
            return if rc == OK {
                "bulb stopped".to_string()
            } else {
                format!("bulb stopped (0x{rc:04X})")
            };
        }
        let shutter = sh.shutter_value();
        if shutter == Some(BULB_TIMEOUT) || shutter == Some(0xFFFF_FFFD) {
            // SnapBridge StartBulbAction uses NORMAL_RELEASE (no AF) for Bulb/Time.
            sh.queue.lock().unwrap().remote_until = f64::INFINITY;
            let rc = match sh.cam_op(CAPTURE_REC_IN_MEDIA, &[0xFFFF_FFFF, 0], None, None) {
                Ok(r) => r.rc,
                Err(e) => {
                    sh.queue.lock().unwrap().remote_until = now_secs() + 10.0;
                    return format!("error: {e}");
                }
            };
            if rc != OK {
                sh.queue.lock().unwrap().remote_until = now_secs() + 10.0;
                return format!("shutter refused (0x{rc:04X})");
            }
            {
                let mut st = sh.state.lock().unwrap();
                st.bulb = true;
                st.bulb_started = now_secs();
            }
            return "bulb started".to_string();
        }
        // P1: 0xFFFFFFFE = AF then release, 0xFFFFFFFF = release without AF. P2: 0 = card.
        sh.queue.lock().unwrap().remote_until = f64::INFINITY;
        let p1 = if af { 0xFFFF_FFFEu32 } else { 0xFFFF_FFFFu32 };
        let rc = match sh.cam_op(CAPTURE_REC_IN_MEDIA, &[p1, 0], None, None) {
            Ok(r) => r.rc,
            Err(e) => {
                sh.queue.lock().unwrap().remote_until = now_secs() + 10.0;
                return format!("error: {e}");
            }
        };
        if rc != OK {
            sh.queue.lock().unwrap().remote_until = now_secs() + 10.0;
            return format!("shutter refused (0x{rc:04X})");
        }
        let rc = sh.wait_ready(30.0);
        sh.queue.lock().unwrap().remote_until = now_secs() + 10.0;
        if sh.demo && rc == OK {
            sh.start_demo_transfer();
        }
        if rc == OK {
            "photo taken".to_string()
        } else {
            format!("capture 0x{rc:04X}")
        }
    }

    pub fn toggle_recording(&self) -> String {
        let sh = self.sh();
        if !self.has_cam() {
            return "not connected".to_string();
        }
        if sh.state.lock().unwrap().recording {
            let rc = match sh.cam_op(END_MOVIE, &[], None, None) {
                Ok(r) => r.rc,
                Err(e) => return format!("error: {e}"),
            };
            if rc != OK {
                return format!("camera refused (0x{rc:04X})");
            }
            sh.state.lock().unwrap().recording = false;
            sh.restore_app_mode();
            sh.refresh_all();
            return "stopped".to_string();
        }
        // The Z 6 requires live view + ApplicationMode (0xD1F0) = 1 for movie recording;
        // otherwise 0x920A returns 0xA004 and 0xD0A4 has the NOT_APPLICATION_MODE bit set.
        let mut started_lv = false;
        if !sh.state.lock().unwrap().lv_on {
            let rc = match sh.cam_op(START_LV, &[], None, None) {
                Ok(r) => r.rc,
                Err(e) => return format!("error: {e}"),
            };
            if rc != OK {
                return format!("live view refused (0x{rc:04X})");
            }
            sh.wait_ready(10.0);
            let mut st = sh.state.lock().unwrap();
            st.lv_on = true;
            started_lv = true;
        }
        let prev = match sh.cam_op(GET_PROP_DESC, &[APPLICATION_MODE as u32], None, None) {
            Ok(r) if r.rc == OK && !r.data.is_empty() => props::parse_desc(&r.data)
                .ok()
                .and_then(|d| d.current.as_i64())
                .unwrap_or(0),
            _ => 0,
        };
        if prev != 1 {
            let rc = sh.set_property(APPLICATION_MODE, 1);
            if rc != OK {
                if started_lv {
                    sh.stop_live_view_ops();
                    sh.state.lock().unwrap().lv_on = false;
                }
                return format!("camera refused (0x{rc:04X})");
            }
            sh.state.lock().unwrap().app_mode_prev = Some(prev);
        }
        let prohibit = match sh.cam_op(GET_PROP_DESC, &[MOVIE_REC_PROHIBIT as u32], None, None) {
            Ok(r) if r.rc == OK && !r.data.is_empty() => props::parse_desc(&r.data)
                .ok()
                .and_then(|d| d.current.as_i64())
                .unwrap_or(0),
            _ => 0,
        };
        if prohibit != 0 {
            sh.restore_app_mode();
            if started_lv {
                sh.stop_live_view_ops();
                sh.state.lock().unwrap().lv_on = false;
            }
            return format!("movie not possible: {}", movie_prohibit_text(prohibit));
        }
        let rc = match sh.cam_op(START_MOVIE, &[], None, None) {
            Ok(r) => r.rc,
            Err(e) => return format!("error: {e}"),
        };
        if rc == OK {
            sh.state.lock().unwrap().recording = true;
            return "recording".to_string();
        }
        sh.restore_app_mode();
        if started_lv {
            sh.stop_live_view_ops();
            sh.state.lock().unwrap().lv_on = false;
        }
        format!("camera refused (0x{rc:04X})")
    }

    fn has_cam(&self) -> bool {
        self.sh().cam.lock().unwrap().is_some()
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Relaxed);
        self.shared.frame_cv.notify_all();
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        // Graceful camera shutdown: stop movie/live view, restore ApplicationMode, CloseSession.
        self.shared.disconnect_internal("disconnected", "");
    }
}

fn movie_prohibit_text(value: i64) -> String {
    if value == 0 {
        return String::new();
    }
    let names: Vec<&str> = MOVIE_PROHIBIT_BITS
        .iter()
        .filter(|(bit, _)| (value & (1i64 << bit)) != 0)
        .map(|(_, name)| *name)
        .collect();
    if names.is_empty() {
        format!("0x{value:04X}")
    } else {
        names.join(", ")
    }
}

impl Shared {
    fn new(cfg: Config, demo: bool) -> Self {
        let (cfg, connector): (Config, Box<dyn Connector>) = if demo {
            let mut c = cfg;
            // Demo camera: connected without saving the override.
            c.camera_host = Some("192.0.2.60".to_string());
            c.camera_name = Some("Z 6 (demo)".to_string());
            c.auto_connect = true;
            (c, Box::new(DemoConnector::new()))
        } else {
            (cfg, Box::new(RealConnector::default()))
        };
        Self {
            cfg: Mutex::new(cfg),
            cam: Mutex::new(None),
            state: Mutex::new(State::new()),
            queue: Mutex::new(QueueState::default()),
            pending_events: Arc::new(Mutex::new(VecDeque::new())),
            frame: Mutex::new(FrameState::default()),
            frame_cv: Condvar::new(),
            connector,
            demo,
            connect_paused: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
            cam_dead: AtomicBool::new(false),
            dead_msg: Mutex::new(None),
        }
    }

    fn use_demo_host(&self, host: &str) {
        let mut c = self.cfg.lock().unwrap();
        c.camera_host = Some(host.to_string());
        c.auto_connect = true;
    }

    fn sleep(&self, secs: f64) {
        let step = Duration::from_millis(50);
        let deadline = Instant::now() + Duration::from_secs_f64(secs);
        while Instant::now() < deadline {
            if self.shutdown.load(Ordering::Relaxed) {
                return;
            }
            thread::sleep(step.min(deadline.saturating_duration_since(Instant::now())));
        }
    }

    fn has_cam(&self) -> bool {
        self.cam.lock().unwrap().is_some()
    }

    /// Run one camera operation, serialized through the command channel.
    fn cam_op(
        &self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
        timeout: Option<Duration>,
    ) -> Result<OpResult, PtpError> {
        let result = {
            let mut guard = self.cam.lock().unwrap();
            let Some(cam) = guard.as_mut() else {
                return Err(PtpError::new("not connected"));
            };
            cam.op(code, params, data_out, timeout)
        };
        if let Err(ref e) = result {
            if e.0 != "not connected" {
                *self.dead_msg.lock().unwrap() = Some(e.to_string());
                self.cam_dead.store(true, Ordering::Relaxed);
            }
        }
        result
    }

    /// Start/stop live view (0x9201 / 0x9202). Note: SnapBridge also toggles camera mode with
    /// 0x90C2, but on the Z 6 in Connect-to-PC mode that changes the camera LCD/status state
    /// ("PC") without being required, so we keep the plain live-view calls.
    fn start_live_view_ops(&self) {
        let _ = self.cam_op(START_LV, &[], None, None);
    }

    fn stop_live_view_ops(&self) {
        let _ = self.cam_op(END_LV, &[], None, None);
    }

    fn store_frame(&self, jpeg: Vec<u8>, info: Option<LvInfo>) {
        if jpeg.is_empty() {
            return;
        }
        {
            let mut f = self.frame.lock().unwrap();
            f.bytes = Some(Arc::new(jpeg));
            f.id += 1;
        }
        if let Some(info) = info {
            self.state.lock().unwrap().lv_info = Some(info);
        }
        self.frame_cv.notify_all();
    }

    // ------------------------------------------------------------------
    // Connection
    // ------------------------------------------------------------------

    fn connect(&self) -> Result<(), PtpError> {
        let (host, guid_hex, comp_name) = {
            let c = self.cfg.lock().unwrap();
            (
                c.camera_host.clone().unwrap_or_default(),
                c.guid.clone().unwrap_or_default(),
                c.computer_name.clone().unwrap_or_default(),
            )
        };
        {
            let mut st = self.state.lock().unwrap();
            st.status = "connecting".to_string();
            st.message.clear();
        }
        let guid = config::hex_decode(&guid_hex);
        self.pending_events.lock().unwrap().clear();
        self.connector.hello(&host, &guid, &comp_name)?;
        let pending = self.pending_events.clone();
        let sink: EventSink = Arc::new(move |code, params| {
            pending.lock().unwrap().push_back((code, params));
        });
        let cam = self.connector.connect(&host, &guid, &comp_name, sink)?;
        *self.cam.lock().unwrap() = Some(cam);
        *self.dead_msg.lock().unwrap() = None;
        self.cam_dead.store(false, Ordering::Relaxed);

        self.cam_op(GET_DEVICE_INFO, &[], None, None)?;
        let res = self.cam_op(OPEN_SESSION, &[1], None, None)?;
        if res.rc != OK && res.rc != 0x201E {
            // 0x201E = session already open
            return Err(PtpError::new(format!("OpenSession failed (0x{:04X})", res.rc)));
        }
        if !self.demo {
            let (cam_guid, cam_name) = {
                let guard = self.cam.lock().unwrap();
                match guard.as_ref() {
                    Some(cam) => (cam.camera_guid(), cam.camera_name()),
                    None => ([0u8; 16], String::new()),
                }
            };
            let mut c = self.cfg.lock().unwrap();
            c.camera_guid = Some(config::format_guid(&cam_guid));
            if !cam_name.is_empty() {
                c.camera_name = Some(config::strip_serial(&cam_name));
            }
            let _ = c.save();
        }
        self.refresh_all();
        self.refresh_storage();
        if self.cam_dead.load(Ordering::Relaxed) {
            let msg = self.dead_msg.lock().unwrap().clone().unwrap_or_default();
            return Err(PtpError::new(msg));
        }
        self.state.lock().unwrap().status = "connected".to_string();
        Ok(())
    }

    fn disconnect_internal(&self, status: &str, message: &str) {
        let (recording, lv_on) = {
            let st = self.state.lock().unwrap();
            (st.recording, st.lv_on)
        };
        if self.has_cam() {
            let _ = (|| {
                if recording {
                    let _ = self.cam_op(END_MOVIE, &[], None, None);
                }
                self.restore_app_mode();
                if lv_on {
                    self.stop_live_view_ops();
                }
                let _ = self.cam_op(CLOSE_SESSION, &[], None, None);
            })();
            if let Some(mut cam) = self.cam.lock().unwrap().take() {
                cam.close();
            }
        }
        {
            let mut st = self.state.lock().unwrap();
            st.status = status.to_string();
            st.message = message.to_string();
            st.lv_on = st.lv_on && status != "disconnected";
            st.lv_info = None;
            st.recording = false;
            st.app_mode_prev = None;
            st.refresh_all_pending = false;
            st.storage_stale = false;
            st.storage = None;
            st.bulb = false;
            st.af_cancelled = false;
            st.transfer = None;
        }
        {
            let mut q = self.queue.lock().unwrap();
            q.queued = 0;
            q.remote_until = 0.0;
        }
        *self.dead_msg.lock().unwrap() = None;
        self.pending_events.lock().unwrap().clear();
        self.cam_dead.store(false, Ordering::Relaxed);
    }

    fn wait_ready(&self, timeout_secs: f64) -> u16 {
        let deadline = Instant::now() + Duration::from_secs_f64(timeout_secs.max(0.0));
        while Instant::now() < deadline {
            if self.shutdown.load(Ordering::Relaxed) {
                return DEVICE_BUSY;
            }
            let rc = match self.cam_op(DEVICE_READY, &[], None, None) {
                Ok(r) => r.rc,
                Err(_) => return UNEXPECTED_RC,
            };
            if rc != DEVICE_BUSY && rc != BULB_RELEASE_BUSY {
                return rc;
            }
            thread::sleep(Duration::from_millis(50));
        }
        DEVICE_BUSY
    }

    // ------------------------------------------------------------------
    // Events
    // ------------------------------------------------------------------

    fn poll_events(&self) {
        let Ok(res) = self.cam_op(GET_EVENT, &[], None, None) else {
            return;
        };
        if res.rc != OK || res.data.len() < 2 {
            return;
        }
        let count = u16::from_le_bytes([res.data[0], res.data[1]]) as usize;
        let n = count.min((res.data.len() - 2) / 6);
        for i in 0..n {
            let o = 2 + i * 6;
            let code = u16::from_le_bytes([res.data[o], res.data[o + 1]]);
            let param =
                u32::from_le_bytes([res.data[o + 2], res.data[o + 3], res.data[o + 4], res.data[o + 5]]);
            self.on_event(code, &[param]);
        }
    }

    fn on_event(&self, code: u16, params: &[u32]) {
        match code {
            PROP_CHANGED => {
                if let Some(p) = params.first() {
                    let c = *p as u16;
                    if props::is_setting(c) {
                        self.state.lock().unwrap().stale_props.insert(c);
                    }
                }
            }
            OBJECT_ADDED => {
                let dest = self.cfg.lock().unwrap().destination.clone();
                if dest != "card" {
                    if let Some(handle) = params.first() {
                        self.object_added(*handle);
                    }
                }
            }
            MOVIE_STARTED => {
                self.state.lock().unwrap().recording = true;
            }
            MOVIE_COMPLETE | MOVIE_INTERRUPTED => {
                let was_recording = {
                    let mut st = self.state.lock().unwrap();
                    let was = st.recording;
                    st.recording = false;
                    was
                };
                if was_recording {
                    self.restore_app_mode();
                    self.state.lock().unwrap().refresh_all_pending = true;
                }
            }
            STORE_INFO_CHANGED => {
                let mut st = self.state.lock().unwrap();
                st.storage_stale = true;
                if st.settings.contains_key("remaining") {
                    st.stale_props.insert(0xD1F1);
                }
            }
            _ => {}
        }
    }

    fn object_added(&self, handle: u32) {
        let shot = handle & 0x0FFF_FFFF;
        let jpeg_only = self.cfg.lock().unwrap().send_jpeg_only;
        let now = now_secs();
        let mut q = self.queue.lock().unwrap();
        if q.seen_handles.contains(&handle) || now < q.remote_until {
            q.seen_handles.insert(handle);
            return;
        }
        q.seen_handles.insert(handle);
        if jpeg_only && q.queued_shots.contains(&shot) {
            return; // second file of a RAW+JPEG shot: not queued
        }
        q.queued_shots.insert(shot);
        q.queued += 1;
    }

    // ------------------------------------------------------------------
    // Settings refresh
    // ------------------------------------------------------------------

    fn refresh(&self, code: u16) {
        let Ok(res) = self.cam_op(GET_PROP_DESC, &[code as u32], None, None) else {
            return;
        };
        if res.rc == OK && !res.data.is_empty() {
            if let Ok(desc) = props::parse_desc(&res.data) {
                if let Some(view) = props::describe(&desc) {
                    self.state.lock().unwrap().settings.insert(view.key.clone(), view);
                }
            }
        }
    }

    fn refresh_value(&self, code: u16) {
        let Some(key) = props::key_for_code(code) else {
            return;
        };
        let dtype = self.state.lock().unwrap().settings.get(key).map(|s| s.dtype);
        let Some(dtype) = dtype else {
            self.refresh(code);
            return;
        };
        let Ok(res) = self.cam_op(GET_PROP_VALUE, &[code as u32], None, None) else {
            return;
        };
        if res.rc == OK && !res.data.is_empty() {
            if let Ok(value) = props::decode(dtype, &res.data) {
                let mut st = self.state.lock().unwrap();
                if let Some(s) = st.settings.get_mut(key) {
                    s.label = props::label_for_code(code, &value);
                    s.value = value;
                }
            }
        }
    }

    fn refresh_all(&self) {
        self.state.lock().unwrap().settings.clear();
        for (code, _, _) in props::SETTINGS {
            self.refresh(*code);
        }
    }

    fn refresh_storage(&self) {
        let Ok(ids) = self.cam_op(GET_STORAGE_IDS, &[], None, None) else {
            return;
        };
        if ids.rc != OK || ids.data.len() < 8 {
            return;
        }
        if u32::from_le_bytes([ids.data[0], ids.data[1], ids.data[2], ids.data[3]]) == 0 {
            return;
        }
        let storage_id = u32::from_le_bytes([ids.data[4], ids.data[5], ids.data[6], ids.data[7]]);
        let Ok(info) = self.cam_op(GET_STORAGE_INFO, &[storage_id], None, None) else {
            return;
        };
        if info.rc != OK || info.data.len() < 28 {
            return;
        }
        let Ok(mut storage) = storage::parse_storage_info(&info.data) else {
            return;
        };
        if let Ok(res) = self.cam_op(GET_NUM_OBJECTS, &[storage_id, 0, 0], None, None) {
            if res.rc == OK && !res.params.is_empty() {
                storage.objects = Some(res.params[0]);
            }
        }
        self.state.lock().unwrap().storage = Some(storage);
    }

    // ------------------------------------------------------------------
    // Downloads
    // ------------------------------------------------------------------

    fn get_partial_object(&self, handle: u32, offset: u64, size: u64) -> (u16, Vec<u8>) {
        let size_lo = size as u32;
        let size_hi = (size >> 32) as u32;
        if offset > 0xFFFF_FFFF {
            let params = [handle, offset as u32, (offset >> 32) as u32, size_lo, size_hi];
            return match self.cam_op(GET_PARTIAL_OBJECT_EX, &params, None, None) {
                Ok(r) => (r.rc, r.data),
                Err(_) => (UNEXPECTED_RC, Vec::new()),
            };
        }
        let params = [handle, offset as u32, size_lo];
        if let Ok(r) = self.cam_op(GET_PARTIAL_OBJECT, &params, None, None) {
            if r.rc == OK {
                return (r.rc, r.data);
            }
            let ex_params = [handle, offset as u32, (offset >> 32) as u32, size_lo, size_hi];
            if let Ok(r2) = self.cam_op(GET_PARTIAL_OBJECT_EX, &ex_params, None, None) {
                if r2.rc == OK {
                    return (r2.rc, r2.data);
                }
            }
            return (r.rc, r.data);
        }
        let ex_params = [handle, offset as u32, (offset >> 32) as u32, size_lo, size_hi];
        match self.cam_op(GET_PARTIAL_OBJECT_EX, &ex_params, None, None) {
            Ok(r2) => (r2.rc, r2.data),
            Err(_) => (UNEXPECTED_RC, Vec::new()),
        }
    }

    fn transfer_step(&self) {
        let needs_next = self.state.lock().unwrap().transfer.is_none();
        if needs_next {
            {
                let mut q = self.queue.lock().unwrap();
                q.queued = q.queued.saturating_sub(1);
            }
            // NEXT_TRANSFER hands out (and unlocks) the oldest queued file. Only called when a
            // file is known to be queued; see object_added.
            let Ok(res) = self.cam_op(NEXT_TRANSFER, &[OK as u32], None, None) else {
                return;
            };
            if res.rc != OK || res.data.len() < 6 {
                return;
            }
            let data = &res.data;
            let handle = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
            let n = data[5] as usize;
            let path_end = 6 + n * 2;
            if path_end + 4 > data.len() {
                return;
            }
            let path = crate::ptpip::decode_utf16le(&data[6..path_end]);
            let path = path.trim_end_matches('\0');
            let size = u32::from_le_bytes([
                data[path_end],
                data[path_end + 1],
                data[path_end + 2],
                data[path_end + 3],
            ]) as u64;
            let _ = self.cam_op(GET_OBJECT_INFO, &[handle], None, None);
            let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
            let state = TransferState {
                handle,
                name,
                size,
                done: 0,
                buf: Vec::new(),
                start: now_secs(),
                speed: 0.0,
            };
            self.state.lock().unwrap().transfer = Some(state);
        }
        let (handle, done, size) = {
            let st = self.state.lock().unwrap();
            match &st.transfer {
                Some(t) => (t.handle, t.done, t.size),
                None => return,
            }
        };
        let lv_on = self.state.lock().unwrap().lv_on;
        let lv_during = self.cfg.lock().unwrap().lv_during_transfer;
        let chunk = if lv_on && lv_during {
            CHUNK_SHARED
        } else {
            CHUNK_SOLO
        };
        let want = chunk.min(size.saturating_sub(done));
        let (rc, data) = self.get_partial_object(handle, done, want);
        if rc != OK || data.is_empty() {
            let mut st = self.state.lock().unwrap();
            let name = st.transfer.as_ref().map(|t| t.name.clone()).unwrap_or_default();
            st.message = format!("Download of {name} failed (0x{rc:04X})");
            st.transfer = None;
            return;
        }
        let finished = {
            let mut st = self.state.lock().unwrap();
            let Some(t) = st.transfer.as_mut() else { return };
            t.buf.extend_from_slice(&data);
            t.done += data.len() as u64;
            let elapsed = (now_secs() - t.start).max(1e-3);
            t.speed = round2(t.done as f64 / 1e6 / elapsed);
            t.done >= t.size
        };
        if finished {
            let (name, bytes) = {
                let mut st = self.state.lock().unwrap();
                match st.transfer.take() {
                    Some(t) => (t.name, t.buf),
                    None => return,
                }
            };
            self.save_file(&name, &bytes);
        }
    }

    fn save_file(&self, filename: &str, data: &[u8]) {
        let folder = PathBuf::from(&self.cfg.lock().unwrap().folder);
        if std::fs::create_dir_all(&folder).is_err() {
            self.state.lock().unwrap().message =
                format!("Download of {filename} failed (cannot create folder)");
            return;
        }
        let path = unique_path(&folder, filename);
        if let Err(e) = std::fs::write(&path, data) {
            self.state.lock().unwrap().message = format!("Download of {filename} failed ({e})");
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| filename.to_string());
        let mut st = self.state.lock().unwrap();
        st.last_saved = Some(path.to_string_lossy().into_owned());
        st.recent.insert(
            0,
            RecentItem {
                name,
                size: data.len() as u64,
                time: time_hm(),
            },
        );
        st.recent.truncate(8);
    }

    fn start_demo_transfer(&self) {
        let mut st = self.state.lock().unwrap();
        let n = 2300 + st.recent.len();
        st.transfer = Some(TransferState {
            handle: 0,
            name: format!("DSC_{n}.JPG"),
            size: 11_000_000,
            done: 0,
            buf: Vec::new(),
            start: now_secs(),
            speed: 0.9,
        });
    }

    fn demo_transfer_step(&self) {
        // Simulated download at ~1 MB/s.
        let mut finished: Option<(String, u64)> = None;
        {
            let mut st = self.state.lock().unwrap();
            if let Some(t) = st.transfer.as_mut() {
                t.done = (t.done + 600_000).min(t.size);
                let elapsed = (now_secs() - t.start).max(1e-3);
                t.speed = round2(t.done as f64 / 1e6 / elapsed);
                if t.done >= t.size {
                    finished = Some((t.name.clone(), t.size));
                    st.transfer = None;
                }
            }
        }
        if let Some((name, size)) = finished {
            let mut st = self.state.lock().unwrap();
            st.recent.insert(
                0,
                RecentItem {
                    name,
                    size,
                    time: time_hm(),
                },
            );
            st.recent.truncate(8);
        }
        self.sleep(0.1);
    }

    // ------------------------------------------------------------------
    // Shutter helper / movie helpers
    // ------------------------------------------------------------------

    fn shutter_value(&self) -> Option<i64> {
        let mut dtype = self
            .state
            .lock()
            .unwrap()
            .settings
            .get("shutter")
            .map(|s| s.dtype);
        if dtype.is_none() {
            if let Ok(res) = self.cam_op(GET_PROP_DESC, &[0x500D], None, None) {
                if res.rc == OK && !res.data.is_empty() {
                    if let Ok(d) = props::parse_desc(&res.data) {
                        dtype = Some(d.dtype);
                    }
                }
            }
        }
        let dtype = dtype.unwrap_or(6);
        if let Ok(res) = self.cam_op(GET_PROP_VALUE, &[0x500D], None, None) {
            if res.rc == OK && !res.data.is_empty() {
                if let Ok(v) = props::decode(dtype, &res.data) {
                    if let Some(i) = v.as_i64() {
                        return Some(i);
                    }
                }
            }
        }
        self.state
            .lock()
            .unwrap()
            .settings
            .get("shutter")
            .and_then(|s| s.value.as_i64())
    }

    /// Write a raw property value using the camera's own descriptor type.
    fn set_property(&self, code: u16, value: i64) -> u16 {
        let Ok(desc) = self.cam_op(GET_PROP_DESC, &[code as u32], None, None) else {
            return UNEXPECTED_RC;
        };
        if desc.rc != OK || desc.data.is_empty() {
            return desc.rc;
        }
        let Ok(parsed) = props::parse_desc(&desc.data) else {
            return UNEXPECTED_RC;
        };
        let Ok(bytes) = props::encode(parsed.dtype, &PropValue::Int(value)) else {
            return UNEXPECTED_RC;
        };
        match self.cam_op(SET_PROP_VALUE, &[code as u32], Some(&bytes), None) {
            Ok(r) => r.rc,
            Err(_) => UNEXPECTED_RC,
        }
    }

    fn restore_app_mode(&self) {
        let prev = self.state.lock().unwrap().app_mode_prev.take();
        if let Some(prev) = prev {
            if self.has_cam() {
                let _ = self.set_property(APPLICATION_MODE, prev);
            }
        }
    }
}

fn unique_path(folder: &Path, filename: &str) -> PathBuf {
    let path = folder.join(filename);
    if !path.exists() {
        return path;
    }
    let (stem, suffix) = match filename.rsplit_once('.') {
        Some((s, ext)) if !s.is_empty() => (s.to_string(), format!(".{ext}")),
        _ => (filename.to_string(), String::new()),
    };
    let mut i = 1;
    loop {
        let candidate = folder.join(format!("{stem}_{i}{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
        i += 1;
    }
}

fn worker_loop(sh: Arc<Shared>) {
    let mut n: u64 = 0;
    let mut t0 = now_secs();
    let mut next_poll = 0.0f64;
    let mut last_heartbeat = now_secs();
    let mut use_ex_lv = !sh.demo;

    loop {
        if sh.shutdown.load(Ordering::Relaxed) {
            break;
        }
        let has_cam = sh.has_cam();
        let alive = if has_cam {
            let guard = sh.cam.lock().unwrap();
            guard.as_ref().map(|c| c.alive()).unwrap_or(false)
        } else {
            false
        };
        if !has_cam || !alive || sh.cam_dead.load(Ordering::Relaxed) {
            if has_cam {
                let msg = {
                    let dead = sh.cam_dead.load(Ordering::Relaxed);
                    if dead {
                        let m = sh.dead_msg.lock().unwrap().clone();
                        match m {
                            Some(e) if !e.is_empty() => format!("Connection lost: {e}"),
                            _ => "Connection to the camera was lost.".to_string(),
                        }
                    } else {
                        "Connection to the camera was lost.".to_string()
                    }
                };
                sh.disconnect_internal("error", &msg);
            }
            let (host, auto) = {
                let c = sh.cfg.lock().unwrap();
                (c.camera_host.clone(), c.auto_connect)
            };
            if sh.connect_paused.load(Ordering::Relaxed) || host.is_none() || !auto {
                sh.sleep(0.5);
                continue;
            }
            if let Err(e) = sh.connect() {
                sh.disconnect_internal("error", &format!("Cannot connect: {e}"));
                sh.sleep(3.0);
            } else {
                next_poll = 0.0;
                last_heartbeat = now_secs();
            }
            continue;
        }

        // Drain events delivered on the PTP/IP event channel.
        loop {
            let ev = sh.pending_events.lock().unwrap().pop_front();
            match ev {
                Some((code, params)) => sh.on_event(code, &params),
                None => break,
            }
        }
        if now_secs() >= next_poll {
            sh.poll_events();
            next_poll = now_secs() + 0.25;
        }
        loop {
            let code = sh.state.lock().unwrap().stale_props.pop_first();
            let Some(code) = code else { break };
            if code == 0x500E {
                // Mode dial changed: writability of other settings changes too.
                sh.refresh_all();
            } else {
                sh.refresh_value(code);
            }
        }
        let refresh_all_pending = {
            let mut st = sh.state.lock().unwrap();
            std::mem::replace(&mut st.refresh_all_pending, false)
        };
        if refresh_all_pending {
            sh.refresh_all();
        }
        let storage_stale = {
            let mut st = sh.state.lock().unwrap();
            std::mem::replace(&mut st.storage_stale, false)
        };
        if storage_stale {
            sh.refresh_storage();
        }

        // Keep-awake heartbeat: while connected with live view off, touch the camera
        // periodically so its standby/power-off timer does not put Wi-Fi to sleep.
        let (keep_awake, lv_for_hb) = {
            let k = sh.cfg.lock().unwrap().keep_awake;
            let lv = sh.state.lock().unwrap().lv_on;
            (k, lv)
        };
        if keep_awake && !lv_for_hb && now_secs() - last_heartbeat >= 10.0 {
            last_heartbeat = now_secs();
            let _ = sh.cam_op(GET_DEVICE_INFO, &[], None, None);
            let _ = sh.cam_op(DEVICE_READY, &[], None, None);
        }

        let has_transfer = sh.state.lock().unwrap().transfer.is_some();
        let queued = sh.queue.lock().unwrap().queued;
        if has_transfer || queued > 0 {
            if sh.demo {
                sh.demo_transfer_step();
            } else {
                sh.transfer_step();
            }
            let lv_during = sh.cfg.lock().unwrap().lv_during_transfer;
            if !lv_during {
                continue; // like SnapBridge: give the whole link to the download
            }
        }

        let lv_on = sh.state.lock().unwrap().lv_on;
        if lv_on {
            let mut got_ex = false;
            let mut res_opt: Option<OpResult> = None;
            if use_ex_lv {
                match sh.cam_op(GET_LV_EX, &[], None, None) {
                    Ok(r) => {
                        if r.rc == OK {
                            res_opt = Some(r);
                            got_ex = true;
                        } else if r.rc == NOT_LIVE_VIEW {
                            sh.start_live_view_ops();
                            sh.wait_ready(10.0);
                            continue;
                        } else if r.rc == DEVICE_BUSY {
                            sh.sleep(0.03);
                            continue;
                        } else {
                            // 0x9428 not supported by this body: fall back to 0x9203.
                            use_ex_lv = false;
                            continue;
                        }
                    }
                    Err(_) => continue,
                }
            } else {
                match sh.cam_op(GET_LV, &[], None, None) {
                    Ok(r) => res_opt = Some(r),
                    Err(_) => continue,
                }
            }
            let Some(res) = res_opt else { continue };
            if res.rc == NOT_LIVE_VIEW {
                sh.start_live_view_ops();
                sh.wait_ready(10.0);
                continue;
            }
            if res.rc == OK {
                let data = res.data;
                let (info, j) = if got_ex {
                    if let Some(ex) = lv::parse_lv_header_ex(&data) {
                        let j = if data.len() > ex.header_len
                            && data[ex.header_len] == 0xFF
                            && data.get(ex.header_len + 1) == Some(&0xD8)
                        {
                            Some(ex.header_len)
                        } else {
                            data.windows(2).position(|w| w == [0xFF, 0xD8])
                        };
                        (Some(ex.info), j)
                    } else {
                        (None, data.windows(2).position(|w| w == [0xFF, 0xD8]))
                    }
                } else {
                    let j = if data.len() >= 386 && data[384] == 0xFF && data[385] == 0xD8 {
                        Some(384usize)
                    } else {
                        data.windows(2).position(|w| w == [0xFF, 0xD8])
                    };
                    let info = j.and_then(|j| lv::parse_lv_header(&data[..j]));
                    (info, j)
                };
                if let Some(j) = j {
                    let frame = data[j..].to_vec();
                    sh.store_frame(frame, info);
                    n += 1;
                    if sh.demo {
                        sh.sleep(0.03);
                    }
                }
            } else {
                sh.sleep(0.03);
            }
            let now = now_secs();
            if now - t0 >= 1.0 {
                sh.state.lock().unwrap().fps = n as f64 / (now - t0);
                n = 0;
                t0 = now;
            }
        } else {
            sh.state.lock().unwrap().fps = 0.0;
            sh.sleep(0.1);
        }
    }
}

/// Re-export used by tests/bridge to construct a demo camera without depending on demo module paths.
pub fn demo_cam() -> Box<dyn CameraOps> {
    Box::new(DemoCam::new())
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// Build a test controller: no worker,
    /// already connected, live view on, one `shutter` setting (dtype 6, value 400).
    pub fn make(cfg: Config, cam: Box<dyn CameraOps>) -> Arc<Controller> {
        let shared = Shared::new(cfg, false);
        *shared.cam.lock().unwrap() = Some(cam);
        {
            let mut st = shared.state.lock().unwrap();
            st.status = "connected".to_string();
            st.lv_on = true;
            let value = PropValue::Int(400);
            let view = SettingView {
                key: "shutter".to_string(),
                title: "Shutter speed".to_string(),
                writable: false,
                label: props::label_for_code(0x500D, &value),
                value,
                options: Vec::new(),
                dtype: 6,
            };
            st.settings.insert("shutter".to_string(), view);
        }
        Arc::new(Controller {
            shared: Arc::new(shared),
            worker: None,
        })
    }

    pub fn set_cfg(ctl: &Arc<Controller>, f: impl FnOnce(&mut Config)) {
        f(&mut ctl.shared.cfg.lock().unwrap());
    }

    pub fn set_lv_on(ctl: &Arc<Controller>, on: bool) {
        ctl.shared.state.lock().unwrap().lv_on = on;
    }

    pub fn set_queued(ctl: &Arc<Controller>, n: usize) {
        ctl.shared.queue.lock().unwrap().queued = n;
    }

    pub fn queued(ctl: &Arc<Controller>) -> usize {
        ctl.shared.queue.lock().unwrap().queued
    }

    pub fn set_remote_until(ctl: &Arc<Controller>, t: f64) {
        ctl.shared.queue.lock().unwrap().remote_until = t;
    }

    pub fn remote_until(ctl: &Arc<Controller>) -> f64 {
        ctl.shared.queue.lock().unwrap().remote_until
    }

    pub fn stale_props(ctl: &Arc<Controller>) -> Vec<u16> {
        ctl.shared
            .state
            .lock()
            .unwrap()
            .stale_props
            .iter()
            .copied()
            .collect()
    }

    pub fn insert_setting(ctl: &Arc<Controller>, key: &str, value: PropValue, dtype: u16) {
        let Some(code) = props::code_for_key(key) else {
            return;
        };
        let view = SettingView {
            key: key.to_string(),
            title: props::title_for_code(code).unwrap_or("").to_string(),
            writable: false,
            label: props::label_for_code(code, &value),
            value,
            options: Vec::new(),
            dtype,
        };
        ctl.shared
            .state
            .lock()
            .unwrap()
            .settings
            .insert(key.to_string(), view);
    }

    pub fn setting_dtype(ctl: &Arc<Controller>, key: &str) -> Option<u16> {
        ctl.shared
            .state
            .lock()
            .unwrap()
            .settings
            .get(key)
            .map(|s| s.dtype)
    }

    pub fn on_event(ctl: &Arc<Controller>, code: u16, params: &[u32]) {
        ctl.shared.on_event(code, params);
    }

    pub fn transfer_set(ctl: &Arc<Controller>) -> bool {
        ctl.shared.state.lock().unwrap().transfer.is_some()
    }

    pub fn recent(ctl: &Arc<Controller>) -> Vec<RecentItem> {
        ctl.shared.state.lock().unwrap().recent.clone()
    }

    pub fn transfer_step(ctl: &Arc<Controller>) {
        ctl.shared.transfer_step();
    }

    pub fn get_partial_object(ctl: &Arc<Controller>, handle: u32, offset: u64, size: u64) -> (u16, Vec<u8>) {
        ctl.shared.get_partial_object(handle, offset, size)
    }

    pub fn lv_info(ctl: &Arc<Controller>) -> Option<LvInfo> {
        ctl.shared.state.lock().unwrap().lv_info.clone()
    }

    pub fn bulb(ctl: &Arc<Controller>) -> bool {
        ctl.shared.state.lock().unwrap().bulb
    }

    pub fn recording(ctl: &Arc<Controller>) -> bool {
        ctl.shared.state.lock().unwrap().recording
    }

    pub fn shift_bulb_start(ctl: &Arc<Controller>, delta_secs: f64) {
        ctl.shared.state.lock().unwrap().bulb_started += delta_secs;
    }

    pub fn wait_ready(ctl: &Arc<Controller>, timeout: f64) -> u16 {
        ctl.shared.wait_ready(timeout)
    }
}
