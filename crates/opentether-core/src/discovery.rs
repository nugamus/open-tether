//! mDNS discovery of PTP/IP cameras (`_ptp._tcp.local`, UDP 5353).
//!
//! Nikon cameras put their state in the TXT record: `apps=WT3T` when ready to connect to a
//! paired computer, `apps=PAIR` while showing the pairing screen.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const MDNS_ADDR: &str = "224.0.0.251";
pub const MDNS_PORT: u16 = 5353;
pub const SERVICE: &str = "_ptp._tcp.local";

/// A camera discovered via mDNS, plus UI annotations added by the controller.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscoveredCamera {
    pub name: String,
    pub host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apps: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub current: bool,
    #[serde(default)]
    pub link_local: bool,
}

/// Build the mDNS PTR query for `_ptp._tcp.local` with the unicast-response bit set.
pub fn query_packet() -> Vec<u8> {
    let mut q = vec![0u8; 12];
    q[5] = 1; // QDCOUNT = 1
    for part in SERVICE.split('.') {
        q.push(part.len() as u8);
        q.extend_from_slice(part.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&12u16.to_be_bytes()); // PTR
    q.extend_from_slice(&0x8001u16.to_be_bytes()); // IN + unicast-response
    q
}

/// Decode a DNS name starting at `start`. Returns `(name, offset_after_name)`.
fn read_name(d: &[u8], start: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut i = start;
    let mut end: Option<usize> = None;
    let mut steps = 0usize;
    loop {
        steps += 1;
        if steps > 256 {
            return None;
        }
        let n = *d.get(i)?;
        if n == 0 {
            i += 1;
            break;
        }
        if n & 0xC0 == 0xC0 {
            if end.is_none() {
                end = Some(i + 2);
            }
            let lo = *d.get(i + 1)? as usize;
            i = (((n & 0x3F) as usize) << 8) | lo;
            continue;
        }
        let n = n as usize;
        let bytes = d.get(i + 1..i + 1 + n)?;
        labels.push(String::from_utf8_lossy(bytes).into_owned());
        i += 1 + n;
    }
    Some((labels.join("."), end.unwrap_or(i)))
}

/// Parse an mDNS response packet. Returns discovered cameras keyed by service instance name.
pub fn parse_response(d: &[u8], src: &str) -> HashMap<String, DiscoveredCamera> {
    let mut found = HashMap::new();
    if d.len() < 12 {
        return found;
    }
    let u16_at = |o: usize| u16::from_be_bytes([d[o], d[o + 1]]);
    let qd = u16_at(4) as usize;
    let an = u16_at(6) as usize;
    let ns = u16_at(8) as usize;
    let ar = u16_at(10) as usize;
    let mut i = 12usize;
    for _ in 0..qd {
        let Some((_, next)) = read_name(d, i) else {
            return found;
        };
        i = next + 4;
        if i > d.len() {
            return found;
        }
    }
    for _ in 0..(an + ns + ar) {
        let Some((name, next)) = read_name(d, i) else {
            return found;
        };
        i = next;
        if i + 10 > d.len() {
            break;
        }
        let rtype = u16_at(i);
        let rlen = u16_at(i + 8) as usize;
        i += 10;
        if i + rlen > d.len() {
            break;
        }
        let rdata = &d[i..i + rlen];
        if rtype == 16 && name.contains(SERVICE) {
            let mut txt: HashMap<String, String> = HashMap::new();
            let mut j = 0usize;
            while j < rdata.len() {
                let n = rdata[j] as usize;
                if j + 1 + n > rdata.len() {
                    break;
                }
                let kv = String::from_utf8_lossy(&rdata[j + 1..j + 1 + n]);
                let (k, v) = kv.split_once('=').unwrap_or((kv.as_ref(), ""));
                txt.insert(k.to_string(), v.to_string());
                j += 1 + n;
            }
            let first = name.split('.').next().unwrap_or("");
            let label = match first.rsplit_once('_') {
                Some((head, tail)) if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) => head,
                _ => first,
            };
            let cam = DiscoveredCamera {
                name: label.replace('_', " "),
                host: src.to_string(),
                guid: txt.get("guid").cloned(),
                vid: txt.get("vid").cloned(),
                pid: txt.get("pid").cloned(),
                apps: txt.get("apps").cloned(),
                label: txt.get("label").cloned(),
                paired: false,
                current: false,
                link_local: src.starts_with("169.254."),
            };
            found.insert(name, cam);
        }
        i += rlen;
    }
    found
}

/// IP of the interface that carries the default route (avoids Hyper-V/VPN adapters).
pub fn default_interface() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?; // TEST-NET address; nothing is sent
    match socket.local_addr().ok()? {
        SocketAddr::V4(a) => Some(*a.ip()),
        _ => None,
    }
}

/// Discover cameras on the local network for `seconds`, re-sending the query on each timeout.
pub fn discover(seconds: f64, interface_ip: Option<Ipv4Addr>) -> Vec<DiscoveredCamera> {
    let iface = interface_ip.or_else(default_interface);
    let sock2 = match socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    ) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    if let Some(ip) = iface {
        if sock2.set_multicast_if_v4(&ip).is_err() {
            // keep going: binding may still select the interface
        }
        if sock2.bind(&SocketAddr::from((ip, 0)).into()).is_err() {
            let _ = sock2.bind(&SocketAddr::from(([0, 0, 0, 0], 0)).into());
        }
    } else if sock2.bind(&SocketAddr::from(([0, 0, 0, 0], 0)).into()).is_err() {
        return Vec::new();
    }
    let Ok(dest) = format!("{MDNS_ADDR}:{MDNS_PORT}").parse::<SocketAddr>() else {
        return Vec::new();
    };
    let socket: UdpSocket = sock2.into();
    let _ = socket.set_read_timeout(Some(Duration::from_millis(300)));
    let q = query_packet();
    let _ = socket.send_to(&q, dest);
    let deadline = Instant::now() + Duration::from_secs_f64(seconds.max(0.0));
    let mut cams: HashMap<String, DiscoveredCamera> = HashMap::new();
    let mut buf = vec![0u8; 9000];
    while Instant::now() < deadline {
        match socket.recv_from(&mut buf) {
            Ok((n, src)) => {
                let found = parse_response(&buf[..n], &src.ip().to_string());
                for cam in found.into_values() {
                    let key = cam.guid.clone().unwrap_or_else(|| cam.name.clone());
                    cams.insert(key, cam);
                }
            }
            Err(e) => {
                let timeout = matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                );
                if timeout {
                    let _ = socket.send_to(&q, dest);
                }
                // Other socket errors are ignored.
            }
        }
    }
    cams.into_values().collect()
}
