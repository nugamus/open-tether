# Changelog

All notable changes to OpenTether are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions use
[Semantic Versioning](https://semver.org/).

## [1.0.0] — 2026-12-18

First public release — Rust desktop and web app.

### Added

- **Rust workspace** (`crates/`):
  - `opentether-core`: platform-neutral PTP/IP transport, mDNS discovery and pairing, property
    codecs and labels, controller state machine, live-view header parsing (`0x9428` Ex v1/v2 with
    `0x9203` fallback), storage info, transfer queue, config, diagnostics and demo camera.
  - `opentether-bridge`: native bridge owning the camera socket, config, folder picker and OS
    integration, exposed as a local WebSocket API (`/ws`) with optional static web UI serving.
  - `opentether-app`: egui/eframe UI for desktop and browser (WASM) with menus, Photo/Video tabs,
    capture controls, all 49 settings pickers, destination and transfers cards, connection sheet,
    live-view overlays, self-timer, keyboard shortcuts and Help sheets.
- **Tethering features** for Nikon Z 6 (firmware 3.80) over PTP/IP in Connect-to-PC mode:
  - Direct wireless pairing, discovery, manual IP connection, diagnostics and keep-awake.
  - Live view (~20–33 fps, 640×360) with histogram, composition grid, highlight warning (zebra),
    shooting info bar, electronic level, zoom tool, rotate, click-to-focus, AF box, Auto-area
    corner brackets, face/eye detection boxes, AF mode chip and AF overlay toggle.
  - Autofocus with cancel, manual focus steps, AE lock, shutter release, Bulb/Time start-stop,
    movie record start-stop and a 3/5/10 s self-timer.
  - 49 editable camera settings across Photo and Video modes.
  - Automatic download of camera-queued photos (Auto send), JPEG-only fast path, collision-safe
    file names, transfer progress and recent-files list.
  - Simulated camera (`--demo`) for exploring the UI and testing without hardware.
- Documentation for the protocol (`docs/PROTOCOL.md`), the 85 Z 6 operations (`docs/OPTIONS.md`),
  the 279-property inventory (`docs/PROPERTIES.md`) and Rust build/run/API notes (`docs/RUST.md`).
- 31 offline tests (`cargo test --workspace`) covering codecs, queue/transfer logic, actions,
  mock PTP/IP transport and the demo backend end-to-end.
- Project branding (logo and wordmark in `assets/brand/`), app screenshots, MIT license and CI.

[1.0.0]: https://github.com/nugamus/open-tether/releases/tag/v1.0.0
