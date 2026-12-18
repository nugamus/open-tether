//! OpenTether core: PTP/IP transport, discovery, pairing, property codecs and labels,
//! the controller state machine, live-view header parsing, transfer queue and demo backend.
//!
//! This crate is platform-neutral Rust (desktop/server side). The egui UI crate does not
//! depend on it directly; it talks to `opentether-bridge` over WebSocket.

pub mod camera;
pub mod config;
pub mod controller;
pub mod demo;
pub mod diagnostics;
pub mod discovery;
pub mod lv;
pub mod props;
pub mod ptpip;
pub mod storage;

#[cfg(test)]
mod tests;

pub use camera::{CameraOps, Connector, EventSink, OpResult, PtpipCamera, RealConnector};
pub use config::Config;
pub use controller::{Controller, Snapshot};
pub use lv::LvInfo;
pub use props::{PropDesc, PropValue, SettingView};
pub use storage::StorageInfo;
