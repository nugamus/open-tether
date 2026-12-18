//! Per-user settings stored outside the repository.
//!
//! Uses `%APPDATA%/OpenTether/config.json` on Windows and the standard user config directory
//! elsewhere (`~/.config/OpenTether/config.json`); earlier keys are preserved.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

pub const APP_DIR: &str = "OpenTether";
pub const FILE_NAME: &str = "config.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// This computer's PTP/IP identity, 32 hex characters, created on first run.
    pub guid: Option<String>,
    pub computer_name: Option<String>,
    /// IP of the paired camera.
    pub camera_host: Option<String>,
    pub camera_name: Option<String>,
    /// GUID of the paired camera (dashed UUID form, written after a successful connect).
    #[serde(default)]
    pub camera_guid: Option<String>,
    /// "card" or "both".
    pub destination: String,
    pub folder: String,
    pub auto_connect: bool,
    pub lv_during_transfer: bool,
    /// Camera Auto send is set to "JPEG only" (see docs/PROTOCOL.md queue notes).
    pub send_jpeg_only: bool,
    /// Send a periodic heartbeat while connected so the camera does not enter standby.
    #[serde(default = "default_true")]
    pub keep_awake: bool,
    /// Preserve any keys an earlier version or another tool wrote.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            guid: None,
            computer_name: None,
            camera_host: None,
            camera_name: None,
            camera_guid: None,
            destination: "both".to_string(),
            folder: default_folder(),
            auto_connect: true,
            lv_during_transfer: false,
            send_jpeg_only: true,
            keep_awake: true,
            extra: Map::new(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(base) = directories::BaseDirs::new() {
        return base.config_dir().join(APP_DIR);
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join(APP_DIR);
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join(APP_DIR);
    }
    PathBuf::from(".").join(APP_DIR)
}

pub fn config_file() -> PathBuf {
    config_dir().join(FILE_NAME)
}

fn default_folder() -> String {
    if let Some(base) = directories::UserDirs::new() {
        return base
            .home_dir()
            .join("Pictures")
            .join("OpenTether")
            .to_string_lossy()
            .into_owned();
    }
    PathBuf::from("Pictures")
        .join("OpenTether")
        .to_string_lossy()
        .into_owned()
}

fn hostname() -> String {
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() {
                return v.chars().take(30).collect();
            }
        }
    }
    "OpenTether".to_string()
}

impl Config {
    /// Load from the standard config file, filling defaults and saving back (like `config.load`).
    pub fn load() -> Self {
        let path = config_file();
        let mut cfg = Config::default();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                merge_config(&mut cfg, v);
            }
        }
        if cfg.guid.as_deref().map(|g| g.is_empty()).unwrap_or(true) {
            cfg.guid = Some(uuid::Uuid::new_v4().simple().to_string());
        }
        if cfg.computer_name.as_deref().map(|n| n.is_empty()).unwrap_or(true) {
            cfg.computer_name = Some(hostname());
        }
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = config_dir();
        std::fs::create_dir_all(&dir)?;
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(dir.join(FILE_NAME), text)
    }

    pub fn guid_bytes(&self) -> Vec<u8> {
        self.guid.as_deref().map(hex_decode).unwrap_or_default()
    }

    pub fn camera_name_clean(&self) -> Option<String> {
        self.camera_name.as_deref().map(strip_serial)
    }
}

fn merge_config(cfg: &mut Config, v: Value) {
    let Value::Object(map) = v else { return };
    for (k, val) in map {
        match k.as_str() {
            "guid" => cfg.guid = val.as_str().map(str::to_string),
            "computer_name" => cfg.computer_name = val.as_str().map(str::to_string),
            "camera_host" => cfg.camera_host = val.as_str().map(str::to_string),
            "camera_name" => cfg.camera_name = val.as_str().map(str::to_string),
            "camera_guid" => cfg.camera_guid = val.as_str().map(str::to_string),
            "destination" => {
                if let Some(s) = val.as_str() {
                    if s == "card" || s == "both" {
                        cfg.destination = s.to_string();
                    }
                }
            }
            "folder" => {
                if let Some(s) = val.as_str() {
                    if !s.is_empty() {
                        cfg.folder = s.to_string();
                    }
                }
            }
            "auto_connect" => {
                if let Some(b) = val.as_bool() {
                    cfg.auto_connect = b;
                }
            }
            "lv_during_transfer" => {
                if let Some(b) = val.as_bool() {
                    cfg.lv_during_transfer = b;
                }
            }
            "send_jpeg_only" => {
                if let Some(b) = val.as_bool() {
                    cfg.send_jpeg_only = b;
                }
            }
            "keep_awake" => {
                if let Some(b) = val.as_bool() {
                    cfg.keep_awake = b;
                }
            }
            _ => {
                cfg.extra.insert(k, val);
            }
        }
    }
}

/// Decode a hex string to bytes (case-insensitive; ignores whitespace).
pub fn hex_decode(s: &str) -> Vec<u8> {
    let chars: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16);
        let lo = (pair[1] as char).to_digit(16);
        if let (Some(hi), Some(lo)) = (hi, lo) {
            out.push(((hi << 4) | lo) as u8);
        }
    }
    out
}

/// "Z_6_6060658" -> "Z 6"; "Z 6 6060658" -> "Z 6" (drops the serial suffix after the last space).
pub fn strip_serial(name: &str) -> String {
    let replaced = name.replace('_', " ");
    match replaced.rsplit_once(' ') {
        Some((head, _)) if !head.is_empty() => head.to_string(),
        _ => replaced,
    }
}

/// Format 16 bytes as a dashed lowercase UUID.
pub fn format_guid(bytes: &[u8]) -> String {
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    if hex.len() >= 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        )
    } else {
        hex
    }
}
