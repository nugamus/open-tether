//! Connection diagnostics: local network, camera reachability and conflicting vendor software.

use crate::discovery::default_interface;
use crate::ptpip::{connect_tcp, PORT};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Nikon's Wireless Transmitter Utility keeps this Windows service connected to paired cameras,
/// and a camera accepts only one computer connection at a time.
pub const NIKON_SERVICE: &str = "NkPtpEnumWT3";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostics {
    pub local_ip: Option<String>,
    pub nikon_service: String,
    pub camera_host: Option<String>,
    pub camera_reachable: Option<bool>,
    pub same_subnet: Option<bool>,
}

/// Test TCP reachability of the PTP/IP port.
pub fn reachable(host: &str, timeout: Duration) -> bool {
    connect_tcp(host, PORT, timeout).is_ok()
}

/// "running", "stopped" or "absent" (non-Windows or not installed).
pub fn nikon_service() -> String {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("sc")
            .args(["query", NIKON_SERVICE])
            .creation_flags(NO_WINDOW)
            .output();
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains("RUNNING") {
                return "running".to_string();
            }
            if text.contains("STOPPED") || text.contains("STOP_PENDING") {
                return "stopped".to_string();
            }
        }
        "absent".to_string()
    }
    #[cfg(not(target_os = "windows"))]
    {
        "absent".to_string()
    }
}

/// Start/stop the vendor service (Windows shows a UAC prompt; graceful no-op elsewhere).
pub fn set_nikon_service(running: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let action = if running {
            "Start-Service"
        } else {
            "Stop-Service -Force"
        };
        let script = format!(
            "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList \
             '-NoProfile -Command {action} {NIKON_SERVICE}; Stop-Process -Name NkPtpipStorage -Force -ErrorAction SilentlyContinue'"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(NO_WINDOW)
            .status();
        nikon_service()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = running;
        "absent".to_string()
    }
}

pub fn report(camera_host: Option<&str>, connected: bool) -> Diagnostics {
    let local = default_interface().map(|ip| ip.to_string());
    let mut camera_reachable = None;
    if let Some(host) = camera_host {
        if connected {
            camera_reachable = Some(true);
        } else {
            camera_reachable = Some(reachable(host, Duration::from_millis(1500)));
        }
    }
    let same_subnet = match (camera_host, local.as_deref()) {
        (Some(host), Some(local)) => {
            Some(host.rsplit_once('.').map(|(h, _)| h) == local.rsplit_once('.').map(|(l, _)| l))
        }
        _ => None,
    };
    Diagnostics {
        local_ip: local,
        nikon_service: nikon_service(),
        camera_host: camera_host.map(str::to_string),
        camera_reachable,
        same_subnet,
    }
}
