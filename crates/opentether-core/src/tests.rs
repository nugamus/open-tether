//! Offline regression tests plus transport and demo integration tests.

use crate::camera::{CameraOps, EventSink, OpResult, PtpipCamera};
use crate::config::Config;
use crate::controller::test_support as ts;
use crate::controller::*;
use crate::demo::make_lv_header;
use crate::discovery;
use crate::lv::{parse_lv_header, LvInfo};
use crate::props::{self, PropValue, STRING};
use crate::ptpip::{
    self, PtpError, DATA, END_DATA, EVENT, INIT_CMD_ACK, INIT_CMD_REQ, INIT_EVT_ACK, INIT_EVT_REQ, INIT_FAIL,
    OK, OP_REQ, OP_RESP, PROBE_REQ, PROBE_RESP, START_DATA,
};
use std::collections::{HashMap, VecDeque};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

type Handler = Box<dyn FnMut(&[u32], Option<&[u8]>) -> OpResult + Send>;

struct FakeState {
    calls: Vec<(u16, Vec<u32>, Option<Vec<u8>>)>,
    ready_rc: u16,
    ready_seq: VecDeque<u16>,
    shutter: i64,
    ops: HashMap<u16, Handler>,
}

struct FakeCam {
    state: Arc<Mutex<FakeState>>,
}

impl FakeCam {
    fn new(state: Arc<Mutex<FakeState>>) -> Self {
        Self { state }
    }
}

impl CameraOps for FakeCam {
    fn op(
        &mut self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
        _timeout: Option<Duration>,
    ) -> Result<OpResult, PtpError> {
        let mut st = self.state.lock().unwrap();
        st.calls
            .push((code, params.to_vec(), data_out.map(|d| d.to_vec())));
        if let Some(handler) = st.ops.get_mut(&code) {
            let r = handler(params, data_out);
            return Ok(r);
        }
        if code == GET_PROP_VALUE {
            let data = props::encode(6, &PropValue::Int(st.shutter)).unwrap();
            return Ok(OpResult {
                rc: OK,
                data,
                params: Vec::new(),
            });
        }
        if code == DEVICE_READY {
            if let Some(rc) = st.ready_seq.pop_front() {
                return Ok(OpResult {
                    rc,
                    data: Vec::new(),
                    params: Vec::new(),
                });
            }
            return Ok(OpResult {
                rc: st.ready_rc,
                data: Vec::new(),
                params: Vec::new(),
            });
        }
        Ok(OpResult::ok())
    }

    fn alive(&self) -> bool {
        true
    }

    fn close(&mut self) {}

    fn camera_name(&self) -> String {
        "Z 6 (fake)".to_string()
    }

    fn camera_guid(&self) -> [u8; 16] {
        [0u8; 16]
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("opentether-test-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn base_cfg(folder: &str) -> Config {
    Config {
        destination: "both".to_string(),
        send_jpeg_only: true,
        auto_connect: false,
        folder: folder.to_string(),
        camera_host: Some("192.0.2.60".to_string()),
        camera_name: Some("Z 6".to_string()),
        ..Default::default()
    }
}

fn new_fake() -> Arc<Mutex<FakeState>> {
    Arc::new(Mutex::new(FakeState {
        calls: Vec::new(),
        ready_rc: OK,
        ready_seq: VecDeque::new(),
        shutter: 400,
        ops: HashMap::new(),
    }))
}

fn make_controller_with(state: Arc<Mutex<FakeState>>) -> Arc<Controller> {
    let dir = temp_dir("ctl");
    let cfg = base_cfg(&dir.to_string_lossy());
    ts::make(cfg, Box::new(FakeCam::new(state)))
}

fn make_controller() -> (Arc<Controller>, Arc<Mutex<FakeState>>) {
    let state = new_fake();
    let ctl = make_controller_with(state.clone());
    (ctl, state)
}

fn desc(dtype: u16, current: &PropValue, values: &[PropValue], writable: bool) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0x500Fu16.to_le_bytes());
    out.extend_from_slice(&dtype.to_le_bytes());
    out.push(writable as u8);
    out.extend_from_slice(&props::encode(dtype, current).unwrap());
    out.extend_from_slice(&props::encode(dtype, current).unwrap());
    if values.is_empty() {
        out.push(3);
    } else {
        out.push(2);
        out.extend_from_slice(&(values.len() as u16).to_le_bytes());
        for v in values {
            out.extend_from_slice(&props::encode(dtype, v).unwrap());
        }
    }
    out
}

fn call_codes(state: &Arc<Mutex<FakeState>>) -> Vec<u16> {
    state.lock().unwrap().calls.iter().map(|c| c.0).collect()
}

fn last_call(state: &Arc<Mutex<FakeState>>, code: u16) -> (Vec<u32>, Option<Vec<u8>>) {
    let st = state.lock().unwrap();
    let (_, p, d) = st
        .calls
        .iter()
        .rev()
        .find(|c| c.0 == code)
        .expect("call not found");
    (p.clone(), d.clone())
}

// ---------------------------------------------------------------------------
// Property codecs & labels
// ---------------------------------------------------------------------------

#[test]
fn test_enum_and_string_descriptors() {
    let data = desc(
        6,
        &PropValue::Int(1600),
        &[PropValue::Int(100), PropValue::Int(1600), PropValue::Int(3200)],
        true,
    );
    let d = props::parse_desc(&data).unwrap();
    assert_eq!((d.code, d.dtype, d.writable), (0x500F, 6, true));
    assert_eq!(d.current, PropValue::Int(1600));
    assert_eq!(
        d.values,
        vec![PropValue::Int(100), PropValue::Int(1600), PropValue::Int(3200)]
    );
    let enc = props::encode(6, &PropValue::Int(3200)).unwrap();
    assert_eq!(props::decode(6, &enc).unwrap(), PropValue::Int(3200));

    let data = desc(
        STRING,
        &PropValue::Str("6048x4024".into()),
        &[
            PropValue::Str("6048x4024".into()),
            PropValue::Str("3024x2016".into()),
        ],
        true,
    );
    let s = props::parse_desc(&data).unwrap();
    assert_eq!(s.current, PropValue::Str("6048x4024".into()));
    let enc = props::encode(STRING, &PropValue::Str("3024x2016".into())).unwrap();
    assert_eq!(
        props::decode(STRING, &enc).unwrap(),
        PropValue::Str("3024x2016".into())
    );
}

#[test]
fn test_range_descriptor() {
    // form 1: lo, hi, step
    let mut data = Vec::new();
    data.extend_from_slice(&0x5010u16.to_le_bytes());
    data.extend_from_slice(&5u16.to_le_bytes()); // i32
    data.push(1);
    data.extend_from_slice(&0i32.to_le_bytes()); // default
    data.extend_from_slice(&0i32.to_le_bytes()); // current
    data.push(1);
    data.extend_from_slice(&(-1000i32).to_le_bytes());
    data.extend_from_slice(&1000i32.to_le_bytes());
    data.extend_from_slice(&500i32.to_le_bytes());
    let d = props::parse_desc(&data).unwrap();
    assert_eq!(
        d.values,
        vec![
            PropValue::Int(-1000),
            PropValue::Int(-500),
            PropValue::Int(0),
            PropValue::Int(500),
            PropValue::Int(1000)
        ]
    );
}

#[test]
fn test_labels() {
    assert_eq!(props::shutter(0xFFFF_FFFF), "Bulb");
    assert_eq!(props::shutter(0xFFFF_FFFD), "Time");
    assert_eq!(props::shutter(400), "1/25");
    assert_eq!(props::aperture(630), "F6.3");
    assert_eq!(props::ev(-333), "-0.3");
    assert_eq!(props::auto_iso_shutter(52), "Auto");
    assert_eq!(props::auto_iso_shutter(6), "1/1000");
    assert_eq!(props::ISO_AUTO_MAX[32], 51200);
    assert_eq!(props::ISO_AUTO_MAX.len(), 38);
    assert_eq!(props::fraction(0x1_003C), "1/60");
    assert_eq!(props::label_for_code(0x5013, &PropValue::Int(2)), "CH");
    assert_eq!(props::label_for_code(0x5013, &PropValue::Int(0x8010)), "CL");
    assert_eq!(props::label_for_code(0x5013, &PropValue::Int(0x8011)), "Timer");
    assert_eq!(
        props::label_for_code(0x5013, &PropValue::Int(0x8019)),
        "Silent C+"
    );
    assert_eq!(props::label_for_code(0x5004, &PropValue::Int(1)), "BASIC★");
    assert_eq!(props::label_for_code(0x5004, &PropValue::Int(13)), "RAW+F★");
    assert_eq!(props::label_for_code(0x501C, &PropValue::Int(0x8011)), "Auto");
    assert_eq!(props::label_for_code(0x501C, &PropValue::Int(0x8018)), "Wide-S");
    assert_eq!(props::label_for_code(0x501C, &PropValue::Int(0x0002)), "Dynamic");
    assert_eq!(props::label_for_code(0xD200, &PropValue::Int(101)), "Dream");
    assert_eq!(props::label_for_code(0xD200, &PropValue::Int(201)), "C-1");
    assert_eq!(props::label_for_code(0xD237, &PropValue::Int(100)), "Same");
    assert_eq!(props::label_for_code(0xD164, &PropValue::Int(52)), "Auto");
    assert_eq!(
        props::label_for_code(0xD0A0, &PropValue::Int(12)),
        "1920x1080 24p x5"
    );
    assert_eq!(props::label_for_code(0xD1A6, &PropValue::Int(1)), "video");
    assert_eq!(props::label_for_code(0x5001, &PropValue::Int(80)), "80%");
    assert_eq!(props::SETTINGS.len(), 49);
    for (code, key, _) in props::SETTINGS {
        assert_eq!(props::key_for_code(*code), Some(*key));
        assert_eq!(props::code_for_key(key), Some(*code));
    }
}

#[test]
fn test_parse_storage_info() {
    let label = "NIKON Z 6  [Slot 1]";
    let mut data = Vec::new();
    data.extend_from_slice(&4u16.to_le_bytes());
    data.extend_from_slice(&3u16.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&512_000_000_000u64.to_le_bytes());
    data.extend_from_slice(&420_000_000_000u64.to_le_bytes());
    data.extend_from_slice(&5680u32.to_le_bytes());
    data.push(0); // Z 6 padding byte
    let mut units: Vec<u16> = label.encode_utf16().collect();
    units.push(0);
    data.push(units.len() as u8);
    for u in units {
        data.extend_from_slice(&u.to_le_bytes());
    }
    let info = crate::storage::parse_storage_info(&data).unwrap();
    assert_eq!(
        (info.capacity, info.free_bytes, info.free_images),
        (512_000_000_000, 420_000_000_000, 5680)
    );
    assert_eq!(info.label, label);
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

fn dns_name(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for part in s.split('.') {
        out.push(part.len() as u8);
        out.extend_from_slice(part.as_bytes());
    }
    out.push(0);
    out
}

#[test]
fn test_parse_pairing_txt() {
    let mut txt = Vec::new();
    for kv in [
        "guid=04b00443-0000-1001-8001-123456789abc",
        "vid=A",
        "pid=443",
        "apps=PAIR",
    ] {
        txt.push(kv.len() as u8);
        txt.extend_from_slice(kv.as_bytes());
    }
    let mut rr = dns_name("Z_6_6060658._ptp._tcp.local");
    rr.extend_from_slice(&16u16.to_be_bytes()); // TXT
    rr.extend_from_slice(&1u16.to_be_bytes()); // IN
    rr.extend_from_slice(&0u32.to_be_bytes()); // TTL
    rr.extend_from_slice(&(txt.len() as u16).to_be_bytes());
    rr.extend_from_slice(&txt);
    let mut pkt = Vec::new();
    for v in [0u16, 0, 0, 1, 0, 0] {
        pkt.extend_from_slice(&v.to_be_bytes());
    }
    pkt.extend_from_slice(&rr);
    let found = discovery::parse_response(&pkt, "192.0.2.60");
    let cam = found.values().next().unwrap();
    assert_eq!(cam.name, "Z 6");
    assert_eq!(cam.host, "192.0.2.60");
    assert_eq!(cam.apps.as_deref(), Some("PAIR"));
    assert_eq!(cam.pid.as_deref(), Some("443"));
    assert_eq!(cam.guid.as_deref(), Some("04b00443-0000-1001-8001-123456789abc"));
}

#[test]
fn test_mdns_query_packet() {
    let q = discovery::query_packet();
    assert_eq!(&q[0..12], &[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    assert!(q.windows(4).any(|w| w == [0, 12, 0x80, 0x01]));
    assert!(q.windows(4).any(|w| w == b"_ptp".as_slice()));
    assert!(q.windows(4).any(|w| w == b"_tcp".as_slice()));
    assert!(q.windows(5).any(|w| w == b"local".as_slice()));
}

// ---------------------------------------------------------------------------
// Queue & events
// ---------------------------------------------------------------------------

#[test]
fn test_dedupe_and_jpeg_only() {
    let (c, _) = make_controller();
    ts::on_event(&c, OBJECT_ADDED, &[0x0919_08F3]);
    ts::on_event(&c, OBJECT_ADDED, &[0x0919_08F3]); // same handle on both event channels
    assert_eq!(ts::queued(&c), 1);
    ts::on_event(&c, OBJECT_ADDED, &[0x2919_08F3]); // JPEG half of RAW+JPEG; JPEG-only queue skips it
    assert_eq!(ts::queued(&c), 1);
    ts::on_event(&c, OBJECT_ADDED, &[0x0919_08F4]);
    assert_eq!(ts::queued(&c), 2);
}

#[test]
fn test_send_both_queues_both_halves() {
    let (c, _) = make_controller();
    ts::set_cfg(&c, |cfg| cfg.send_jpeg_only = false);
    ts::on_event(&c, OBJECT_ADDED, &[0x0919_08F3]);
    ts::on_event(&c, OBJECT_ADDED, &[0x2919_08F3]);
    assert_eq!(ts::queued(&c), 2);
}

#[test]
fn test_remote_shot_objects_are_ignored() {
    let (c, _) = make_controller();
    ts::set_remote_until(&c, crate::controller::now_secs() + 10.0);
    ts::on_event(&c, OBJECT_ADDED, &[0x0919_08F3]);
    assert_eq!(ts::queued(&c), 0);
    ts::set_remote_until(&c, 0.0);
    ts::on_event(&c, OBJECT_ADDED, &[0x0919_08F4]);
    assert_eq!(ts::queued(&c), 1);
}

#[test]
fn test_events_update_state() {
    let (c, _) = make_controller();
    ts::on_event(&c, MOVIE_STARTED, &[0]);
    assert!(ts::recording(&c));
    ts::on_event(&c, MOVIE_INTERRUPTED, &[2, 0]);
    assert!(!ts::recording(&c));
    ts::insert_setting(&c, "remaining", PropValue::Int(100), 6);
    ts::on_event(&c, STORE_INFO_CHANGED, &[0]);
    assert!(ts::stale_props(&c).contains(&0xD1F1));
    ts::on_event(&c, PROP_CHANGED, &[0x500F]);
    assert!(ts::stale_props(&c).contains(&0x500F));
    ts::on_event(&c, 0xC108, &[]);
    assert!(!ts::recording(&c));
}

// ---------------------------------------------------------------------------
// Transfers
// ---------------------------------------------------------------------------

#[test]
fn test_next_transfer_and_partial_object() {
    let (c, state) = make_controller();
    let folder = temp_dir("xfer");
    ts::set_cfg(&c, |cfg| cfg.folder = folder.to_string_lossy().into_owned());
    let path = "DCIM/100NCZ_6/Z61_2291.JPG";
    let mut units: Vec<u16> = path.encode_utf16().collect();
    units.push(0);
    let mut record = vec![1u8];
    record.extend_from_slice(&0x2919_08F3u32.to_le_bytes());
    record.push(units.len() as u8);
    for u in units {
        record.extend_from_slice(&u.to_le_bytes());
    }
    record.extend_from_slice(&10u32.to_le_bytes());
    let chunks = [b"01234".to_vec(), b"56789".to_vec()];
    {
        let mut st = state.lock().unwrap();
        let rec = record.clone();
        st.ops.insert(
            NEXT_TRANSFER,
            Box::new(move |_p, _d| OpResult {
                rc: OK,
                data: rec.clone(),
                params: vec![],
            }),
        );
        st.ops.insert(GET_OBJECT_INFO, Box::new(|_p, _d| OpResult::ok()));
        st.ops.insert(
            GET_PARTIAL_OBJECT,
            Box::new(move |p, _d| {
                let done = p[1];
                let idx = (done / 5) as usize;
                OpResult {
                    rc: OK,
                    data: chunks[idx].clone(),
                    params: vec![],
                }
            }),
        );
    }
    ts::set_queued(&c, 1);
    ts::transfer_step(&c); // NEXT_TRANSFER + first chunk
    assert!(ts::transfer_set(&c));
    ts::transfer_step(&c); // second chunk completes the file
    assert!(!ts::transfer_set(&c));
    assert_eq!(std::fs::read(folder.join("Z61_2291.JPG")).unwrap(), b"0123456789");
    assert_eq!(ts::recent(&c)[0].name, "Z61_2291.JPG");
    assert_eq!(ts::recent(&c)[0].size, 10);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn test_save_collision_suffix() {
    let (c, state) = make_controller();
    let folder = temp_dir("collide");
    ts::set_cfg(&c, |cfg| cfg.folder = folder.to_string_lossy().into_owned());
    std::fs::write(folder.join("DSC_0001.JPG"), b"old").unwrap();
    // Drive a 1-byte transfer so transfer_step -> save_file hits the collision path.
    let mut units: Vec<u16> = "DSC_0001.JPG".encode_utf16().collect();
    units.push(0);
    let mut record = vec![1u8];
    record.extend_from_slice(&0x1234_5678u32.to_le_bytes());
    record.push(units.len() as u8);
    for u in units {
        record.extend_from_slice(&u.to_le_bytes());
    }
    record.extend_from_slice(&1u32.to_le_bytes());
    {
        let mut st = state.lock().unwrap();
        let rec = record.clone();
        st.ops.insert(
            NEXT_TRANSFER,
            Box::new(move |_p, _d| OpResult {
                rc: OK,
                data: rec.clone(),
                params: vec![],
            }),
        );
        st.ops.insert(GET_OBJECT_INFO, Box::new(|_p, _d| OpResult::ok()));
        st.ops.insert(
            GET_PARTIAL_OBJECT,
            Box::new(|_p, _d| OpResult {
                rc: OK,
                data: b"x".to_vec(),
                params: vec![],
            }),
        );
    }
    ts::set_queued(&c, 1);
    ts::transfer_step(&c);
    ts::transfer_step(&c);
    assert_eq!(std::fs::read(folder.join("DSC_0001_1.JPG")).unwrap(), b"x");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn test_partial_object_ex_fallback() {
    let (c, state) = make_controller();
    let ex_calls: Arc<Mutex<Vec<Vec<u32>>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let mut st = state.lock().unwrap();
        st.ops.insert(
            GET_PARTIAL_OBJECT,
            Box::new(|_p, _d| OpResult {
                rc: 0x200F,
                data: vec![],
                params: vec![],
            }),
        );
        let calls = ex_calls.clone();
        st.ops.insert(
            GET_PARTIAL_OBJECT_EX,
            Box::new(move |p, _d| {
                calls.lock().unwrap().push(p.to_vec());
                OpResult {
                    rc: OK,
                    data: b"abc".to_vec(),
                    params: vec![],
                }
            }),
        );
    }
    assert_eq!(
        ts::get_partial_object(&c, 0x2919_0909, 0, 3),
        (OK, b"abc".to_vec())
    );
    assert_eq!(
        ex_calls.lock().unwrap().last().unwrap(),
        &vec![0x2919_0909, 0, 0, 3, 0]
    );
    // >4 GiB offset goes straight to the 64-bit variant
    ts::get_partial_object(&c, 7, 0x1_0000_0000, 16);
    assert_eq!(ex_calls.lock().unwrap().last().unwrap(), &vec![7, 0, 1, 16, 0]);
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

#[test]
fn test_parse_live_view_header() {
    let mut hdr = vec![0u8; 384];
    hdr[4..8].copy_from_slice(&12345u32.to_be_bytes());
    let fields: [u16; 12] = [640, 424, 6048, 4024, 640, 424, 320, 212, 300, 200, 3024, 2012];
    for (i, v) in fields.iter().enumerate() {
        hdr[8 + i * 2..10 + i * 2].copy_from_slice(&v.to_be_bytes());
    }
    hdr[37] = 2;
    hdr[38] = 1;
    hdr[39] = 0;
    hdr[46..48].copy_from_slice(&7u16.to_be_bytes());
    hdr[48] = 2;
    hdr[72..74].copy_from_slice(&300u16.to_be_bytes());
    hdr[74..76].copy_from_slice(&100u16.to_be_bytes());
    hdr[76..78].copy_from_slice(&200u16.to_be_bytes());
    hdr[78..80].copy_from_slice(&0u16.to_be_bytes());
    let info = parse_lv_header(&hdr).unwrap();
    assert_eq!(info.jpeg, [640, 424]);
    assert_eq!(info.whole, [6048, 4024]);
    assert_eq!(info.af, [300, 200, 3024, 2012]);
    assert_eq!(info.focus, "match");
    assert_eq!(info.rotation, 2);
    assert_eq!(info.focus_drive, 1);
    assert_eq!(info.countdown, 7);
    assert_eq!(info.af_areas.len(), 35);
    assert_eq!(info.af_areas[0], [300, 100, 200, 0]);
    assert!(parse_lv_header(b"short").is_none());
    // round-trip through helper
    let round = make_lv_header(&info);
    assert_eq!(parse_lv_header(&round).unwrap().af, info.af);
    // 49-byte header still parses (no AF-area table)
    assert!(parse_lv_header(&hdr[..49]).is_some());
}

#[test]
fn test_parse_lv_header_ex() {
    let mut h = vec![0u8; 512];
    h[0..2].copy_from_slice(&1u16.to_be_bytes());
    h[2..4].copy_from_slice(&0u16.to_be_bytes());
    h[8..10].copy_from_slice(&512u16.to_be_bytes());
    h[12..16].copy_from_slice(&1234u32.to_be_bytes());
    for (i, v) in [6048u16, 4024, 6048, 4024, 3024, 2012, 640, 424]
        .iter()
        .enumerate()
    {
        let o = 16 + i * 2;
        h[o..o + 2].copy_from_slice(&v.to_be_bytes());
    }
    h[40] = 1; // focus ability
    h[41] = 1; // focus drive
    h[42] = 2; // focus match
    h[43] = 2; // auto-area AF mode
    h[44] = 2; // two detection boxes
    h[45] = 1; // facial index
    h[46] = 2; // tracking
    for (i, a) in [(532u16, 354u16, 3568u16, 1334u16), (100, 80, 1000, 1000)]
        .iter()
        .enumerate()
    {
        let o = 48 + i * 8;
        for (j, v) in [a.0, a.1, a.2, a.3].iter().enumerate() {
            h[o + j * 2..o + j * 2 + 2].copy_from_slice(&v.to_be_bytes());
        }
    }
    h[403] = 1; // rotation: CCW
    let ex = crate::lv::parse_lv_header_ex(&h).unwrap();
    assert_eq!(ex.header_len, 512);
    let info = ex.info;
    assert_eq!(info.whole, [6048, 4024]);
    assert_eq!(info.jpeg, [640, 424]);
    assert_eq!(info.focus, "match");
    assert_eq!(info.af_mode, 2);
    assert_eq!(info.af_number, 2);
    assert_eq!(info.af_facial_index, 1);
    assert_eq!(info.tracking_status, 2);
    assert_eq!(info.rotation, 1);
    assert_eq!(info.af_areas.len(), 42);
    assert_eq!(info.af, [532, 354, 3568, 1334]);
    assert_eq!(info.af_areas[1], [100, 80, 1000, 1000]);
    assert!(info.focus_ability);
    // v2 => 1024-byte header with 96 areas
    let mut h2 = vec![0u8; 1024];
    h2[0..2].copy_from_slice(&2u16.to_be_bytes());
    h2[16..18].copy_from_slice(&6048u16.to_be_bytes());
    h2[18..20].copy_from_slice(&3400u16.to_be_bytes());
    h2[28..30].copy_from_slice(&640u16.to_be_bytes());
    h2[30..32].copy_from_slice(&360u16.to_be_bytes());
    h2[44] = 1;
    let ex2 = crate::lv::parse_lv_header_ex(&h2).unwrap();
    assert_eq!(ex2.header_len, 1024);
    assert_eq!(ex2.info.af_areas.len(), 96);
    assert_eq!(ex2.info.af_number, 1);
}

#[test]
fn test_af_area_requires_live_view() {
    let (c, state) = make_controller();
    assert_eq!(c.set_af_area(320.4, 211.6), "ok");
    assert_eq!(last_call(&state, CHANGE_AF_AREA).0, vec![320, 212]);
    ts::set_lv_on(&c, false);
    assert_eq!(c.set_af_area(1.0, 2.0), "live view is off");
}

#[test]
fn test_manual_focus_flags_and_errors() {
    let (c, state) = make_controller();
    assert_eq!(c.manual_focus(1, 10), "ok");
    assert_eq!(last_call(&state, MF_DRIVE).0, vec![2, 10]);
    assert_eq!(c.manual_focus(-1, 25), "ok");
    assert_eq!(last_call(&state, MF_DRIVE).0, vec![1, 25]);
    state.lock().unwrap().ready_rc = MF_STEP_END;
    assert_eq!(c.manual_focus(1, 10), "focus at limit");
    state.lock().unwrap().ready_rc = MF_STEP_SMALL;
    assert_eq!(c.manual_focus(1, 10), "focus step too small");
}

#[test]
fn test_autofocus_cancel() {
    let (c, state) = make_controller();
    let release = Arc::new(AtomicBool::new(false));
    {
        let mut st = state.lock().unwrap();
        let rel = release.clone();
        st.ops.insert(
            DEVICE_READY,
            Box::new(move |_p, _d| OpResult {
                rc: if rel.load(Ordering::Relaxed) {
                    OK
                } else {
                    DEVICE_BUSY
                },
                data: vec![],
                params: vec![],
            }),
        );
    }
    let c2 = c.clone();
    let handle = thread::spawn(move || c2.autofocus());
    // Wait until autofocus is inside its DeviceReady loop, then cancel from this thread.
    let start = Instant::now();
    while !call_codes(&state).contains(&AF_DRIVE) && start.elapsed() < Duration::from_secs(1) {
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(120));
    assert_eq!(c.cancel_autofocus(), "ok");
    release.store(true, Ordering::Relaxed);
    assert_eq!(handle.join().unwrap(), "AF cancelled");
    assert!(call_codes(&state).contains(&AF_DRIVE_CANCEL));
}

#[test]
fn test_bulb_and_time_start_stop() {
    for value in [BULB_TIMEOUT, 0xFFFF_FFFD] {
        let (c, state) = make_controller();
        state.lock().unwrap().shutter = value;
        assert_eq!(c.shoot(true), "bulb started");
        assert!(ts::bulb(&c));
        assert_eq!(ts::remote_until(&c), f64::INFINITY);
        assert_eq!(last_call(&state, CAPTURE_REC_IN_MEDIA).0, vec![0xFFFF_FFFF, 0]);
        ts::shift_bulb_start(&c, -2.0);
        assert_eq!(c.shoot(true), "bulb stopped");
        assert!(!ts::bulb(&c));
        let params = last_call(&state, TERMINATE_CAPTURE).0;
        assert_eq!(params[0], 1084);
        assert!(params[1] >= 19, "expected >= 19 centiseconds, got {}", params[1]);
    }
}

#[test]
fn test_movie_toggle_uses_application_mode_and_live_view() {
    let (c, state) = make_controller();
    ts::set_lv_on(&c, false);
    let app = Arc::new(Mutex::new(0i64));
    {
        let mut st = state.lock().unwrap();
        let app_get = app.clone();
        st.ops.insert(
            GET_PROP_DESC,
            Box::new(move |p, _d| {
                let code = p[0] as u16;
                let a = *app_get.lock().unwrap();
                if code == APPLICATION_MODE {
                    OpResult {
                        rc: OK,
                        data: desc(
                            2,
                            &PropValue::Int(a),
                            &[PropValue::Int(0), PropValue::Int(1)],
                            true,
                        ),
                        params: vec![],
                    }
                } else if code == MOVIE_REC_PROHIBIT {
                    OpResult {
                        rc: OK,
                        data: desc(6, &PropValue::Int(if a == 1 { 0 } else { 0x4000 }), &[], false),
                        params: vec![],
                    }
                } else {
                    OpResult {
                        rc: OK,
                        data: desc(
                            6,
                            &PropValue::Int(0),
                            &[PropValue::Int(0), PropValue::Int(1)],
                            true,
                        ),
                        params: vec![],
                    }
                }
            }),
        );
        let app_set = app.clone();
        st.ops.insert(
            SET_PROP_VALUE,
            Box::new(move |p, d| {
                if p[0] as u16 == APPLICATION_MODE {
                    if let Some(d) = d {
                        *app_set.lock().unwrap() = d[0] as i64;
                    }
                }
                OpResult::ok()
            }),
        );
    }
    assert_eq!(c.toggle_recording(), "recording");
    assert!(ts::recording(&c));
    assert!(c.snapshot().lv);
    assert_eq!(*app.lock().unwrap(), 1);
    let codes = call_codes(&state);
    assert!(codes.contains(&START_LV));
    assert!(codes.contains(&START_MOVIE));
    assert_eq!(c.toggle_recording(), "stopped");
    assert!(!ts::recording(&c));
    assert_eq!(*app.lock().unwrap(), 0);
    assert!(call_codes(&state).contains(&END_MOVIE));
}

#[test]
fn test_movie_toggle_reports_prohibition_bit() {
    let (c, state) = make_controller();
    {
        let mut st = state.lock().unwrap();
        st.ops.insert(
            GET_PROP_DESC,
            Box::new(move |p, _d| {
                if p[0] as u16 == APPLICATION_MODE {
                    OpResult {
                        rc: OK,
                        data: desc(
                            2,
                            &PropValue::Int(0),
                            &[PropValue::Int(0), PropValue::Int(1)],
                            true,
                        ),
                        params: vec![],
                    }
                } else {
                    OpResult {
                        rc: OK,
                        data: desc(6, &PropValue::Int(0x4000), &[], false),
                        params: vec![],
                    }
                }
            }),
        );
    }
    let r = c.toggle_recording();
    assert!(r.starts_with("movie not possible:"), "got {r}");
    assert!(r.contains("not application mode"), "got {r}");
    assert!(!ts::recording(&c));
}

#[test]
fn test_ae_lock_toggle() {
    let (c, state) = make_controller();
    ts::insert_setting(&c, "ae_lock", PropValue::Int(0), 2);
    assert_eq!(c.set_ae_lock(true), "ok");
    assert_eq!(last_call(&state, CHANGE_AE_LOCK).0, vec![1]);
    ts::set_lv_on(&c, false);
    assert_eq!(c.set_ae_lock(false), "live view is off");
}

#[test]
fn test_wait_ready_treats_bulb_release_busy_as_busy() {
    let (c, state) = make_controller();
    {
        let mut st = state.lock().unwrap();
        st.ready_seq.push_back(BULB_RELEASE_BUSY);
        st.ready_seq.push_back(OK);
    }
    assert_eq!(ts::wait_ready(&c, 1.0), OK);
}

#[test]
fn test_normal_shoot_sets_remote_window_after_capture() {
    let (c, state) = make_controller();
    assert_eq!(c.shoot(true), "photo taken");
    assert_eq!(last_call(&state, CAPTURE_REC_IN_MEDIA).0, vec![0xFFFF_FFFE, 0]);
    assert!(ts::remote_until(&c) > crate::controller::now_secs());
}

#[test]
fn test_shoot_without_af_uses_release_only() {
    let (c, state) = make_controller();
    assert_eq!(c.shoot(false), "photo taken");
    assert_eq!(last_call(&state, CAPTURE_REC_IN_MEDIA).0, vec![0xFFFF_FFFF, 0]);
}

#[test]
fn test_set_setting_writes_with_descriptor_type_and_refreshes() {
    let (c, state) = make_controller();
    ts::set_cfg(&c, |cfg| cfg.auto_connect = false);
    // Descriptor for ISO: dtype 6, options 100/800/1600, current 400
    {
        let mut st = state.lock().unwrap();
        st.ops.insert(
            GET_PROP_DESC,
            Box::new(|p, _d| {
                let code = p[0] as u16;
                if code == 0x500F {
                    OpResult {
                        rc: OK,
                        data: desc(
                            6,
                            &PropValue::Int(800),
                            &[PropValue::Int(100), PropValue::Int(800), PropValue::Int(1600)],
                            true,
                        ),
                        params: vec![],
                    }
                } else {
                    OpResult {
                        rc: 0x2006,
                        data: vec![],
                        params: vec![],
                    }
                }
            }),
        );
    }
    // Seed the settings map with a descriptor for ISO (dtype 6).
    let data = desc(
        6,
        &PropValue::Int(400),
        &[PropValue::Int(100), PropValue::Int(800), PropValue::Int(1600)],
        true,
    );
    let parsed = props::parse_desc(&data).unwrap();
    {
        // Insert via set_setting's refresh path: refresh happens on write; seed manually through test support.
    }
    let _ = parsed;
    // Without the setting present, set_setting reports "not connected".
    assert_eq!(c.set_setting("iso", PropValue::Int(800)), "not connected");
    // Seed via a first GET_DESC refresh triggered by a stale property is internal; insert with matching dtype.
    ts::insert_setting(&c, "iso", PropValue::Int(400), 6);
    assert_eq!(c.set_setting("iso", PropValue::Int(800)), "ok");
    assert_eq!(last_call(&state, SET_PROP_VALUE).0, vec![0x500F]);
    assert_eq!(last_call(&state, SET_PROP_VALUE).1, Some(vec![0x20, 0x03, 0, 0]));
    let snap = c.snapshot();
    assert_eq!(snap.settings["iso"].label, "800");
    assert_eq!(snap.settings["iso"].options.len(), 3);
}

#[test]
fn test_config_schema_roundtrip() {
    let json = r#"{
        "guid": "00112233445566778899aabbccddeeff",
        "computer_name": "PC",
        "camera_host": "192.168.50.60",
        "camera_name": "Z 6",
        "destination": "both",
        "folder": "C:\\Users\\x\\Pictures\\OpenTether",
        "auto_connect": true,
        "lv_during_transfer": false,
        "send_jpeg_only": true,
        "future_key": 42
    }"#;
    let cfg: Config = serde_json::from_str(json).unwrap();
    assert_eq!(cfg.guid.as_deref(), Some("00112233445566778899aabbccddeeff"));
    assert_eq!(cfg.camera_host.as_deref(), Some("192.168.50.60"));
    assert_eq!(cfg.extra.get("future_key").and_then(|v| v.as_i64()), Some(42));
    let out = serde_json::to_value(&cfg).unwrap();
    assert_eq!(out["guid"], "00112233445566778899aabbccddeeff");
    assert_eq!(out["future_key"], 42);
    assert_eq!(crate::config::strip_serial("Z_6_6060658"), "Z 6");
    assert_eq!(crate::config::strip_serial("Z 6 6060658"), "Z 6");
    assert_eq!(
        crate::config::format_guid(&[0xab; 16]),
        "abababab-abab-abab-abab-abababababab"
    );
}

// ---------------------------------------------------------------------------
// Real PTP/IP transport against an in-process mock camera
// ---------------------------------------------------------------------------

fn write_pkt(s: &mut TcpStream, ptype: u32, body: &[u8]) {
    ptpip::write_packet(s, ptype, body).unwrap();
}

fn init_ack_body(conn_id: u32, name: &str) -> Vec<u8> {
    let mut b = conn_id.to_le_bytes().to_vec();
    b.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
    for u in name.encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    b
}

#[test]
fn test_ptpip_camera_mock_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (ready_tx, ready_rx) = mpsc::channel::<()>();
    let server = thread::spawn(move || {
        let (mut cmd, _) = listener.accept().unwrap();
        let (t, body) = ptpip::read_packet(&mut cmd).unwrap();
        assert_eq!(t, INIT_CMD_REQ);
        assert_eq!(&body[0..16], &[0xAAu8; 16]);
        write_pkt(&mut cmd, INIT_CMD_ACK, &init_ack_body(7, "Z_6_6060658"));
        let (mut evt, _) = listener.accept().unwrap();
        let (t, body) = ptpip::read_packet(&mut evt).unwrap();
        assert_eq!(t, INIT_EVT_REQ);
        assert_eq!(u32::from_le_bytes(body[0..4].try_into().unwrap()), 7);
        write_pkt(&mut evt, INIT_EVT_ACK, &[]);
        write_pkt(&mut evt, PROBE_REQ, &[]);
        let (pt, _) = ptpip::read_packet(&mut evt).unwrap();
        assert_eq!(pt, PROBE_RESP);
        let mut ev = Vec::new();
        ev.extend_from_slice(&OBJECT_ADDED.to_le_bytes());
        ev.extend_from_slice(&0u32.to_le_bytes());
        ev.extend_from_slice(&0x2919_08F3u32.to_le_bytes());
        write_pkt(&mut evt, EVENT, &ev);
        ready_tx.send(()).unwrap();
        while let Ok((pt, body)) = ptpip::read_packet(&mut cmd) {
            if pt != OP_REQ {
                continue;
            }
            let phase = u32::from_le_bytes(body[0..4].try_into().unwrap());
            let code = u16::from_le_bytes(body[4..6].try_into().unwrap());
            let tid = u32::from_le_bytes(body[6..10].try_into().unwrap());
            let mut data_out = Vec::new();
            if phase == 2 {
                let (st, _) = ptpip::read_packet(&mut cmd).unwrap();
                assert_eq!(st, START_DATA);
                let (et, ebody) = ptpip::read_packet(&mut cmd).unwrap();
                assert_eq!(et, END_DATA);
                data_out.extend_from_slice(&ebody[4..]);
            }
            let mut resp = Vec::new();
            resp.extend_from_slice(&OK.to_le_bytes());
            resp.extend_from_slice(&tid.to_le_bytes());
            if code == 0x1014 {
                let mut d = tid.to_le_bytes().to_vec();
                d.extend_from_slice(&data_out);
                d.extend_from_slice(&[1, 2, 3]);
                write_pkt(&mut cmd, DATA, &d);
            }
            write_pkt(&mut cmd, OP_RESP, &resp);
        }
    });

    let ev_events: Arc<Mutex<Vec<(u16, Vec<u32>)>>> = Arc::new(Mutex::new(Vec::new()));
    let ev_clone = ev_events.clone();
    let sink: EventSink = Arc::new(move |code, params| {
        ev_clone.lock().unwrap().push((code, params));
    });
    let mut cam = PtpipCamera::connect_on_port(
        &addr.ip().to_string(),
        addr.port(),
        &[0xAA; 16],
        "Test PC",
        sink,
        Duration::from_secs(2),
    )
    .unwrap_or_else(|e| panic!("connect failed: {e}"));
    assert_eq!(cam.camera_name(), "Z_6_6060658");
    assert_eq!(
        cam.camera_guid(),
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    );
    ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    // Event from the event channel arrives through the callback.
    let start = Instant::now();
    while ev_events.lock().unwrap().is_empty() && start.elapsed() < Duration::from_secs(2) {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(ev_events.lock().unwrap()[0], (OBJECT_ADDED, vec![0x2919_08F3]));
    // Operation with phase 1
    let res = cam.op(OPEN_SESSION, &[1], None, None).unwrap();
    assert_eq!(res.rc, OK);
    // Operation with data-out (phase 2) and data-in (DATA packet)
    let res = cam.op(0x1016, &[0x500F], Some(&[0x20, 0x03]), None).unwrap();
    assert_eq!(res.rc, OK);
    let res = cam.op(0x1014, &[0x500F], Some(&[9, 9]), None).unwrap();
    assert_eq!(res.data, vec![9, 9, 1, 2, 3]);
    cam.close();
    server.join().unwrap();
}

#[test]
fn test_hello_mock() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let (t, _body) = ptpip::read_packet(&mut s).unwrap();
        assert_eq!(t, INIT_CMD_REQ);
        write_pkt(&mut s, INIT_CMD_ACK, &init_ack_body(1, "Z 6"));
    });
    assert!(crate::camera::hello_on_port(
        &addr.ip().to_string(),
        addr.port(),
        &[0x11; 16],
        "PC",
        Duration::from_secs(2)
    )
    .is_ok());
    server.join().unwrap();

    // Refused connection
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let _ = ptpip::read_packet(&mut s).unwrap();
        write_pkt(&mut s, INIT_FAIL, &[0, 0, 0, 1]);
    });
    let err = crate::camera::hello_on_port(
        &addr.ip().to_string(),
        addr.port(),
        &[0x11; 16],
        "PC",
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(err.0.contains("refused"));
    server.join().unwrap();
}

#[test]
fn test_pair_sequence_mock() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::channel::<Vec<(u16, Vec<u32>)>>();
    let server = thread::spawn(move || {
        let (mut cmd, _) = listener.accept().unwrap();
        let (t, _) = ptpip::read_packet(&mut cmd).unwrap();
        assert_eq!(t, INIT_CMD_REQ);
        write_pkt(&mut cmd, INIT_CMD_ACK, &init_ack_body(3, "Z_6_6060658"));
        let (mut evt, _) = listener.accept().unwrap();
        let (t, _) = ptpip::read_packet(&mut evt).unwrap();
        assert_eq!(t, INIT_EVT_REQ);
        write_pkt(&mut evt, INIT_EVT_ACK, &[]);
        let mut seen = Vec::new();
        while let Ok((pt, body)) = ptpip::read_packet(&mut cmd) {
            if pt != OP_REQ {
                continue;
            }
            let _phase = u32::from_le_bytes(body[0..4].try_into().unwrap());
            let code = u16::from_le_bytes(body[4..6].try_into().unwrap());
            let tid = u32::from_le_bytes(body[6..10].try_into().unwrap());
            let mut params = Vec::new();
            for chunk in body[10..].chunks_exact(4) {
                params.push(u32::from_le_bytes(chunk.try_into().unwrap()));
            }
            seen.push((code, params));
            let mut resp = Vec::new();
            resp.extend_from_slice(&OK.to_le_bytes());
            resp.extend_from_slice(&tid.to_le_bytes());
            if code == 0x952B {
                let mut d = tid.to_le_bytes().to_vec();
                d.extend_from_slice(&[4, 0, 0, 0, 6, 2, 1, 0]);
                write_pkt(&mut cmd, DATA, &d);
            }
            write_pkt(&mut cmd, OP_RESP, &resp);
            if code == 0x1003 {
                break;
            }
        }
        tx.send(seen).unwrap();
    });
    let name = crate::camera::pair_on_port(
        &addr.ip().to_string(),
        addr.port(),
        &[0x22; 16],
        "PC",
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(name, "Z_6_6060658");
    let seen = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let codes: Vec<u16> = seen.iter().map(|(c, _)| *c).collect();
    assert_eq!(codes, vec![0x1001, 0x1002, 0x952B, 0x935A, 0x1003]);
    assert_eq!(seen[1].1, vec![1]); // OpenSession P1 = 1
    assert_eq!(seen[3].1, vec![OK as u32]); // 0x935A(0x2001)
    let _ = server.join();
}

// ---------------------------------------------------------------------------
// Demo backend end-to-end
// ---------------------------------------------------------------------------

#[test]
fn test_demo_end_to_end() {
    let folder = temp_dir("demo");
    let cfg = Config {
        folder: folder.to_string_lossy().into_owned(),
        auto_connect: true,
        ..Default::default()
    };
    let ctl = Controller::start(cfg, true);
    let wait_for = |pred: &dyn Fn(&Snapshot) -> bool, secs: f64| -> Option<Snapshot> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs_f64(secs) {
            let s = ctl.snapshot();
            if pred(&s) {
                return Some(s);
            }
            thread::sleep(Duration::from_millis(20));
        }
        None
    };
    let snap = wait_for(&|s| s.status == "connected", 3.0).expect("demo did not connect");
    assert_eq!(snap.camera.as_deref(), Some("Z 6 (demo)"));
    assert_eq!(snap.settings.len(), 49, "all 49 settings should be exposed");
    assert_eq!(snap.settings["iso"].label, "1600");
    assert_eq!(snap.settings["shutter"].label, "1/25");
    assert!(snap.storage.is_some());
    assert_eq!(snap.storage.as_ref().unwrap().objects, Some(4314));
    assert!(snap.paired);

    assert_eq!(ctl.set_setting("iso", PropValue::Int(800)), "ok");
    let snap = ctl.snapshot();
    assert_eq!(snap.settings["iso"].label, "800");
    assert_eq!(snap.settings["iso"].value, PropValue::Int(800));

    assert_eq!(ctl.set_ae_lock(true), "live view is off");
    ctl.set_liveview(true);
    let (id, frame) = ctl
        .wait_frame(0, Duration::from_secs(2))
        .expect("no live view frame");
    assert!(frame.len() > 1000);
    assert_eq!(&frame[..2], &[0xFF, 0xD8]);
    let snap_lv = ctl.snapshot();
    let info: &LvInfo = snap_lv.lv_info.as_ref().expect("lv_info");
    assert_eq!(info.jpeg, [640, 424]);
    assert_eq!(info.whole, [6048, 4024]);

    assert_eq!(ctl.set_ae_lock(true), "ok");
    let snap = ctl.snapshot();
    assert_eq!(snap.settings["ae_lock"].label, "ON");

    assert_eq!(ctl.set_af_area(1000.0, 1200.0), "ok");
    // Wait for a new frame whose header reflects the moved AF area.
    let mut last_id = id;
    let start = Instant::now();
    let mut moved = false;
    while start.elapsed() < Duration::from_secs(2) {
        if let Some((nid, _)) = ctl.wait_frame(last_id, Duration::from_millis(200)) {
            last_id = nid;
            if let Some(info) = &ctl.snapshot().lv_info {
                if info.af[2] == 1000 && info.af[3] == 1200 {
                    moved = true;
                    break;
                }
            }
        }
    }
    assert!(moved, "AF box did not move in live-view header");

    assert_eq!(ctl.manual_focus(1, 10), "ok");
    assert_eq!(ctl.autofocus(), "focused");

    // Movie record start/stop (demo camera supports the ApplicationMode flow).
    assert_eq!(ctl.toggle_recording(), "recording");
    assert!(ctl.snapshot().recording);
    assert_eq!(ctl.toggle_recording(), "stopped");
    assert!(!ctl.snapshot().recording);

    // Demo shoot triggers a simulated download that finishes into the recent list.
    assert_eq!(ctl.shoot(true), "photo taken");
    assert!(ctl.snapshot().transfer.is_some());
    let done = wait_for(&|s| s.transfer.is_none() && !s.recent.is_empty(), 4.0);
    let snap = done.expect("demo transfer did not finish");
    assert!(snap.recent[0].name.starts_with("DSC_"));

    ctl.set_liveview(false);
    assert!(!ctl.snapshot().lv);

    // Demo discovery/diagnostics/pairing helpers.
    let cams = ctl.discover();
    assert_eq!(cams.len(), 1);
    assert_eq!(cams[0].apps.as_deref(), Some("WT3T"));
    assert!(cams[0].paired);
    let diag = ctl.diagnostics();
    assert_eq!(diag.nikon_service, "absent");
    assert_eq!(diag.camera_reachable, Some(true));

    // Disconnect/reconnect toggle
    ctl.disconnect();
    assert_eq!(ctl.snapshot().status, "disconnected");
    ctl.reconnect();
    assert!(wait_for(&|s| s.status == "connected", 3.0).is_some());
    let _ = std::fs::remove_dir_all(&folder);
}
