//! PTP/IP framing, handshake helpers and error type.
//!
//! Packet framing is little-endian `u32 length + u32 type + body` over TCP port 15740.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub const PORT: u16 = 15740;

// Packet types (CIPA DC-005)
pub const INIT_CMD_REQ: u32 = 1;
pub const INIT_CMD_ACK: u32 = 2;
pub const INIT_EVT_REQ: u32 = 3;
pub const INIT_EVT_ACK: u32 = 4;
pub const INIT_FAIL: u32 = 5;
pub const OP_REQ: u32 = 6;
pub const OP_RESP: u32 = 7;
pub const EVENT: u32 = 8;
pub const START_DATA: u32 = 9;
pub const DATA: u32 = 10;
pub const CANCEL: u32 = 11;
pub const END_DATA: u32 = 12;
pub const PROBE_REQ: u32 = 13;
pub const PROBE_RESP: u32 = 14;

pub const OK: u16 = 0x2001;
pub const DEVICE_BUSY: u16 = 0x2019;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpError(pub String);

impl PtpError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for PtpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PtpError {}

impl From<io::Error> for PtpError {
    fn from(e: io::Error) -> Self {
        Self(e.to_string())
    }
}

/// Maximum accepted packet body (defensive; live view images are at most ~2 MB on Z 6).
const MAX_PACKET: usize = 64 << 20;

/// Encode one PTP/IP packet: `u32 length (including header)`, `u32 type`, body.
pub fn encode_packet(ptype: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&((8 + body.len()) as u32).to_le_bytes());
    out.extend_from_slice(&ptype.to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// Encode the Init Command Request body: 16-byte GUID + UTF-16LE friendly name with
/// trailing NUL + `u32 0x00010000`.
pub fn encode_init_cmd_req(guid: &[u8], name: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(16 + name.len() * 2 + 2 + 4);
    body.extend_from_slice(&guid[..guid.len().min(16)]);
    while body.len() < 16 {
        body.push(0);
    }
    for unit in name.encode_utf16() {
        body.extend_from_slice(&unit.to_le_bytes());
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    body
}

/// Parsed Init Command Ack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitAck {
    pub connection_id: u32,
    pub camera_guid: [u8; 16],
    pub camera_name: String,
}

/// Parse an Init Command Ack body: u32 connection id, 16-byte camera GUID,
/// UTF-16LE camera name, u32 protocol version.
pub fn decode_init_ack(body: &[u8]) -> Result<InitAck, PtpError> {
    if body.len() < 24 {
        return Err(PtpError::new("malformed Init Command Ack"));
    }
    let connection_id = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
    let mut camera_guid = [0u8; 16];
    camera_guid.copy_from_slice(&body[4..20]);
    let name_bytes = &body[20..body.len() - 4];
    let camera_name = decode_utf16le(name_bytes).trim_end_matches('\0').to_string();
    Ok(InitAck {
        connection_id,
        camera_guid,
        camera_name,
    })
}

/// Decode UTF-16LE bytes (lossy on malformed surrogate pairs), dropping only a trailing NUL
/// handled by callers.
pub fn decode_utf16le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

/// Encode a PTP string: one-byte UTF-16 code-unit count prefixed to UTF-16LE bytes with a
/// trailing NUL (no length byte; used for embedded paths in vendor records).
pub fn encode_ptp_string_body(s: &str) -> Vec<u8> {
    let mut body = Vec::new();
    for unit in s.encode_utf16() {
        body.extend_from_slice(&unit.to_le_bytes());
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    body
}

/// Decode a PTP string record `u8 count` followed by `count * 2` bytes, returning the string
/// and the offset just past the record.
pub fn decode_ptp_string_at(data: &[u8], offset: usize) -> Option<(String, usize)> {
    let n = *data.get(offset)? as usize;
    let start = offset + 1;
    let end = start + n * 2;
    if end > data.len() {
        return None;
    }
    let s = decode_utf16le(&data[start..end])
        .trim_end_matches('\0')
        .to_string();
    Some((s, end))
}

pub fn write_packet(stream: &mut TcpStream, ptype: u32, body: &[u8]) -> io::Result<()> {
    stream.write_all(&encode_packet(ptype, body))
}

pub fn read_exact(stream: &mut TcpStream, buf: &mut [u8]) -> Result<(), PtpError> {
    let mut filled = 0;
    while filled < buf.len() {
        match stream.read(&mut buf[filled..]) {
            Ok(0) => return Err(PtpError::new("connection closed by camera")),
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => {
                return Err(PtpError::new("timed out"))
            }
            Err(e) => return Err(PtpError::from(e)),
        }
    }
    Ok(())
}

/// Read one packet: returns `(packet_type, body)`.
pub fn read_packet(stream: &mut TcpStream) -> Result<(u32, Vec<u8>), PtpError> {
    let mut head = [0u8; 8];
    read_exact(stream, &mut head)?;
    let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    let ptype = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if length < 8 || length > MAX_PACKET {
        return Err(PtpError::new(format!("invalid packet length {length}")));
    }
    let mut body = vec![0u8; length - 8];
    if !body.is_empty() {
        read_exact(stream, &mut body)?;
    }
    Ok((ptype, body))
}

/// Connect to a host with a timeout (resolves hostnames as well as IPv4 addresses).
pub fn connect_tcp(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let mut last_err = None;
    let addrs = (host, port).to_socket_addrs()?;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "no address")))
}

/// Configure a PTP/IP command socket: no Nagle, generous receive buffer.
pub fn configure_cmd_socket(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let _ = socket2::SockRef::from(stream).set_recv_buffer_size(4 << 20);
}
