//! WebSocket client shared by desktop and web builds (via `ewebsock`).
//! Talks to the bridge using JSON text actions/state plus binary JPEG live-view frames.

use crate::protocol::{LvInfo, Snapshot};
use eframe::egui;
use ewebsock::{Options, WsEvent, WsMessage, WsReceiver, WsSender};
use serde_json::{json, Value};
use std::collections::VecDeque;

#[allow(dead_code)]
pub enum BridgeEvent {
    Connected,
    Disconnected(String),
    State(Box<Snapshot>),
    FrameInfo(Option<LvInfo>),
    Frame(Vec<u8>),
    ActionResult {
        id: u64,
        result: String,
        data: Option<Value>,
    },
    Error(String),
}

pub struct BridgeClient {
    url: String,
    sender: Option<WsSender>,
    receiver: Option<WsReceiver>,
    pending_out: VecDeque<String>,
    next_id: u64,
    connected: bool,
    reconnect_at: Option<f64>,
    pub last_error: String,
}

impl BridgeClient {
    pub fn new(url: String) -> Self {
        Self {
            url,
            sender: None,
            receiver: None,
            pending_out: VecDeque::new(),
            next_id: 1,
            connected: false,
            reconnect_at: None,
            last_error: String::new(),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    fn open(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        match ewebsock::connect_with_wakeup(self.url.clone(), Options::default(), move || {
            ctx.request_repaint();
        }) {
            Ok((sender, receiver)) => {
                self.sender = Some(sender);
                self.receiver = Some(receiver);
                self.connected = false;
            }
            Err(e) => {
                self.last_error = e;
                self.reconnect_at = Some(crate::clock::now_ms() + 1000.0);
            }
        }
    }

    /// Send an action to the bridge and return its request id. Queued until the socket opens.
    pub fn send_action(&mut self, action: &str, args: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({"type": "action", "id": id, "action": action, "args": args}).to_string();
        if self.connected {
            if let Some(sender) = &mut self.sender {
                sender.send(WsMessage::Text(msg));
            }
        } else {
            self.pending_out.push_back(msg);
        }
        id
    }

    /// Drain incoming events, reconnecting with a short backoff if the bridge went away.
    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<BridgeEvent> {
        if self.receiver.is_none() {
            let due = self
                .reconnect_at
                .map(|t| crate::clock::now_ms() >= t)
                .unwrap_or(true);
            if due {
                self.open(ctx);
            }
        }
        let mut raw = Vec::new();
        if let Some(receiver) = &self.receiver {
            while let Some(ev) = receiver.try_recv() {
                raw.push(ev);
            }
        }
        let mut out = Vec::new();
        for ev in raw {
            match ev {
                WsEvent::Opened => {
                    self.connected = true;
                    self.reconnect_at = None;
                    if let Some(sender) = &mut self.sender {
                        while let Some(msg) = self.pending_out.pop_front() {
                            sender.send(WsMessage::Text(msg));
                        }
                    }
                    out.push(BridgeEvent::Connected);
                }
                WsEvent::Message(WsMessage::Text(text)) => {
                    if let Some(ev) = parse_text(&text) {
                        out.push(ev);
                    }
                }
                WsEvent::Message(WsMessage::Binary(bytes)) => {
                    // Only the newest live-view frame matters when several arrived while the UI
                    // was busy; drop the older JPEG instead of decoding a stale frame.
                    if let Some(pos) = out.iter().rposition(|e| matches!(e, BridgeEvent::Frame(_))) {
                        out.remove(pos);
                    }
                    out.push(BridgeEvent::Frame(bytes));
                }
                WsEvent::Message(_) => {}
                WsEvent::Error(e) => {
                    self.last_error = e.clone();
                    self.connected = false;
                    self.sender = None;
                    self.receiver = None;
                    self.reconnect_at = Some(crate::clock::now_ms() + 1000.0);
                    out.push(BridgeEvent::Disconnected(e));
                    break;
                }
                WsEvent::Closed => {
                    self.connected = false;
                    self.sender = None;
                    self.receiver = None;
                    self.reconnect_at = Some(crate::clock::now_ms() + 1000.0);
                    out.push(BridgeEvent::Disconnected("bridge connection closed".to_string()));
                    break;
                }
            }
        }
        out
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "type")]
enum WireMessage {
    #[serde(rename = "state")]
    State { state: Snapshot },
    #[serde(rename = "frame")]
    Frame {
        #[serde(default)]
        info: Option<LvInfo>,
    },
    #[serde(rename = "result")]
    Result {
        #[serde(default)]
        id: u64,
        #[serde(default)]
        result: String,
        #[serde(default)]
        data: Option<Value>,
    },
    #[serde(rename = "error")]
    Error {
        #[serde(default = "default_error_message")]
        message: String,
    },
}

fn default_error_message() -> String {
    "bridge error".to_string()
}

fn parse_text(text: &str) -> Option<BridgeEvent> {
    match serde_json::from_str::<WireMessage>(text).ok()? {
        WireMessage::State { state } => Some(BridgeEvent::State(Box::new(state))),
        WireMessage::Frame { info } => Some(BridgeEvent::FrameInfo(info)),
        WireMessage::Result { id, result, data } => Some(BridgeEvent::ActionResult { id, result, data }),
        WireMessage::Error { message } => Some(BridgeEvent::Error(message)),
    }
}
