<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo-hero-dark.png" />
    <img src="assets/brand/logo-hero-light.png" width="380" alt="OpenTether" />
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-ffe100?labelColor=1f1f1f" alt="License: MIT" />
  <img src="https://img.shields.io/badge/version-1.0.0-ffe100?labelColor=1f1f1f" alt="Version 1.0.0" />
  <img src="https://img.shields.io/badge/Rust-1.100+-dea584?labelColor=1f1f1f&logo=rust&logoColor=white" alt="Rust 1.100+" />
  <img src="https://img.shields.io/badge/platform-Windows%20·%20macOS%20·%20Linux%20·%20Web-8a8a8a?labelColor=1f1f1f" alt="Platforms" />
</p>

<p align="center">Wireless tethering for cameras that speak PTP/IP — live view, focus, shutter, exposure and automatic photo transfer over Wi‑Fi, with no vendor utility required.</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#first-time-pairing">Pairing</a> ·
  <a href="#getting-photos-onto-the-computer">Transfers</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#project-layout">Project layout</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <img src="assets/screenshots/hero.png" width="920" alt="OpenTether main interface and live view window (demo camera)" />
</p>

<p align="center"><em>Main interface (left) and live view (right, running the simulated demo camera)</em></p>

> **Not affiliated with or endorsed by Nikon.** “Nikon” and camera model names are used only to
> describe compatibility. OpenTether is an independent, open-source project.

## Features

- **Pair directly** with the camera over Wi‑Fi — replaces the vendor wireless transmitter
  utility, with mDNS camera discovery, pairing, manual IP connection and network diagnostics.
- **Live view** (~20–33 fps, 640×360) with histogram, composition grid, highlight warning (zebra),
  shooting info bar, zoom tool, rotate, click-to-focus and an electronic level. Frames come from
  Nikon's `0x9428` Ex header (with automatic `0x9203` fallback) for accurate focus overlays.
- **Accurate focus overlays** — single-point AF box, Auto-area corner brackets, face/eye
  detection boxes, focus-state colours, live AF mode chip and a toggleable AF overlay.
- **Full capture control** — autofocus (press again to cancel), manual focus steps, AE lock,
  shutter release, Bulb/Time start and stop, movie record start and stop, and an app-side
  3/5/10 s self-timer.
- **49 camera settings** across Photo and Video modes: aperture, shutter, ISO, exposure
  compensation, white balance, metering, focus mode, quality, AF area, video format, noise
  reduction, auto-ISO limits and more. See [docs/OPTIONS.md](docs/OPTIONS.md).
- **Automatic downloads** — photos queued by the camera's *Auto send* are transferred over Wi‑Fi
  with a JPEG-only fast path, collision-safe file names, live progress and a recent-files list.
  See [Getting photos onto the computer](#getting-photos-onto-the-computer).
- **Keeps the camera awake** while connected, and pauses/resumes the vendor Windows service when
  it would hold the camera's single connection.
- **Demo mode** simulates a camera (with a clearly marked DEMO viewfinder) so you can explore the
  UI and run tests without hardware.
- **Desktop and web** — the same egui UI runs natively (Windows, macOS, Linux) and in the browser
  via WebAssembly, backed by the native bridge over a local WebSocket.

## Quick start

**Requirements:** stable Rust (tested with 1.100) and a Windows, macOS or Linux desktop toolchain.
The web build additionally needs the `wasm32-unknown-unknown` target and [Trunk](https://trunkrs.dev/).
A camera and computer on the same Wi‑Fi network, with the camera in **Connect to PC** mode.

### Desktop app

```sh
# simulated camera (no hardware needed)
cargo run -p opentether-app -- --demo

# real camera: uses the paired camera from config, or override the host
cargo run -p opentether-app -- --host 192.168.50.60

# optimised build
cargo build --release -p opentether-app
```

| Option | Description |
| --- | --- |
| `--demo` | Use the simulated camera backend. |
| `--host CAMERA_IP` | Connect to a camera at this address. |
| `--port PORT` | Fixed port for the embedded bridge (default: ephemeral). |
| `--bridge-url URL` | Connect to an already running bridge, e.g. `ws://127.0.0.1:8060/ws`. |
| `--version`, `--help` | Print version or usage. |

The main window is ~440×1000; live view opens a separate ~1280×820 window.

### Web app (Trunk + WASM)

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

(cd crates/opentether-app && trunk build --release)
cargo run -p opentether-bridge -- --demo --port 8060 --static-dir crates/opentether-app/dist
# open http://127.0.0.1:8060/   (add --open to launch the default browser)
```

`opentether-bridge` serves the built web UI at `/` and the WebSocket API at `/ws`. Its options are
`--port PORT` (default `8060`), `--demo`, `--host CAMERA_IP`, `--static-dir DIR` (auto-detects
`dist` and `crates/opentether-app/dist`) and `--open`. For iterative UI work, keep a bridge running
and run `trunk serve` in `crates/opentether-app`, then open
`http://127.0.0.1:8080/?ws=ws://127.0.0.1:8060/ws`.

## First-time pairing

Open **Camera → Connection…**, then start the camera's
*Connect to PC → Network settings → Create profile → Connection wizard*. When the camera shows
**Waiting to pair** in OpenTether's discovered-cameras list, press **Pair**. The camera remembers
this computer from then on; future sessions connect with **Connect** or **Connect by IP address**.

<p align="center">
  <img src="assets/screenshots/connection.png" width="300" alt="OpenTether connection, discovery and diagnostics sheet" />
</p>

## Getting photos onto the computer

Turn on the camera's **Connect to PC → Options → Auto send**. Every photo taken with the
camera's own shutter button is queued and downloaded into the destination folder (shown under
*Transfers*). Set **Send file as → JPEG only** for much faster transfers (camera Wi‑Fi manages
roughly 0.5–1.5 MB/s), and keep the matching *Camera Auto send is set to JPEG only* option ticked
in OpenTether.

Photos taken from OpenTether itself (the shutter button or `Space`) are saved to the camera card,
but on the Z 6 (firmware 3.80) the camera does **not** add these remote captures to the auto-send
queue — they are announced with `0x4002` ObjectAdded and cannot be downloaded over Connect-to-PC
mode. OpenTether therefore ignores those announcements; in `--demo` mode a remote shot simulates
a download so the transfer UI can be tested without hardware. Only camera-button shots with
*Auto send* enabled are downloaded automatically.

**Tips**

- If the camera never gets an IP address from your router, give it a static one in the connection
  wizard.
- The camera allows one connection at a time. Quit other tethering/transfer software first — on
  Windows the vendor service `NkPtpEnumWT3` holds the connection while running (OpenTether can
  pause/resume it from the Connection sheet).
- The camera turns Wi‑Fi off when it sleeps. Set **Custom Settings → C3 Power off delay → Standby
  timer → No limit** (or a long value) and leave *Keep camera awake while connected* enabled.

## How it works

OpenTether speaks **PTP/IP** (CIPA DC‑005, TCP port 15740) directly to the camera. It discovers
cameras over mDNS (`_ptp._tcp.local`), pairs by exchanging a GUID while the camera shows its
pairing screen, then opens a command channel and an event channel. Live view, capture, focus and
settings all use standard PTP operations plus Nikon vendor opcodes; transfers read the camera's
auto-send queue with `0x9010` / `0x101B` (with the `0x9431` 64-bit fallback).

The Rust workspace is split so the UI is portable:

```
opentether-core     platform-neutral PTP/IP, discovery, pairing, props/labels, controller state
                    machine, live-view header parsing, transfers, storage, config, diagnostics,
                    demo camera
opentether-bridge   native bridge: owns the camera socket, config, folder picker and OS
                    integration; exposes a local WebSocket API and optional static web UI
opentether-app      egui/eframe UI for desktop and web (WASM); talks only WebSocket
```

The browser cannot open raw TCP to port 15740 or send mDNS UDP, so all camera/OS networking lives
in `opentether-bridge`. On desktop the app embeds the bridge in a thread; on the web a bridge runs
locally and serves the WASM UI same-origin.

Everything learned from the real Nikon Z 6 (firmware 3.80, Connect to PC over Wi‑Fi) is written
down for reuse:

- [docs/PROTOCOL.md](docs/PROTOCOL.md) — transport, discovery, pairing, events, live view and
  transfer quirks, including opcodes that wedge the camera and must never be called.
- [docs/OPTIONS.md](docs/OPTIONS.md) — all 85 advertised Z 6 operations and their status.
- [docs/PROPERTIES.md](docs/PROPERTIES.md) — the complete 279-property inventory and the 49
  settings OpenTether exposes.
- [docs/RUST.md](docs/RUST.md) — bridge WebSocket protocol, configuration, build/test notes,
  hardware verification status, scope and known limitations.

**Scope for v1.0:** 49 exposed settings and the 85-operation map are documented, but some
advanced capabilities are intentionally not exposed: custom Picture Control slot registration UI
(`0x90CC`/`0x90CF`), StartTracking/EndTracking (`0x9424`/`0x9425`), audio meters/timecode from the
Ex header, spot WB, flash/SB operations, LSS/SnapBridge smart-device operations, card browsing
beyond the auto-send queue, and direct connection (camera's own Wi‑Fi AP).

## Project layout

```
crates/                 Rust workspace
  opentether-core/      platform-neutral PTP/IP, discovery, settings, controller, demo camera
  opentether-bridge/    native WebSocket + static-file bridge
  opentether-app/       egui/eframe UI (desktop and WASM)
docs/                   protocol, options, properties and Rust notes
assets/
  brand/                logo, wordmarks, icons
  screenshots/          app screenshots
```

Demo viewfinder photo: Kari Shea (Unsplash), CC0 — see
[`crates/opentether-core/assets/CREDITS.md`](crates/opentether-core/assets/CREDITS.md).

## Tests

```sh
cargo test --workspace
```

31 offline tests cover property descriptor codecs and labels, mDNS parsing, queue/transfer logic
(including JPEG-only and 64-bit fallback), live-view headers (0x9203 and 0x9428 Ex), controller
actions (AF/MF/AE-lock/Bulb/movie), mock PTP/IP transport, pairing, config round-trip and the demo
backend end-to-end. No camera is required. CI runs formatting, clippy and tests on every push.

## Contributing

Issues and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) for development
setup, test commands and coding guidelines. Protocol findings from other Nikon models (or other
PTP/IP cameras) are especially valuable; please include the camera model and firmware version.

## License

OpenTether is free and open source software released under the [MIT License](LICENSE).
