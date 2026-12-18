//! PTP device property descriptors, codable values and all 49 Z 6 setting labels.
//!
//! PTP device property descriptor codecs, label tables and exposed setting definitions.

use serde::{Deserialize, Serialize};

pub const STRING: u16 = 0xFFFF;
pub const ARRAY_FLAG: u16 = 0x4000;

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

    pub fn as_str(&self) -> Option<&str> {
        match self {
            PropValue::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Display text used for string-ish settings and unknown values.
    pub fn display_text(&self) -> String {
        match self {
            PropValue::Int(v) => v.to_string(),
            PropValue::Str(s) => s.clone(),
            PropValue::Array(_) => "#array".to_string(),
        }
    }
}

impl From<i64> for PropValue {
    fn from(v: i64) -> Self {
        PropValue::Int(v)
    }
}

impl From<String> for PropValue {
    fn from(v: String) -> Self {
        PropValue::Str(v)
    }
}

impl From<&str> for PropValue {
    fn from(v: &str) -> Self {
        PropValue::Str(v.to_string())
    }
}

/// One parsed `DevicePropDesc` dataset.
#[derive(Debug, Clone, PartialEq)]
pub struct PropDesc {
    pub code: u16,
    pub dtype: u16,
    pub writable: bool,
    pub current: PropValue,
    pub values: Vec<PropValue>,
}

struct Reader<'a> {
    d: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, i: 0 }
    }

    fn take_bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.i + n > self.d.len() {
            return Err("descriptor truncated".to_string());
        }
        let out = &self.d[self.i..self.i + n];
        self.i += n;
        Ok(out)
    }

    fn take_u8(&mut self) -> Result<u8, String> {
        Ok(self.take_bytes(1)?[0])
    }

    fn take_u16(&mut self) -> Result<u16, String> {
        let b = self.take_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn take_u32(&mut self) -> Result<u32, String> {
        let b = self.take_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn take_i64(&mut self, dtype: u16) -> Result<i64, String> {
        let v = match dtype {
            1 => self.take_u8()? as i8 as i64,
            2 => self.take_u8()? as i64,
            3 => self.take_u16()? as i16 as i64,
            4 => self.take_u16()? as i64,
            5 => self.take_u32()? as i32 as i64,
            6 => self.take_u32()? as i64,
            7 => {
                let b = self.take_bytes(8)?;
                i64::from_le_bytes(b.try_into().unwrap())
            }
            8 => {
                let b = self.take_bytes(8)?;
                u64::from_le_bytes(b.try_into().unwrap()) as i64
            }
            other => return Err(format!("unknown PTP data type {other}")),
        };
        Ok(v)
    }

    fn value(&mut self, dtype: u16) -> Result<PropValue, String> {
        if dtype == STRING {
            let n = self.take_u8()? as usize;
            let bytes = self.take_bytes(n * 2)?;
            return Ok(PropValue::Str(
                crate::ptpip::decode_utf16le(bytes)
                    .trim_end_matches('\0')
                    .to_string(),
            ));
        }
        if dtype & ARRAY_FLAG != 0 {
            let count = self.take_u32()? as usize;
            if count > 1_000_000 {
                return Err("array too large".to_string());
            }
            let inner = dtype & !ARRAY_FLAG;
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                items.push(self.value(inner)?);
            }
            return Ok(PropValue::Array(items));
        }
        Ok(PropValue::Int(self.take_i64(dtype)?))
    }
}

/// Parse a PTP `DevicePropDesc` dataset.
pub fn parse_desc(data: &[u8]) -> Result<PropDesc, String> {
    let mut r = Reader::new(data);
    let code = r.take_u16()?;
    let dtype = r.take_u16()?;
    let writable = r.take_u8()? != 0;
    let _factory_default = r.value(dtype)?;
    let current = r.value(dtype)?;
    let form = r.take_u8()?;
    let mut values = Vec::new();
    match form {
        1 => {
            let lo = r.value(dtype)?;
            let hi = r.value(dtype)?;
            let step = r.value(dtype)?;
            if let (Some(lo), Some(hi), Some(step)) = (lo.as_i64(), hi.as_i64(), step.as_i64()) {
                let st = step.max(1);
                if hi >= lo && (hi - lo) / st < 512 {
                    let mut v = lo;
                    while v <= hi {
                        values.push(PropValue::Int(v));
                        v += st;
                    }
                }
            }
        }
        2 => {
            let count = r.take_u16()? as usize;
            for _ in 0..count {
                values.push(r.value(dtype)?);
            }
        }
        _ => {}
    }
    Ok(PropDesc {
        code,
        dtype,
        writable,
        current,
        values,
    })
}

/// Decode a single PTP value of `dtype` from `data`.
pub fn decode(dtype: u16, data: &[u8]) -> Result<PropValue, String> {
    Reader::new(data).value(dtype)
}

/// Encode a single PTP value with `dtype` (PTP strings: length byte + UTF-16LE with NUL).
pub fn encode(dtype: u16, value: &PropValue) -> Result<Vec<u8>, String> {
    if dtype == STRING {
        let s = match value {
            PropValue::Str(s) => s.clone(),
            PropValue::Int(v) => v.to_string(),
            PropValue::Array(_) => return Err("cannot encode array as string".to_string()),
        };
        let mut units: Vec<u16> = s.encode_utf16().collect();
        units.push(0);
        if units.len() > 255 {
            return Err("string too long for PTP".to_string());
        }
        let mut out = Vec::with_capacity(1 + units.len() * 2);
        out.push(units.len() as u8);
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
        return Ok(out);
    }
    if dtype & ARRAY_FLAG != 0 {
        return Err("encoding arrays is not supported".to_string());
    }
    let v = match value {
        PropValue::Int(v) => *v,
        PropValue::Str(s) => s.parse::<i64>().map_err(|_| format!("not an integer: {s}"))?,
        PropValue::Array(_) => return Err("cannot encode array as integer".to_string()),
    };
    let mut out = Vec::new();
    match dtype {
        1 => out.push(v as i8 as u8),
        2 => out.push(v as u8),
        3 => out.extend_from_slice(&(v as i16).to_le_bytes()),
        4 => out.extend_from_slice(&(v as u16).to_le_bytes()),
        5 => out.extend_from_slice(&(v as i32).to_le_bytes()),
        6 => out.extend_from_slice(&(v as u32).to_le_bytes()),
        7 => out.extend_from_slice(&v.to_le_bytes()),
        8 => out.extend_from_slice(&(v as u64).to_le_bytes()),
        other => return Err(format!("unknown PTP data type {other}")),
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Label tables
// ---------------------------------------------------------------------------

pub const SHUTTER_DENOMS: [i64; 35] = [
    8000, 6400, 5000, 4000, 3200, 2500, 2000, 1600, 1250, 1000, 800, 640, 500, 400, 320, 250, 200, 160, 125,
    100, 80, 60, 50, 40, 30, 25, 20, 15, 13, 10, 8, 6, 5, 4, 3,
];

/// Short formatter (up to 6 significant digits) for the small ranges used by camera labels.
fn fmt_g(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let s = format!("{v}");
    if s.len() > 7 && s.contains('.') {
        // Clamp to 6 significant digits, then trim trailing zeros.
        let t = format!("{v:.6}");
        let t = t.trim_end_matches('0').trim_end_matches('.').to_string();
        return t;
    }
    s
}

pub fn shutter(v: i64) -> String {
    let u = v as u32;
    if u == 0xFFFF_FFFF {
        return "Bulb".to_string();
    }
    if u == 0xFFFF_FFFD {
        return "Time".to_string();
    }
    let seconds = v as f64 / 10000.0;
    if seconds < 0.3 {
        let mut best = SHUTTER_DENOMS[0];
        let mut best_diff = (1.0 / best as f64 - seconds).abs();
        for &d in &SHUTTER_DENOMS[1..] {
            let diff = (1.0 / d as f64 - seconds).abs();
            if diff < best_diff {
                best_diff = diff;
                best = d;
            }
        }
        return format!("1/{best}");
    }
    format!("{}\"", fmt_g(seconds))
}

/// Nikon movie shutter speed: high 16 bits numerator, low 16 bits denominator.
pub fn fraction(v: i64) -> String {
    let u = v as u32 as u64;
    let num = u >> 16;
    let den = u & 0xFFFF;
    if num == 1 && den > 1 {
        format!("{num}/{den}")
    } else {
        format!("{}\"", fmt_g(num as f64 / den.max(1) as f64))
    }
}

pub fn aperture(v: i64) -> String {
    format!("F{}", fmt_g(v as f64 / 100.0))
}

pub fn ev(v: i64) -> String {
    let s = format!("{:+.1}", v as f64 / 1000.0);
    s.replace("+0.0", "0.0")
}

const PROGRAM: &[(i64, &str)] = &[
    (1, "M"),
    (2, "P"),
    (3, "A"),
    (4, "S"),
    (0x8010, "AUTO"),
    (0x8050, "U1"),
    (0x8051, "U2"),
    (0x8052, "U3"),
];
const METERING: &[(i64, &str)] = &[(2, "Center"), (3, "Matrix"), (4, "Spot"), (0x8010, "Highlight")];
const WHITE_BALANCE: &[(i64, &str)] = &[
    (2, "AUTO"),
    (4, "Daylight"),
    (5, "Fluorescent"),
    (6, "Incandescent"),
    (7, "Flash"),
    (0x8010, "Cloudy"),
    (0x8011, "Shade"),
    (0x8012, "K"),
    (0x8013, "PRE"),
    (0x8015, "Same"),
    (0x8016, "Natural"),
];
const FOCUS_MODE: &[(i64, &str)] = &[
    (1, "MF"),
    (0x8010, "AF-S"),
    (0x8011, "AF-C"),
    (0x8012, "AF-A"),
    (0x8013, "AF-F"),
];
const RELEASE_MODE: &[(i64, &str)] = &[
    (1, "S"),
    (2, "CH"),
    (0x8010, "CL"),
    (0x8011, "Timer"),
    (0x8012, "M-up"),
    (0x8016, "Silent"),
    (0x8018, "Silent C"),
    (0x8019, "Silent C+"),
    (0x8100, "Quick"),
    (0x811E, "HS frame"),
];
const QUALITY: &[(i64, &str)] = &[
    (0, "BASIC"),
    (1, "BASIC★"),
    (2, "NORM"),
    (3, "NORM★"),
    (4, "FINE"),
    (5, "FINE★"),
    (6, "TIFF"),
    (7, "RAW"),
    (8, "RAW+B"),
    (9, "RAW+B★"),
    (10, "RAW+N"),
    (11, "RAW+N★"),
    (12, "RAW+F"),
    (13, "RAW+F★"),
];
const FLASH_MODE: &[(i64, &str)] = &[
    (2, "Off"),
    (4, "Red-eye"),
    (0x8010, "Auto"),
    (0x8011, "Auto slow"),
    (0x8012, "Rear slow"),
    (0x8013, "Red-eye slow"),
];
const COLOR_SPACE: &[(i64, &str)] = &[(0, "sRGB"), (1, "Adobe RGB")];
const FACE_DETECTION: &[(i64, &str)] = &[(0, "Off"), (1, "Face"), (2, "Face+eye"), (3, "Animal")];
const NR_HIGH_ISO: &[(i64, &str)] = &[(0, "Off"), (1, "Low"), (2, "Normal"), (3, "High")];
const MOVIE_QUALITY: &[(i64, &str)] = &[(0, "Normal"), (1, "High")];
const MOVIE_FILE_TYPE: &[(i64, &str)] = &[(0, "MOV"), (1, "MP4")];
const MOVIE_SCREEN_SIZE: &[(i64, &str)] = &[
    (0, "3840x2160 30p"),
    (1, "3840x2160 25p"),
    (2, "3840x2160 24p"),
    (3, "1920x1080 60p"),
    (4, "1920x1080 50p"),
    (5, "1920x1080 30p"),
    (6, "1920x1080 25p"),
    (7, "1920x1080 24p"),
    (8, "1280x720 60p"),
    (9, "1280x720 50p"),
    (10, "1920x1080 30p x4"),
    (11, "1920x1080 25p x4"),
    (12, "1920x1080 24p x5"),
];
pub const ISO_AUTO_MAX: [i64; 38] = [
    200, 250, 280, 320, 400, 500, 560, 640, 800, 1000, 1100, 1250, 1600, 2000, 2200, 2500, 3200, 4000, 4500,
    5000, 6400, 8000, 9000, 10000, 12800, 16000, 18000, 20000, 25600, 32000, 36000, 40000, 51200, 64000,
    80000, 102400, 128000, 204800,
];
/// D164 values 0..51 index the 0x500D shutter list from 1/5000..30"; 52 = Auto.
pub const ISO_AUTO_SHUTTER: [i64; 52] = [
    0x2, 0x3, 0x4, 0x5, 0x6, 0x8, 0xA, 0xC, 0xF, 0x14, 0x19, 0x1F, 0x28, 0x32, 0x3E, 0x50, 0x64, 0x7D, 0xA6,
    0xC8, 0xFA, 0x14D, 0x190, 0x1F4, 0x29A, 0x301, 0x3E8, 0x4E2, 0x682, 0x7D0, 0x9C4, 0xD05, 0xFA0, 0x1388,
    0x186A, 0x1E0C, 0x2710, 0x32C8, 0x3E80, 0x4E20, 0x61A8, 0x7530, 0x9C40, 0xC350, 0xEA60, 0x13880, 0x186A0,
    0x1FBD0, 0x249F0, 0x30D40, 0x3D090, 0x493E0,
];
const PICTURE_CONTROL_BUILTIN: &[(i64, &str)] = &[
    (1, "SD"),
    (2, "NL"),
    (3, "VI"),
    (4, "MC"),
    (5, "PT"),
    (6, "LS"),
    (7, "FL"),
    (8, "AUTO"),
    (9, "FL-M"),
    (10, "DT-M"),
    (11, "RT-P"),
];
const PICTURE_CONTROL_EFFECTS: [&str; 20] = [
    "Dream",
    "Morning",
    "Pop",
    "Sunday",
    "Somber",
    "Dramatic",
    "Silence",
    "Bleached",
    "Melancholic",
    "Pure",
    "Denim",
    "Toy",
    "Sepia",
    "Blue",
    "Red",
    "Pink",
    "Charcoal",
    "Graphite",
    "Binary",
    "Carbon",
];
const ACTIVE_D_LIGHTING: &[(i64, &str)] = &[(0, "AUTO"), (1, "OFF"), (2, "L"), (3, "N"), (4, "H"), (5, "H+")];
const MOVIE_ADL: &[(i64, &str)] = &[(0, "OFF"), (1, "L"), (2, "N"), (3, "H"), (4, "H+"), (5, "Same")];
const VR: &[(i64, &str)] = &[(0, "OFF"), (1, "ON"), (2, "SPORT"), (100, "Same")];
const AF_AREA: &[(i64, &str)] = &[
    (0x0002, "Dynamic"),
    (0x8010, "Single"),
    (0x8011, "Auto"),
    (0x8017, "Pinpoint"),
    (0x8018, "Wide-S"),
    (0x8019, "Wide-L"),
    (0x801E, "Wide-C1"),
    (0x801F, "Wide-C2"),
];
const MOVIE_FOCUS: &[(i64, &str)] = &[(0, "AF-S"), (1, "AF-C"), (2, "AF-F"), (4, "MF")];
const MICROPHONE: &[(i64, &str)] = &[(0, "AUTO"), (1, "High"), (2, "Med"), (3, "Low"), (4, "OFF")];
const ON_OFF: &[(i64, &str)] = &[(0, "OFF"), (1, "ON")];

fn lookup(table: &[(i64, &str)], v: i64) -> String {
    table
        .iter()
        .find(|(k, _)| *k == v)
        .map(|(_, s)| (*s).to_string())
        .unwrap_or_else(|| format!("#{v:X}"))
}

fn pick_str(value: &PropValue, table: &[(i64, &str)]) -> String {
    match value {
        PropValue::Int(v) => lookup(table, *v),
        PropValue::Str(s) => s.clone(),
        PropValue::Array(_) => "#array".to_string(),
    }
}

pub fn auto_iso_shutter(v: i64) -> String {
    if v == 52 {
        return "Auto".to_string();
    }
    if v >= 0 && (v as usize) < ISO_AUTO_SHUTTER.len() {
        return shutter(ISO_AUTO_SHUTTER[v as usize]);
    }
    format!("#{v}")
}

pub fn picture_control(v: i64, movie: bool) -> String {
    if movie && v == 100 {
        return "Same".to_string();
    }
    if let Some((_, s)) = PICTURE_CONTROL_BUILTIN.iter().find(|(k, _)| *k == v) {
        return (*s).to_string();
    }
    if (101..=120).contains(&v) {
        return PICTURE_CONTROL_EFFECTS[(v - 101) as usize].to_string();
    }
    if (201..=209).contains(&v) {
        return format!("C-{}", v - 200);
    }
    format!("#{v:X}")
}

fn iso_auto_max(v: i64) -> String {
    if v >= 0 && (v as usize) < ISO_AUTO_MAX.len() {
        ISO_AUTO_MAX[v as usize].to_string()
    } else {
        format!("#{v:X}")
    }
}

// ---------------------------------------------------------------------------
// The 49 exposed settings
// ---------------------------------------------------------------------------

/// code, key, title.
pub const SETTINGS: &[(u16, &str, &str)] = &[
    (0x500E, "mode", "Exposure mode"),
    (0x500D, "shutter", "Shutter speed"),
    (0x5007, "aperture", "Aperture"),
    (0x500F, "iso", "ISO sensitivity"),
    (0x5010, "ev", "Exposure compensation"),
    (0x500B, "metering", "Metering"),
    (0x5005, "wb", "White balance"),
    (0x500A, "focus", "Focus mode"),
    (0x5013, "release", "Release mode"),
    (0x5004, "quality", "Image quality"),
    (0x5003, "size", "Image size"),
    (0x5001, "battery", "Battery"),
    (0x500C, "flash", "Flash mode"),
    (0x501C, "af_area", "AF area mode"),
    (0xD054, "iso_auto", "Auto ISO"),
    (0xD183, "iso_auto_max", "Auto ISO maximum sensitivity"),
    (0xD164, "auto_iso_shutter", "Auto ISO minimum shutter speed"),
    (0xD17A, "low_light_af", "Low-light AF"),
    (0xD17B, "lv_preview", "Apply settings to live view"),
    (0xD0B7, "flicker", "Flicker reduction"),
    (0xD070, "nr_high_iso", "High ISO noise reduction"),
    (0xD06B, "nr_long_exp", "Long exposure noise reduction"),
    (0xD032, "color_space", "Color space"),
    (0xD09D, "face_detect", "Face/eye detection"),
    (0xD200, "picture", "Picture Control"),
    (0xD14E, "adl", "Active D-Lighting"),
    (0xD138, "vr", "Vibration reduction"),
    (0xD1F1, "remaining", "Shots remaining"),
    (0xD105, "ae_lock", "AE lock status"),
    (0xD1A6, "selector", "Photo/video selector"),
    (0xD1BC, "lv_compression", "Live view image quality"),
    // Movie settings (used while the camera's photo/video selector is on video)
    (0xD0A0, "movie_screen", "Video resolution / frame rate"),
    (0xD0AF, "movie_file_type", "Video file type"),
    (0xD0A7, "movie_quality", "Video quality"),
    (0xD0AA, "movie_wind_nr", "Wind noise reduction"),
    (0xD0AD, "movie_auto_iso", "Auto ISO (videos)"),
    (0xD0AE, "movie_auto_iso_max", "Auto ISO max (videos)"),
    (0xD23B, "movie_adl", "Active D-Lighting (videos)"),
    (0xD1A8, "m_shutter", "Shutter speed (videos)"),
    (0xD1A9, "m_aperture", "Aperture (videos)"),
    (0xD1AA, "m_iso", "ISO sensitivity (videos, mode M)"),
    (0xD1AB, "m_ev", "Exposure compensation (videos)"),
    (0xD1AF, "m_metering", "Metering (videos)"),
    (0xD23A, "m_wb", "White balance (videos)"),
    (0xD237, "m_picture", "Picture Control (videos)"),
    (0xD1F8, "m_af_area", "AF-area mode (videos)"),
    (0xD1F9, "m_vr", "Vibration reduction (videos)"),
    (0xD1FA, "m_focus", "Focus mode (videos)"),
    (0xD0A2, "m_mic", "Microphone sensitivity"),
];

pub fn setting_def(code: u16) -> Option<&'static (u16, &'static str, &'static str)> {
    SETTINGS.iter().find(|(c, _, _)| *c == code)
}

pub fn key_for_code(code: u16) -> Option<&'static str> {
    setting_def(code).map(|(_, k, _)| *k)
}

pub fn code_for_key(key: &str) -> Option<u16> {
    SETTINGS.iter().find(|(_, k, _)| *k == key).map(|(c, _, _)| *c)
}

pub fn title_for_code(code: u16) -> Option<&'static str> {
    setting_def(code).map(|(_, _, t)| *t)
}

pub fn is_setting(code: u16) -> bool {
    setting_def(code).is_some()
}

/// Human-readable label for a setting value.
pub fn label_for_code(code: u16, value: &PropValue) -> String {
    let iv = value.as_i64().unwrap_or(0);
    match code {
        0x500E => pick_str(value, PROGRAM),
        0x500D => shutter(iv),
        0x5007 | 0xD1A9 => aperture(iv),
        0x500F | 0xD1AA => value.display_text(),
        0x5010 | 0xD1AB => ev(iv),
        0x500B | 0xD1AF => pick_str(value, METERING),
        0x5005 | 0xD23A => pick_str(value, WHITE_BALANCE),
        0x500A => pick_str(value, FOCUS_MODE),
        0x5013 => pick_str(value, RELEASE_MODE),
        0x5004 => pick_str(value, QUALITY),
        0x5003 => value.display_text(),
        0x5001 => format!("{}%", value.display_text()),
        0x500C => pick_str(value, FLASH_MODE),
        0x501C | 0xD1F8 => pick_str(value, AF_AREA),
        0xD054 | 0xD17A | 0xD17B | 0xD0B7 | 0xD06B | 0xD0AA | 0xD0AD => pick_str(value, ON_OFF),
        0xD183 | 0xD0AE => iso_auto_max(iv),
        0xD164 => auto_iso_shutter(iv),
        0xD070 => pick_str(value, NR_HIGH_ISO),
        0xD032 => pick_str(value, COLOR_SPACE),
        0xD09D => pick_str(value, FACE_DETECTION),
        0xD200 => picture_control(iv, false),
        0xD237 => picture_control(iv, true),
        0xD14E => pick_str(value, ACTIVE_D_LIGHTING),
        0xD138 | 0xD1F9 => pick_str(value, VR),
        0xD1F1 | 0xD1BC => value.display_text(),
        0xD105 => pick_str(value, ON_OFF),
        0xD1A6 => {
            if iv != 0 {
                "video".to_string()
            } else {
                "photo".to_string()
            }
        }
        0xD0A0 => pick_str(value, MOVIE_SCREEN_SIZE),
        0xD0AF => pick_str(value, MOVIE_FILE_TYPE),
        0xD0A7 => pick_str(value, MOVIE_QUALITY),
        0xD23B => pick_str(value, MOVIE_ADL),
        0xD1A8 => fraction(iv),
        0xD1FA => pick_str(value, MOVIE_FOCUS),
        0xD0A2 => pick_str(value, MICROPHONE),
        _ => match value {
            PropValue::Int(v) => format!("#{v:X}"),
            other => other.display_text(),
        },
    }
}

/// One option shown in a setting picker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingOption {
    pub value: PropValue,
    pub label: String,
}

/// Setting view sent to the UI (matches `props.describe` + descriptor type).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingView {
    pub key: String,
    pub title: String,
    pub writable: bool,
    pub value: PropValue,
    pub label: String,
    pub options: Vec<SettingOption>,
    #[serde(rename = "type")]
    pub dtype: u16,
}

/// Build a setting view from a parsed descriptor. Returns `None` if the code is not exposed.
pub fn describe(desc: &PropDesc) -> Option<SettingView> {
    let (_, key, title) = setting_def(desc.code)?;
    let label = label_for_code(desc.code, &desc.current);
    let options = desc
        .values
        .iter()
        .map(|v| SettingOption {
            value: v.clone(),
            label: label_for_code(desc.code, v),
        })
        .collect();
    Some(SettingView {
        key: key.to_string(),
        title: title.to_string(),
        writable: desc.writable,
        value: desc.current.clone(),
        label,
        options,
        dtype: desc.dtype,
    })
}
