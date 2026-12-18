//! JSON types shared with the bridge (mirrors `opentether_core` snapshots).
//! Kept in the UI crate so it compiles for wasm32 without native core dependencies.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PropValue {
    Int(i64),
    Str(String),
    Array(Vec<PropValue>),
}

impl PropValue {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            PropValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        match self {
            PropValue::Int(v) => serde_json::json!(v),
            PropValue::Str(s) => serde_json::json!(s),
            PropValue::Array(items) => {
                serde_json::Value::Array(items.iter().map(PropValue::to_json).collect())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SettingOption {
    pub value: PropValue,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct Setting {
    pub key: String,
    pub title: String,
    pub writable: bool,
    pub value: PropValue,
    pub label: String,
    #[serde(default)]
    pub options: Vec<SettingOption>,
    #[serde(rename = "type")]
    pub dtype: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LvInfo {
    pub jpeg: [u16; 2],
    pub whole: [u16; 2],
    pub display: [u16; 4],
    pub af: [u16; 4],
    pub focus: String,
    #[serde(default)]
    pub rotation: u8,
    #[serde(default)]
    pub focus_drive: u8,
    #[serde(default)]
    pub zoom_drive: u8,
    #[serde(default)]
    pub af_areas: Vec<[u16; 4]>,
    #[serde(default)]
    pub af_number: u8,
    #[serde(default)]
    pub tracking_status: u8,
    #[serde(default)]
    pub level_angle: i32,
    #[serde(default)]
    pub level_pitch: i32,
    #[serde(default)]
    pub level_yaw: i32,
    #[serde(default)]
    pub countdown: u16,
    #[serde(default)]
    pub movie_remaining: i32,
    #[serde(default)]
    pub selected_focus_area: u8,
    #[serde(default)]
    pub af_mode: u8,
    #[serde(default)]
    pub facial_recognition_number: u8,
    #[serde(default)]
    pub af_facial_index: u8,
    #[serde(default)]
    pub focus_ability: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct Storage {
    pub storage_type: u16,
    pub filesystem_type: u16,
    pub access: u16,
    pub capacity: u64,
    pub free_bytes: u64,
    pub free_images: u32,
    pub label: String,
    #[serde(default)]
    pub objects: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Recent {
    pub name: String,
    pub size: u64,
    pub time: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Transfer {
    pub name: String,
    pub done: u64,
    pub size: u64,
    pub speed: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[allow(dead_code)]
pub struct Snapshot {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub camera: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub settings: BTreeMap<String, Setting>,
    #[serde(default)]
    pub lv: bool,
    #[serde(default)]
    pub fps: f64,
    #[serde(default)]
    pub recording: bool,
    #[serde(default)]
    pub bulb: bool,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub last_saved: Option<String>,
    #[serde(default)]
    pub recent: Vec<Recent>,
    #[serde(default)]
    pub queued: usize,
    #[serde(default)]
    pub lv_info: Option<LvInfo>,
    #[serde(default)]
    pub storage: Option<Storage>,
    #[serde(default)]
    pub transfer: Option<Transfer>,
    #[serde(default)]
    pub lv_during_transfer: bool,
    #[serde(default)]
    pub send_jpeg_only: bool,
    #[serde(default = "default_true")]
    pub keep_awake: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize)]
#[allow(dead_code)]
pub struct DiscoveredCamera {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub guid: Option<String>,
    #[serde(default)]
    pub vid: Option<String>,
    #[serde(default)]
    pub pid: Option<String>,
    #[serde(default)]
    pub apps: Option<String>,
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub current: bool,
    #[serde(default)]
    pub link_local: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Diagnostics {
    #[serde(default)]
    pub local_ip: Option<String>,
    #[serde(default)]
    pub nikon_service: String,
    #[serde(default)]
    pub camera_host: Option<String>,
    #[serde(default)]
    pub camera_reachable: Option<bool>,
    #[serde(default)]
    pub same_subnet: Option<bool>,
}

pub fn percent(t: &Transfer) -> u64 {
    if t.size > 0 {
        (100 * t.done / t.size).min(100)
    } else {
        0
    }
}

pub fn fmt_size(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1e6)
    } else {
        format!("{} KB", ((n + 500) / 1000).max(1))
    }
}

pub fn fmt_gb(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1} GB", n as f64 / 1e9)
    } else {
        format!("{} MB", (n + 500_000) / 1_000_000)
    }
}

pub fn format_fps(fps: f64) -> String {
    if (fps.round() - fps).abs() < 0.05 {
        format!("{}", fps.round() as i64)
    } else {
        format!("{fps:.1}")
    }
}

pub fn format_objects(n: u64) -> String {
    // Thousands separators like JS toLocaleString().
    let s = n.to_string();
    let mut out = String::new();
    let len = s.len();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
