//! Nikon live-view image headers (0x9203 384-byte header, and 0x9428 Ex variant).

use serde::{Deserialize, Serialize};

pub const LV_HEADER_LEN: usize = 384;
pub const LV_EX_V1_HEADER_LEN: usize = 512;
pub const LV_EX_V2_HEADER_LEN: usize = 1024;

/// Parsed live-view header. `whole` is the sensor-sized coordinate space that
/// `ChangeAfArea` (0x9205) expects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LvInfo {
    /// JPEG image width, height (e.g. 640x424).
    pub jpeg: [u16; 2],
    /// Whole-image (sensor space) width, height (e.g. 6048x4024).
    pub whole: [u16; 2],
    /// Display area width, height, centre X, centre Y.
    pub display: [u16; 4],
    /// AF area width, height, centre X, centre Y.
    pub af: [u16; 4],
    /// Focus state: "unknown", "deviated" or "match".
    pub focus: String,
    /// Selected focus area index (offset 36).
    #[serde(default)]
    pub selected_focus_area: u8,
    /// AF mode / face-detection flag (offset 69, 1 = enabled).
    #[serde(default)]
    pub af_mode: u8,
    /// Number of facial-recognition AF areas in `af_areas` (offset 70).
    #[serde(default)]
    pub facial_recognition_number: u8,
    /// Selected face/eye index (offset 71).
    #[serde(default)]
    pub af_facial_index: u8,
    /// Whether AF is available (offset 49 == 1).
    #[serde(default)]
    pub focus_ability: bool,
    /// Rotation: 1 = CCW, 2 = CW, 3 = upside down, else none.
    #[serde(default)]
    pub rotation: u8,
    /// Focus drive: 1 = driving, else still.
    #[serde(default)]
    pub focus_drive: u8,
    /// Zoom drive: 1 = driving, else still.
    #[serde(default)]
    pub zoom_drive: u8,
    /// Countdown timer.
    #[serde(default)]
    pub countdown: u16,
    /// Raw focus state byte (0 unknown, 1 deviated, 2 match).
    #[serde(default)]
    pub focus_state: u8,
    /// 35 AF areas: width, height, centre X, centre Y each.
    #[serde(default)]
    pub af_areas: Vec<[u16; 4]>,
    /// Number of valid AF/detection boxes in `af_areas` (0x9203: facial count; 0x9428: afNumber).
    #[serde(default)]
    pub af_number: u8,
    /// 0x9428 tracking status byte.
    #[serde(default)]
    pub tracking_status: u8,
    /// Electronic level from the 0x9428 Ex header (angle/roll, pitch, yaw).
    #[serde(default)]
    pub level_angle: i32,
    #[serde(default)]
    pub level_pitch: i32,
    #[serde(default)]
    pub level_yaw: i32,
    /// Movie recording state byte (offset 68) and recording remaining time (offset 64).
    #[serde(default)]
    pub movie_recording: u8,
    #[serde(default)]
    pub movie_remaining: i32,
}

fn be_u16(d: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([d[o], d[o + 1]])
}

fn be_i32(d: &[u8], o: usize) -> i32 {
    i32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

fn focus_str(b: u8) -> String {
    match b {
        1 => "deviated".to_string(),
        2 => "match".to_string(),
        _ => "unknown".to_string(),
    }
}

/// Decode the 384-byte Nikon live-view header (big-endian; see docs/PROTOCOL.md).
pub fn parse_lv_header(data: &[u8]) -> Option<LvInfo> {
    if data.len() < 49 {
        return None;
    }
    let jpeg = [be_u16(data, 8), be_u16(data, 10)];
    let whole = [be_u16(data, 12), be_u16(data, 14)];
    let display = [
        be_u16(data, 16),
        be_u16(data, 18),
        be_u16(data, 20),
        be_u16(data, 22),
    ];
    let af = [
        be_u16(data, 24),
        be_u16(data, 26),
        be_u16(data, 28),
        be_u16(data, 30),
    ];
    let focus_state = data[48];
    let facial_count = if data.len() > 70 { data[70] } else { 0 };
    let mut af_areas = Vec::new();
    if data.len() >= 352 {
        for i in 0..35 {
            let o = 72 + i * 8;
            af_areas.push([
                be_u16(data, o),
                be_u16(data, o + 2),
                be_u16(data, o + 4),
                be_u16(data, o + 6),
            ]);
        }
    }
    Some(LvInfo {
        jpeg,
        whole,
        display,
        af,
        focus: focus_str(focus_state),
        selected_focus_area: data[36],
        af_mode: if data.len() > 69 { data[69] } else { 0 },
        facial_recognition_number: if data.len() > 70 { data[70] } else { 0 },
        af_facial_index: if data.len() > 71 { data[71] } else { 0 },
        focus_ability: data.len() > 49 && data[49] == 1,
        rotation: data[37],
        focus_drive: data[38],
        zoom_drive: data[39],
        countdown: be_u16(data, 46),
        focus_state,
        af_areas,
        af_number: facial_count,
        tracking_status: 0,
        level_angle: -1, // 0x9203 has no electronic level; -1 = unavailable in the UI
        level_pitch: 0,
        level_yaw: 0,
        movie_recording: if data.len() > 68 { data[68] } else { 0 },
        movie_remaining: if data.len() >= 68 { be_i32(data, 64) } else { 0 },
    })
}

/// Result of `0x9428 GetLiveViewImageEx`: header length plus parsed info.
#[derive(Debug, Clone)]
pub struct LvExHeader {
    pub header_len: usize,
    pub info: LvInfo,
}

/// Parse the `0x9428 GetLiveViewImageEx` header (SnapBridge `b8.java` layout, big-endian).
/// v1 (major 1): 512-byte header, 42 AF/detection areas from offset 48; JPEG at 512.
/// v2 (major 2): 1024-byte header, 96 areas; JPEG at 1024.
///
/// For Auto-area AF the `af_areas[0..af_number]` entries are the detection boxes that the
/// camera shows while focusing (half-press); in Single/Wide modes `af_number` is 1 and
/// `af_areas[0]` is the focus-area box.
pub fn parse_lv_header_ex(data: &[u8]) -> Option<LvExHeader> {
    if data.len() < 48 {
        return None;
    }
    let major = be_u16(data, 0);
    let minor = be_u16(data, 2);
    let v2 = major >= 2;
    let header_len = if v2 {
        LV_EX_V2_HEADER_LEN
    } else {
        LV_EX_V1_HEADER_LEN
    };
    let area_count = if v2 { 96usize } else { 42usize };
    if data.len() < 48 {
        return None;
    }
    let whole = [be_u16(data, 16), be_u16(data, 18)];
    let display = [
        be_u16(data, 20),
        be_u16(data, 22),
        be_u16(data, 24),
        be_u16(data, 26),
    ];
    let jpeg = [be_u16(data, 28), be_u16(data, 30)];
    let focus_ability = data[40] == 1;
    let focus_drive = data[41];
    let focus_state = data[42];
    let af_mode = data[43];
    let af_number = data[44];
    let af_facial_index = data[45];
    let tracking_status = data[46];
    let mut af_areas = Vec::with_capacity(area_count);
    for i in 0..area_count {
        let o = 48 + i * 8;
        if o + 8 > data.len() {
            break;
        }
        af_areas.push([
            be_u16(data, o),
            be_u16(data, o + 2),
            be_u16(data, o + 4),
            be_u16(data, o + 6),
        ]);
    }
    let af = af_areas.first().copied().unwrap_or([0, 0, 0, 0]);
    // Trailing fields after the AF-area table.
    let pos = 48 + area_count * 8;
    let ints = if v2 { 8 } else { 4 };
    let tail = pos + ints;
    let rotation = data.get(tail + 15).copied().unwrap_or(0);
    let movie_remaining = if data.len() >= pos + 4 {
        be_i32(data, pos)
    } else {
        0
    };
    let movie_recording = if data.len() > tail + 4 { data[tail + 4] } else { 0 };
    let countdown = if data.len() >= tail + 14 {
        be_u16(data, tail + 12)
    } else {
        0
    };
    let level_angle = if data.len() >= tail + 20 {
        be_i32(data, tail + 16)
    } else {
        0
    };
    let level_pitch = if data.len() >= tail + 24 {
        be_i32(data, tail + 20)
    } else {
        0
    };
    let level_yaw = if data.len() >= tail + 28 {
        be_i32(data, tail + 24)
    } else {
        0
    };
    let _ = (minor, focus_drive);
    let facial_recognition_number = if af_mode == 1 { af_number } else { 0 };
    Some(LvExHeader {
        header_len,
        info: LvInfo {
            jpeg,
            whole,
            display,
            af,
            focus: focus_str(focus_state),
            selected_focus_area: 0,
            af_mode,
            facial_recognition_number,
            af_facial_index,
            focus_ability,
            rotation,
            focus_drive,
            zoom_drive: 0,
            countdown,
            focus_state,
            af_areas,
            af_number,
            tracking_status,
            level_angle,
            level_pitch,
            level_yaw,
            movie_recording,
            movie_remaining,
        },
    })
}
