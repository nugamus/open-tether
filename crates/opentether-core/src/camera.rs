//! The real PTP/IP camera client (command + event channels) behind the `CameraOps` trait.

use crate::ptpip::*;
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// One PTP operation result: response code, data-in payload, response parameters.
#[derive(Debug, Clone)]
pub struct OpResult {
    pub rc: u16,
    pub data: Vec<u8>,
    pub params: Vec<u32>,
}

impl OpResult {
    pub fn ok() -> Self {
        Self {
            rc: OK,
            data: Vec::new(),
            params: Vec::new(),
        }
    }

    pub fn is_ok(&self) -> bool {
        self.rc == OK
    }
}

/// Abstraction over a connected camera, shared by the real PTP/IP client and test/demo mocks.
pub trait CameraOps: Send {
    /// Run one PTP operation. `timeout` overrides the socket read timeout for this call.
    fn op(
        &mut self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
        timeout: Option<Duration>,
    ) -> Result<OpResult, PtpError>;
    fn alive(&self) -> bool;
    fn close(&mut self);
    fn camera_name(&self) -> String;
    fn camera_guid(&self) -> [u8; 16];
}

/// Event-channel callback invoked from the camera's event thread.
pub type EventSink = Arc<dyn Fn(u16, Vec<u32>) + Send + Sync>;

/// Connects to cameras and pairs them; swappable for the demo backend and tests.
pub trait Connector: Send + Sync {
    /// Short init-only connection (as the official utility makes before opening its session).
    fn hello(&self, host: &str, guid: &[u8], name: &str) -> Result<(), PtpError>;
    /// Open command + event channels and return the camera handle.
    fn connect(
        &self,
        host: &str,
        guid: &[u8],
        name: &str,
        on_event: EventSink,
    ) -> Result<Box<dyn CameraOps>, PtpError>;
    /// Pair this computer with a camera showing its pairing screen; returns the camera name.
    fn pair(&self, host: &str, guid: &[u8], name: &str) -> Result<String, PtpError>;
}

/// One PTP/IP connection: command channel plus event channel with a background reader.
pub struct PtpipCamera {
    cmd: TcpStream,
    evt: TcpStream,
    tid: u32,
    timeout: Duration,
    alive: Arc<AtomicBool>,
    camera_guid: [u8; 16],
    camera_name: String,
    event_thread: Option<thread::JoinHandle<()>>,
}

impl PtpipCamera {
    pub fn connect(
        host: &str,
        guid: &[u8],
        name: &str,
        on_event: EventSink,
        timeout: Duration,
    ) -> Result<Self, PtpError> {
        Self::connect_on_port(host, PORT, guid, name, on_event, timeout)
    }

    pub fn connect_on_port(
        host: &str,
        port: u16,
        guid: &[u8],
        name: &str,
        on_event: EventSink,
        timeout: Duration,
    ) -> Result<Self, PtpError> {
        let mut cmd = connect_tcp(host, port, timeout)?;
        let _ = cmd.set_read_timeout(Some(timeout));
        configure_cmd_socket(&cmd);
        write_packet(&mut cmd, INIT_CMD_REQ, &encode_init_cmd_req(guid, name))?;
        let (ptype, body) = read_packet(&mut cmd)?;
        if ptype != INIT_CMD_ACK {
            return Err(PtpError::new(
                "camera refused the connection (not paired with this computer, or busy)",
            ));
        }
        let ack = decode_init_ack(&body)?;
        let mut evt = connect_tcp(host, port, timeout)?;
        let _ = evt.set_read_timeout(Some(timeout));
        write_packet(&mut evt, INIT_EVT_REQ, &ack.connection_id.to_le_bytes())?;
        let (etype, _) = read_packet(&mut evt)?;
        if etype != INIT_EVT_ACK {
            let _ = cmd.shutdown(Shutdown::Both);
            return Err(PtpError::new("camera refused the event channel"));
        }
        let _ = evt.set_read_timeout(None);
        let evt_thread = evt.try_clone()?;
        let alive = Arc::new(AtomicBool::new(true));
        let alive_thread = alive.clone();
        let event_thread = thread::Builder::new()
            .name("ptpip-event".to_string())
            .spawn(move || {
                let mut evt = evt_thread;
                while alive_thread.load(Ordering::Relaxed) {
                    match read_packet(&mut evt) {
                        Ok((PROBE_REQ, _)) => {
                            // Keep-alive from the camera; must be answered.
                            if write_packet(&mut evt, PROBE_RESP, &[]).is_err() {
                                break;
                            }
                        }
                        Ok((EVENT, body)) => {
                            if body.len() >= 6 {
                                let code = u16::from_le_bytes([body[0], body[1]]);
                                let count = (body.len() - 6) / 4;
                                let mut params = Vec::with_capacity(count);
                                for i in 0..count {
                                    let o = 6 + i * 4;
                                    params.push(u32::from_le_bytes([
                                        body[o],
                                        body[o + 1],
                                        body[o + 2],
                                        body[o + 3],
                                    ]));
                                }
                                on_event(code, params);
                            }
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                alive_thread.store(false, Ordering::Relaxed);
            })
            .map_err(PtpError::from)?;
        Ok(Self {
            cmd,
            evt,
            tid: 0,
            timeout,
            alive,
            camera_guid: ack.camera_guid,
            camera_name: ack.camera_name,
            event_thread: Some(event_thread),
        })
    }

    fn op_inner(&mut self, code: u16, params: &[u32], data_out: Option<&[u8]>) -> Result<OpResult, PtpError> {
        let tid = self.tid;
        self.tid = self.tid.wrapping_add(1);
        let phase: u32 = if data_out.is_some() { 2 } else { 1 };
        let mut body = Vec::with_capacity(10 + params.len() * 4);
        body.extend_from_slice(&phase.to_le_bytes());
        body.extend_from_slice(&code.to_le_bytes());
        body.extend_from_slice(&tid.to_le_bytes());
        for p in params {
            body.extend_from_slice(&p.to_le_bytes());
        }
        write_packet(&mut self.cmd, OP_REQ, &body).map_err(PtpError::from)?;
        if let Some(data) = data_out {
            let mut start = Vec::with_capacity(12);
            start.extend_from_slice(&tid.to_le_bytes());
            start.extend_from_slice(&(data.len() as u64).to_le_bytes());
            write_packet(&mut self.cmd, START_DATA, &start).map_err(PtpError::from)?;
            let mut end = Vec::with_capacity(4 + data.len());
            end.extend_from_slice(&tid.to_le_bytes());
            end.extend_from_slice(data);
            write_packet(&mut self.cmd, END_DATA, &end).map_err(PtpError::from)?;
        }
        let mut data_in = Vec::new();
        loop {
            let (t, pbody) = read_packet(&mut self.cmd)?;
            match t {
                DATA | END_DATA => {
                    if pbody.len() >= 4 {
                        data_in.extend_from_slice(&pbody[4..]);
                    }
                }
                OP_RESP => {
                    if pbody.len() < 6 {
                        return Err(PtpError::new("malformed operation response"));
                    }
                    let rc = u16::from_le_bytes([pbody[0], pbody[1]]);
                    let count = (pbody.len() - 6) / 4;
                    let mut rp = Vec::with_capacity(count);
                    for i in 0..count {
                        let o = 6 + i * 4;
                        rp.push(u32::from_le_bytes([
                            pbody[o],
                            pbody[o + 1],
                            pbody[o + 2],
                            pbody[o + 3],
                        ]));
                    }
                    return Ok(OpResult {
                        rc,
                        data: data_in,
                        params: rp,
                    });
                }
                START_DATA => continue,
                other => return Err(PtpError::new(format!("unexpected packet type {other}"))),
            }
        }
    }
}

impl CameraOps for PtpipCamera {
    fn op(
        &mut self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
        timeout: Option<Duration>,
    ) -> Result<OpResult, PtpError> {
        if timeout.is_some() {
            let _ = self.cmd.set_read_timeout(timeout);
        }
        let result = self.op_inner(code, params, data_out);
        if let Err(e) = &result {
            if e.0 == "timed out" {
                // The transaction is still pending on the camera; this channel is unusable.
                self.alive.store(false, Ordering::Relaxed);
            }
        } else if timeout.is_some() && self.alive.load(Ordering::Relaxed) {
            let _ = self.cmd.set_read_timeout(Some(self.timeout));
        }
        result
    }

    fn alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }

    fn close(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        let _ = self.cmd.shutdown(Shutdown::Both);
        let _ = self.evt.shutdown(Shutdown::Both);
        if let Some(t) = self.event_thread.take() {
            let _ = t.join();
        }
    }

    fn camera_name(&self) -> String {
        self.camera_name.clone()
    }

    fn camera_guid(&self) -> [u8; 16] {
        self.camera_guid
    }
}

impl Drop for PtpipCamera {
    fn drop(&mut self) {
        self.close();
    }
}

/// Short init-only connection, as the official utility makes before opening its session.
/// Without it the camera can stay on "Connecting to PC" and lock its own shutter button.
pub fn hello(host: &str, guid: &[u8], name: &str, timeout: Duration) -> Result<(), PtpError> {
    hello_on_port(host, PORT, guid, name, timeout)
}

/// Port-parameterized variant of [`hello`] (used by transport tests).
pub fn hello_on_port(
    host: &str,
    port: u16,
    guid: &[u8],
    name: &str,
    timeout: Duration,
) -> Result<(), PtpError> {
    let mut s = connect_tcp(host, port, timeout)?;
    let _ = s.set_read_timeout(Some(timeout));
    let result = (|| -> Result<(), PtpError> {
        write_packet(&mut s, INIT_CMD_REQ, &encode_init_cmd_req(guid, name))?;
        let (ptype, _) = read_packet(&mut s)?;
        if ptype != INIT_CMD_ACK {
            return Err(PtpError::new(
                "camera refused the connection (not paired with this computer, or busy)",
            ));
        }
        Ok(())
    })();
    let _ = s.shutdown(Shutdown::Both);
    result
}

/// Pair this computer with a camera that is showing its pairing screen (mDNS apps=PAIR).
///
/// Observed sequence: OpenSession, vendor op 0x952B (returns a small info block),
/// vendor op 0x935A(0x2001) which makes the camera store our GUID, CloseSession.
/// Once 0x935A succeeds the camera may hang up straight away; that is the end of pairing.
pub fn pair(host: &str, guid: &[u8], name: &str, timeout: Duration) -> Result<String, PtpError> {
    pair_on_port(host, PORT, guid, name, timeout)
}

/// Port-parameterized variant of [`pair`] (used by transport tests).
pub fn pair_on_port(
    host: &str,
    port: u16,
    guid: &[u8],
    name: &str,
    timeout: Duration,
) -> Result<String, PtpError> {
    let sink: EventSink = Arc::new(|_, _| {});
    let mut cam = PtpipCamera::connect_on_port(host, port, guid, name, sink, timeout)?;
    let result = (|| -> Result<String, PtpError> {
        cam.op(0x1001, &[], None, None)?; // GetDeviceInfo, as the official utility does
        let rc = cam.op(0x1002, &[1], None, None)?.rc;
        if rc != OK {
            return Err(PtpError::new(format!("OpenSession failed (0x{rc:04X})")));
        }
        let _ = cam.op(0x952B, &[], None, None);
        let rc = cam.op(0x935A, &[OK as u32], None, None)?.rc;
        if rc != OK {
            return Err(PtpError::new(format!("camera rejected pairing (0x{rc:04X})")));
        }
        // Camera may already have closed the connection after storing our GUID.
        let _ = cam.op(0x1003, &[], None, None);
        Ok(cam.camera_name())
    })();
    cam.close();
    result
}

/// The real PTP/IP connector used outside demo mode.
#[derive(Debug, Clone)]
pub struct RealConnector {
    pub timeout: Duration,
}

impl Default for RealConnector {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
        }
    }
}

impl Connector for RealConnector {
    fn hello(&self, host: &str, guid: &[u8], name: &str) -> Result<(), PtpError> {
        hello(host, guid, name, self.timeout)
    }

    fn connect(
        &self,
        host: &str,
        guid: &[u8],
        name: &str,
        on_event: EventSink,
    ) -> Result<Box<dyn CameraOps>, PtpError> {
        let cam = PtpipCamera::connect(host, guid, name, on_event, self.timeout)?;
        Ok(Box::new(cam))
    }

    fn pair(&self, host: &str, guid: &[u8], name: &str) -> Result<String, PtpError> {
        pair(host, guid, name, self.timeout)
    }
}
