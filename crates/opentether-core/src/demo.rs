//! Simulated camera for `--demo` mode and tests (no hardware needed).
//!
//! Implements the `CameraOps` trait with PTP descriptor datasets encoded exactly like a Z 6
//! would return them, so the controller's parsing and control paths are exercised end-to-end.

use crate::camera::{CameraOps, Connector, EventSink, OpResult};
use crate::lv::{LvInfo, LV_HEADER_LEN};
use crate::props::{self, PropValue, STRING};
use crate::ptpip::{PtpError, OK};
use std::collections::HashMap;
use std::time::Duration;

pub const NOT_LIVE_VIEW: u16 = 0xA00B;

const DEMO_JPEG: &[u8] = include_bytes!("../assets/demo.jpg");

/// Fixed sample value lists for each exposed setting.
fn sample_table() -> Vec<(u16, PropValue, Vec<PropValue>, bool)> {
    let int = |v: i64| PropValue::Int(v);
    let ints = |vals: &[i64]| vals.iter().map(|v| PropValue::Int(*v)).collect::<Vec<_>>();
    let range = |a: i64, b: i64, step: i64| -> Vec<PropValue> {
        let mut v = a;
        let mut out = Vec::new();
        while v <= b {
            out.push(PropValue::Int(v));
            v += step;
        }
        out
    };
    let mut shutter = ints(&[
        1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 25, 31, 40, 50, 62, 80, 100, 125, 166, 200, 250, 333, 400, 500,
        666, 769, 1000, 1250, 1666, 2000, 2500, 3333, 4000, 5000, 6250, 7692, 10000,
    ]);
    // Allow demoing Bulb/Time start-stop from the Shutter picker.
    shutter.push(int(0xFFFF_FFFF));
    shutter.push(int(0xFFFF_FFFD));
    vec![
        (0x500E, int(3), ints(&[1, 2, 3, 4, 0x8010]), false),
        (0x500D, int(400), shutter, false),
        (
            0x5007,
            int(630),
            ints(&[
                280, 320, 350, 400, 450, 500, 560, 630, 710, 800, 900, 1000, 1100, 1300, 1400, 1600,
            ]),
            true,
        ),
        (
            0x500F,
            int(1600),
            ints(&[
                100, 125, 160, 200, 250, 320, 400, 500, 640, 800, 1000, 1250, 1600, 2000, 2500, 3200, 4000,
                5000, 6400, 8000, 10000, 12800, 16000, 20000, 25600, 32000, 40000, 51200,
            ]),
            true,
        ),
        (0x5010, int(0), range(-5000, 5000, 333), true),
        (0x500B, int(3), ints(&[2, 3, 4, 0x8010]), true),
        (
            0x5005,
            int(2),
            ints(&[2, 4, 5, 6, 7, 0x8010, 0x8011, 0x8012, 0x8013, 0x8016]),
            true,
        ),
        (0x500A, int(0x8011), ints(&[1, 0x8010, 0x8011, 0x8013]), true),
        (0x5013, int(1), ints(&[1, 2]), true),
        (0x5004, int(2), range(0, 13, 1), true),
        (
            0x5003,
            PropValue::Str("6048x4024".into()),
            vec![
                PropValue::Str("6048x4024".into()),
                PropValue::Str("4528x3016".into()),
                PropValue::Str("3024x2016".into()),
            ],
            true,
        ),
        (0x5001, int(80), vec![], false),
        (
            0xD1A8,
            int(0x1003C),
            ints(&[
                0x10000 | 8000,
                0x10000 | 4000,
                0x10000 | 2000,
                0x10000 | 1000,
                0x10000 | 500,
                0x10000 | 250,
                0x10000 | 125,
                0x10000 | 60,
                0x10000 | 30,
            ]),
            false,
        ),
        (0xD1A9, int(560), ints(&[280, 400, 560, 800, 1100, 1600]), true),
        (
            0xD1AA,
            int(100),
            ints(&[100, 200, 400, 800, 1600, 3200, 6400, 12800, 25600, 51200]),
            true,
        ),
        (0xD1AB, int(0), range(-3000, 3000, 333), true),
        (0xD1AF, int(3), ints(&[2, 3, 0x8010]), true),
        (
            0xD23A,
            int(0x8015),
            ints(&[2, 4, 5, 6, 0x8010, 0x8011, 0x8012, 0x8013, 0x8015]),
            true,
        ),
        (0xD054, int(1), ints(&[0, 1]), true),
        (
            0xD200,
            int(8),
            ints(&[
                1, 2, 3, 4, 5, 6, 7, 8, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114,
                115, 116, 117, 118, 119, 120, 201, 202, 203, 204, 205, 206, 207, 208, 209,
            ]),
            true,
        ),
        (0xD14E, int(1), ints(&[0, 1, 2, 3, 4, 5]), true),
        (0xD138, int(1), ints(&[0, 1, 2]), true),
        (0xD1F1, int(5687), vec![], false),
        (0xD1A6, int(0), ints(&[0, 1]), false),
        (0xD1BC, int(0), ints(&[0, 1, 2, 3, 4, 5]), true),
        (0xD237, int(100), ints(&[100, 1, 2, 3, 4, 5, 6, 7, 8]), true),
        (0xD1F8, int(0x8011), ints(&[0x8010, 0x8011, 0x8018, 0x8019]), true),
        (0xD1F9, int(100), ints(&[0, 1, 2, 100]), true),
        (0xD1FA, int(2), ints(&[0, 1, 2, 4]), true),
        (0xD0A2, int(0), ints(&[0, 1, 2, 3, 4]), true),
        (0x500C, int(0x8010), ints(&[2, 4, 0x8010, 0x8012]), true),
        (
            0x501C,
            int(0x8011),
            ints(&[2, 0x8010, 0x8011, 0x8018, 0x8019]),
            true,
        ),
        (0xD183, int(32), range(0, 37, 1), true),
        (0xD164, int(52), range(0, 52, 1), true),
        (0xD17A, int(0), ints(&[0, 1]), true),
        (0xD17B, int(1), ints(&[0, 1]), true),
        (0xD0B7, int(0), ints(&[0, 1]), true),
        (0xD070, int(2), ints(&[0, 1, 2, 3]), true),
        (0xD06B, int(0), ints(&[0, 1]), true),
        (0xD032, int(0), ints(&[0, 1]), true),
        (0xD09D, int(2), ints(&[0, 1, 2, 3]), true),
        (0xD0A0, int(5), range(0, 12, 1), true),
        (0xD0AF, int(0), ints(&[0, 1]), true),
        (0xD0A7, int(1), ints(&[0, 1]), true),
        (0xD0AA, int(0), ints(&[0, 1]), true),
        (0xD0AD, int(1), ints(&[0, 1]), true),
        (0xD0AE, int(32), range(0, 37, 1), true),
        (0xD23B, int(0), ints(&[0, 1, 2, 3, 4, 5]), true),
        (0xD105, int(0), ints(&[0, 1]), false),
        // Hidden helper properties used by the movie recording logic.
        (0xD1F0, int(0), ints(&[0, 1]), true),
        (0xD0A4, int(0), vec![], false),
    ]
}

fn encode_desc(code: u16, dtype: u16, writable: bool, current: &PropValue, values: &[PropValue]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&code.to_le_bytes());
    out.extend_from_slice(&dtype.to_le_bytes());
    out.push(writable as u8);
    if let Ok(v) = props::encode(dtype, current) {
        out.extend_from_slice(&v); // factory default
    }
    if let Ok(v) = props::encode(dtype, current) {
        out.extend_from_slice(&v); // current
    }
    if values.is_empty() {
        out.push(3); // no form
    } else {
        out.push(2); // enumeration
        out.extend_from_slice(&(values.len() as u16).to_le_bytes());
        for v in values {
            if let Ok(b) = props::encode(dtype, v) {
                out.extend_from_slice(&b);
            }
        }
    }
    out
}

fn be16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_be_bytes());
}

/// Simulated Z 6 camera.
pub struct DemoCam {
    entries: HashMap<u16, (u16, bool, PropValue, Vec<PropValue>)>,
    lv_on: bool,
    af_cx: u16,
    af_cy: u16,
    frame_counter: u64,
}

impl DemoCam {
    pub fn new() -> Self {
        let mut entries = HashMap::new();
        for (code, current, values, writable) in sample_table() {
            let dtype = if matches!(current, PropValue::Str(_)) {
                STRING
            } else {
                6
            };
            entries.insert(code, (dtype, writable, current, values));
        }
        Self {
            entries,
            lv_on: false,
            af_cx: 3024,
            af_cy: 2012,
            frame_counter: 0,
        }
    }

    fn current(&self, code: u16) -> PropValue {
        if code == 0xD0A4 {
            let app = self.entries.get(&0xD1F0).and_then(|e| e.2.as_i64()).unwrap_or(0);
            return PropValue::Int(if app == 1 { 0 } else { 0x4000 });
        }
        self.entries
            .get(&code)
            .map(|e| e.2.clone())
            .unwrap_or(PropValue::Int(0))
    }

    fn header(&self) -> Vec<u8> {
        let mut h = vec![0u8; LV_HEADER_LEN];
        h[0..4].copy_from_slice(&0x0100_0000u32.to_be_bytes());
        h[4..8].copy_from_slice(&(DEMO_JPEG.len() as u32).to_be_bytes());
        be16(&mut h, 8, 640);
        be16(&mut h, 10, 424);
        be16(&mut h, 12, 6048);
        be16(&mut h, 14, 4024);
        be16(&mut h, 16, 640);
        be16(&mut h, 18, 424);
        be16(&mut h, 20, 320);
        be16(&mut h, 22, 212);
        be16(&mut h, 24, 300);
        be16(&mut h, 26, 200);
        be16(&mut h, 28, self.af_cx);
        be16(&mut h, 30, self.af_cy);
        h[37] = 0; // rotation
        h[38] = 0; // focus drive
        h[39] = 0; // zoom drive
        be16(&mut h, 46, 0);
        h[48] = 2; // focus state: match
        be16(&mut h, 72, 300);
        be16(&mut h, 74, 200);
        be16(&mut h, 76, self.af_cx);
        be16(&mut h, 78, self.af_cy);
        h
    }

    fn storage_info(&self) -> Vec<u8> {
        let mut d = Vec::new();
        d.extend_from_slice(&4u16.to_le_bytes());
        d.extend_from_slice(&3u16.to_le_bytes());
        d.extend_from_slice(&2u16.to_le_bytes());
        d.extend_from_slice(&512_000_000_000u64.to_le_bytes());
        d.extend_from_slice(&420_000_000_000u64.to_le_bytes());
        d.extend_from_slice(&5683u32.to_le_bytes());
        d.push(0u8); // Z 6 padding byte
        let label = "NIKON Z 6 (demo)  [Slot 1]";
        let mut units: Vec<u16> = label.encode_utf16().collect();
        units.push(0);
        d.push(units.len() as u8);
        for u in units {
            d.extend_from_slice(&u.to_le_bytes());
        }
        d
    }
}

impl Default for DemoCam {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraOps for DemoCam {
    fn op(
        &mut self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
        _timeout: Option<Duration>,
    ) -> Result<OpResult, PtpError> {
        let ok = |data: Vec<u8>, params: Vec<u32>| Ok(OpResult { rc: OK, data, params });
        match code {
            0x1001 | 0x1002 | 0x1003 => ok(Vec::new(), Vec::new()),
            0x90C7 => ok(Vec::new(), Vec::new()),
            0x1004 => {
                let mut d = Vec::new();
                d.extend_from_slice(&1u32.to_le_bytes());
                d.extend_from_slice(&0x10001u32.to_le_bytes());
                ok(d, Vec::new())
            }
            0x1005 => ok(self.storage_info(), Vec::new()),
            0x1006 => ok(Vec::new(), vec![4314]),
            0x1014 => {
                let c = params.first().copied().unwrap_or(0) as u16;
                if let Some((dtype, writable, _, values)) = self.entries.get(&c) {
                    let cur = self.current(c);
                    let data = encode_desc(c, *dtype, *writable, &cur, values);
                    ok(data, Vec::new())
                } else {
                    Ok(OpResult {
                        rc: 0x2006,
                        data: Vec::new(),
                        params: Vec::new(),
                    })
                }
            }
            0x1015 => {
                let c = params.first().copied().unwrap_or(0) as u16;
                let dtype = self.entries.get(&c).map(|e| e.0).unwrap_or(6);
                let cur = self.current(c);
                match props::encode(dtype, &cur) {
                    Ok(data) => ok(data, Vec::new()),
                    Err(_) => Ok(OpResult {
                        rc: 0x2006,
                        data: Vec::new(),
                        params: Vec::new(),
                    }),
                }
            }
            0x1016 => {
                let c = params.first().copied().unwrap_or(0) as u16;
                if let Some((dtype, writable, _, _)) = self.entries.get(&c).cloned() {
                    if !writable {
                        return Ok(OpResult {
                            rc: 0x200F,
                            data: Vec::new(),
                            params: Vec::new(),
                        });
                    }
                    if let Some(data) = data_out {
                        if let Ok(val) = props::decode(dtype, data) {
                            if let Some(e) = self.entries.get_mut(&c) {
                                e.2 = val;
                            }
                        }
                    }
                }
                ok(Vec::new(), Vec::new())
            }
            0x9201 => {
                self.lv_on = true;
                ok(Vec::new(), Vec::new())
            }
            0x9202 => {
                self.lv_on = false;
                ok(Vec::new(), Vec::new())
            }
            0x9203 => {
                if !self.lv_on {
                    return Ok(OpResult {
                        rc: NOT_LIVE_VIEW,
                        data: Vec::new(),
                        params: Vec::new(),
                    });
                }
                self.frame_counter += 1;
                let mut data = self.header();
                data.extend_from_slice(DEMO_JPEG);
                ok(data, Vec::new())
            }
            0x90C8 => Ok(OpResult {
                rc: OK,
                data: Vec::new(),
                params: Vec::new(),
            }),
            0x90C1 | 0x9206 | 0x9204 | 0x9207 | 0x920A | 0x920B | 0x920C => ok(Vec::new(), Vec::new()),
            0x9205 => {
                if params.len() >= 2 {
                    self.af_cx = params[0].min(u16::MAX as u32) as u16;
                    self.af_cy = params[1].min(u16::MAX as u32) as u16;
                }
                ok(Vec::new(), Vec::new())
            }
            0x9426 => {
                if let Some(on) = params.first().copied() {
                    if let Some(e) = self.entries.get_mut(&0xD105) {
                        e.2 = PropValue::Int(if on != 0 { 1 } else { 0 });
                    }
                }
                ok(Vec::new(), Vec::new())
            }
            0x101B | 0x9431 | 0x9010 | 0x1008 => ok(Vec::new(), Vec::new()),
            _ => ok(Vec::new(), Vec::new()),
        }
    }

    fn alive(&self) -> bool {
        true
    }

    fn close(&mut self) {}

    fn camera_name(&self) -> String {
        "Z 6 (demo)".to_string()
    }

    fn camera_guid(&self) -> [u8; 16] {
        [
            0x04, 0xB0, 0x04, 0x43, 0, 0, 0x10, 0x01, 0x80, 0x01, 0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x01,
        ]
    }
}

/// Connector that hands out simulated cameras (demo mode).
pub struct DemoConnector;

impl DemoConnector {
    pub fn new() -> Self {
        Self
    }
}

impl Default for DemoConnector {
    fn default() -> Self {
        Self
    }
}

impl Connector for DemoConnector {
    fn hello(&self, _host: &str, _guid: &[u8], _name: &str) -> Result<(), PtpError> {
        Ok(())
    }

    fn connect(
        &self,
        _host: &str,
        _guid: &[u8],
        _name: &str,
        _on_event: EventSink,
    ) -> Result<Box<dyn CameraOps>, PtpError> {
        Ok(Box::new(DemoCam::new()))
    }

    fn pair(&self, _host: &str, _guid: &[u8], _name: &str) -> Result<String, PtpError> {
        Ok("Z 6 (demo)".to_string())
    }
}

/// Helper for building a live-view header in tests.
pub fn make_lv_header(info: &LvInfo) -> Vec<u8> {
    let mut h = vec![0u8; LV_HEADER_LEN];
    be16(&mut h, 8, info.jpeg[0]);
    be16(&mut h, 10, info.jpeg[1]);
    be16(&mut h, 12, info.whole[0]);
    be16(&mut h, 14, info.whole[1]);
    be16(&mut h, 16, info.display[0]);
    be16(&mut h, 18, info.display[1]);
    be16(&mut h, 20, info.display[2]);
    be16(&mut h, 22, info.display[3]);
    be16(&mut h, 24, info.af[0]);
    be16(&mut h, 26, info.af[1]);
    be16(&mut h, 28, info.af[2]);
    be16(&mut h, 30, info.af[3]);
    h[37] = info.rotation;
    h[38] = info.focus_drive;
    h[39] = info.zoom_drive;
    be16(&mut h, 46, info.countdown);
    h[48] = info.focus_state;
    h
}
