# OpenTether — Rust / egui app

Wireless tethering for Nikon cameras that speak PTP/IP (target camera: Nikon Z 6, firmware 3.80,
in **Connect to PC** mode over a Wi‑Fi router).

License: MIT (same as the project root).

## Architecture

```
Cargo.toml                     workspace root
crates/
  opentether-core/             platform-neutral PTP/IP, discovery, pairing, props/labels,
                               controller state machine, live-view header, transfers,
                               storage, config, diagnostics, demo camera, unit tests
  opentether-bridge/           native bridge: owns the controller/config/camera socket and
                               exposes a local WebSocket API + static web UI
  opentether-app/              egui/eframe UI for desktop AND web (WASM), talks only WS
```

The browser cannot open raw TCP to port 15740 or send mDNS UDP, so **all camera/OS networking lives
in `opentether-bridge`**. The UI crate (`opentether-app`) never uses `std::net`, `std::fs`,
`std::process` or other native-only APIs; it compiles for `wasm32-unknown-unknown` and uses an
immediate-mode egui layout that also suits mobile sizes. On desktop the app embeds the bridge in a
thread and connects over WebSocket exactly like the browser does. On mobile later the same bridge
runs in-process and the same UI crate is reused.

## Feature scope

Implemented for v1.0:

- PTP/IP transport, init-only hello, event channel + `GetEvent` polling, pairing, mDNS discovery,
  diagnostics, storage info and config (`guid`, `computer_name`, `camera_host`, `camera_name`,
  `camera_guid`, `destination`, `folder`, `auto_connect`, `lv_during_transfer`, `send_jpeg_only`,
  `keep_awake`; unknown keys are preserved).
- Bridge actions: `set`, `af`, `af-cancel`, `afarea`, `mf`, `ae-lock`, `shoot` (including
  Bulb/Time), `record`, `liveview`, `keep-awake`, `destination`, `browse`, `openfolder`,
  `open-photo`, `pair`, `use`, `forget`, `vendor-service`, `disconnect`, `connect`, `discover`,
  `diagnostics`, `quit`.
- UI: menus, Photo/Video tabs, capture strip, all 49 settings pickers, destination and transfers
  cards, connection sheet (discovery scan, pairing instructions, manual IP, diagnostics, vendor
  service), toasts, keyboard shortcuts, Help sheets, and the live-view toolbar with overlays,
  zoom, rotate, click-to-focus, AF box, Ex-header detection overlays, electronic level and
  status chips.
- `0x9428` live-view Ex header parsing (Auto-area corner brackets, detection boxes, face/eye
  indices, electronic level, movie remaining time) with automatic `0x9203` fallback; AF-overlay
  toggle; app-side 3/5/10 s self-timer; keep-awake heartbeat; native desktop window with app icon
  and `--version` flag.
- Discovery carries the fixed camera fields (`name`, `host`, `guid`, `apps`, …); extra mDNS TXT
  keys such as `ver`/`seq` are not exposed by the `DiscoveredCamera` struct.

Not exposed in v1.0: custom Picture Control slot registration UI (`0x90CC`/`0x90CF`),
StartTracking/EndTracking (`0x9424`/`0x9425`), audio meters/timecode from the Ex header, spot WB,
flash/SB ops, LSS/SnapBridge smart-device ops, card browsing beyond the auto-send queue, and
direct connection (camera's own Wi‑Fi AP).

## Build & run — desktop

Requirements: stable Rust (tested with 1.100), Windows/macOS/Linux desktop toolchain.

```sh
# run from the repository root

# simulated camera (no hardware needed), starts an embedded bridge on an ephemeral port
cargo run -p opentether-app -- --demo

# real camera: uses the paired camera from config (or override the host)
cargo run -p opentether-app -- --host 192.168.50.60

# options
#   --port PORT         fixed port for the embedded bridge (default: ephemeral)
#   --bridge-url URL    connect to an already running bridge, e.g. ws://127.0.0.1:8060/ws
```

The main window is ~440×1000; live view opens a separate ~1280×820 window (an egui immediate
viewport on desktop; embedded as a floating window where the backend does not support multiple
viewports, e.g. the browser).

## Build & run — web (Trunk + WASM)

Requirements:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
```

Build the web UI and serve it from the bridge (same-origin `/` + `/ws`, no CORS/mixed-content
issues):

```sh
cd crates/opentether-app
trunk build --release       # debug builds: trunk build
cd ../..
cargo run -p opentether-bridge -- --demo --port 8060 --static-dir crates/opentether-app/dist
# open http://127.0.0.1:8060/  (add --open to launch the default browser)
```

`opentether-bridge` standalone options: `--port PORT` (default 8060), `--demo`, `--host CAMERA_IP`,
`--static-dir DIR` (auto-detects `dist`, `crates/opentether-app/dist`, …), `--open`.

For iterative UI work with `trunk serve`, keep a bridge running separately and pass the WS URL in
the query string (the app defaults to same-origin `ws(s)://<page-host>/ws`, or `?ws=...` to
override):

```sh
cargo run -p opentether-bridge -- --demo --port 8060
cd crates/opentether-app
trunk serve
# then open http://127.0.0.1:8080/?ws=ws://127.0.0.1:8060/ws
```

## Bridge WebSocket protocol

`GET /ws`:

- Client → server text JSON action:
  `{"type":"action","id":1,"action":"set","args":{"key":"iso","value":800}}`
- Server → client text JSON:
  - `{"type":"state","state":{...}}` — snapshot pushed ~5×/s and immediately on connect.
    Fields: `status`, `message`, `camera`, `host`, `paired`, `settings` (49 setting views with
    `options` and label), `lv`, `fps`, `recording`, `bulb`, `destination`, `folder`, `last_saved`,
    `recent`, `queued`, `lv_info`, `storage`, `transfer`, `lv_during_transfer`, `send_jpeg_only`,
    `keep_awake`.
  - `{"type":"result","id":1,"result":"ok","data":...}` — action result string (`ok`, error text
    or camera-refusal text like `camera refused (0x200F)`; `data` is present for `discover` and
    `diagnostics`).
  - `{"type":"frame","info":{...}}` — live-view header info, immediately followed by a binary
    WebSocket message containing the raw JPEG frame.
- Actions: `set`, `af`, `af-cancel`, `afarea {x,y}`, `mf {direction,amount}`, `ae-lock {on}`,
  `shoot {af}`, `record`, `liveview {on}`, `keep-awake {on}`, `destination {destination?, folder?,
  lv_during_transfer?, send_jpeg_only?}`, `browse`, `openfolder`, `open-photo {name}`, `pair
  {host}`, `use {host}`, `forget`, `vendor-service {running}`, `disconnect`, `connect`,
  `discover`, `diagnostics`, `quit`.

## Configuration

`opentether-core::Config` reads/writes `%APPDATA%/OpenTether/config.json` on Windows (standard
user config dir elsewhere via the `directories` crate) with the keys `guid`, `computer_name`,
`camera_host`, `camera_name`, `camera_guid`, `destination`, `folder`, `auto_connect`,
`lv_during_transfer`, `send_jpeg_only` and `keep_awake`. Unknown keys are preserved in the JSON.
Demo mode never overwrites the config file and does not persist its demo host/name.

## Offline tests

```sh
cargo test --workspace
```

`opentether-core` has 31 offline tests (codec/label/queue/action regressions plus transport and
demo integration tests):

- property descriptor codecs (enum/string/range forms), encode/decode round trips, all 49 setting
  labels (release mode, quality ★ variants, AF area, Picture Control, Active D-Lighting, ISO auto
  max/min shutter, movie screen sizes, etc.) and StorageInfo parsing with the Z 6 padding byte
- mDNS query packet + TXT response parsing (`apps=PAIR`, name/serial trimming)
- queue dedupe across event channels, JPEG-only RAW+JPEG handling, remote-shot window
- event handling (movie started/interrupted/complete, storage change → shots remaining, prop
  changed)
- transfers: `0x9010` record parsing, `0x101B` chunking, 64-bit `0x9431` fallback and >4 GiB
  offsets, `_1` collision suffix
- actions: live-view header parsing (incl. AF box/rotation/focus), AF area, MF flags/errors,
  autofocus cancel (real concurrent cancel), Bulb/Time start/stop via `0x920C(1084, cs)`, movie
  ApplicationMode (`0xD1F0`) + live-view + `0xD0A4` prohibition reporting, AE lock, `0xA200`
  bulb-release busy treated as busy, remote-shot window
- real PTP/IP transport against an in-process mock camera: init framing/InitCmdAck, event channel
  `InitEvtReq/Ack`, ProbeReq→ProbeResp, EVENT dispatch, phase-2 data-out (`START_DATA`/`END_DATA`)
  and `DATA` data-in, init-only `hello`, and the pairing op sequence `1001,1002,952B,935A,1003`
- demo backend end-to-end: connect, 49 settings, read/write, live view frames, AF box movement,
  AE lock, MF/AF, movie record start/stop, simulated download into recent list, disconnect/connect

## Hardware status

Verified against the real Z 6 (fw 3.80, `192.168.50.60`, Connect to PC over Wi‑Fi) through the
real bridge WebSocket API and the desktop app (camera in **video** selector, AF-F):

- connect via existing config (init-only hello + GetDeviceInfo + OpenSession), 49 settings read
  (selector auto-followed to the Video tab), storage info (`NIKON Z 6   [Slot 1]`, 4322–4323
  objects) and battery read
- live view with the lens uncovered: visible frames ~18 KB, 640×360 JPEG, whole-image 6048×3400,
  AF box 285×308 at (3024, 1700), 24.9–32.5 fps; overlays, AF box, rotation, zoom tool and
  click-to-focus rendered in the desktop app
- AE lock on/off (`0x9426` → `0xD105` ON/OFF) verified
- setting write/read: exposure compensation `0` → `-1000` (`-1.0`) → restored `0` (`0.0`)
- AF area: with `m_af_area` set to Single (temporarily, restored to Auto), `0x9205(1500,1200)`
  returned `0x2001` and the live-view AF box moved from (3024,1700) to (1458,1132)
- AF with a visible subject: `0x90C1` returned focused and the live-view header focus state became
  `match` (AF box green); live view ran at 18–26 fps with ~18–19 KB 640×360 frames
- live-view orientation: the header `rotation` hint (1 = 90° CCW) is applied automatically on top
  of the manual rotate buttons, so the displayed frame and AF overlay line up with the camera's
  own display
- Live view now uses **0x9428 GetLiveViewImageEx** (512-byte v1 / 1024-byte v2 header; SnapBridge
  `b8.java` layout) with automatic fallback to 0x9203. The Ex header exposes `afNumber` (offset
  44), `afMode` (43: 0 other, 1 facial, 2+ auto-area) and up to 42/96 detection boxes at offset
  48; in Auto-area AF these are the boxes the camera shows while focusing/half-pressing the
  shutter. They are drawn inside the four red corner brackets (latched briefly so they don't
  flicker) in the focus-state colour (red-orange → green on match).
- AF overlay follows the camera mode (verified against the Z 6 LCD via scrcpy + phone camera and
  the SnapBridge `a8.java`/`b8.java` live-view parsers):
  - **Single / Dynamic / Pinpoint / Wide-S / Wide-L**: draw the header AF box (red-orange
    `#ff5a2a` while searching/unknown, red on deviated, green `#3cff6a` when focus matches),
    matching the camera's red square/wide rectangle that turns green on focus;
  - **Auto-area AF**: draw the four faint red corner brackets (`#ff5a2a`) of the 90 % AF-coverage
    frame (no stale single-point square, no grid) plus any face/eye detection boxes from the
    header's 35-area list (`facial_recognition_number` at offset 70, amber in AF-C / green on
    lock), matching the camera LCD; header fields `selected_focus_area` (36), `af_mode` (69) and
    `af_facial_index` (71) are parsed too;
  - a top-right chip shows the live focus / AF-area mode (e.g. `AF-C · AF area Auto`);
  - the electronic level (angle/roll from the Ex header) is drawn as a small horizon circle with
    degrees, and the info bar shows movie remaining time (`29m59s · fps`) in video mode.
  - the **AF** button in the live-view toolbar toggles the focus UI overlay (AF box, Auto-area
    corner brackets, detection boxes and the fading click-focus marker) on/off; click-to-focus
    itself keeps working. Verified against the Z 6 in Photo mode: Auto-area AF reports
    `af_mode=2`, `af_number` 1–3 and the detection boxes are drawn green/amber inside the four
    corner brackets.
  - **self-timer**: the capture row has a `TIMER` button cycling Off → 3 s → 5 s → 10 s (like
    SnapBridge's remote self-timer, which decompilation shows is app-side, not a camera
    property). In Photo mode pressing the shutter/`Space` starts an app-side countdown shown on
    the shutter button and as a large countdown over live view; pressing again cancels. The
    remote release (`0x9207`) is sent only when the countdown reaches zero. In Video mode the
    timer button is ignored and recording starts immediately. Verified on the real Z 6: 3 s
    countdown fired the remote shutter and 10 s countdown cancelled cleanly.
  - SnapBridge's 0x90C2 ChangeCameraMode wrapper around live view was tried and reverted: it is
    not needed in Connect-to-PC mode and toggles the camera's PC/LCD state. Power zoom actions
    (0x941E) are not advertised by the Z 6; smart-device features (Bluetooth/LSS/clock/location,
    card browsing/downloads beyond the auto-send queue, 0x9520–0x9522, firmware/WMA) are not
    available in Connect-to-PC mode; spot WB 0x9402–06 is blocked (0x200F/0xA004).
- keep-awake: with live view off, the camera stayed connected through 57 s idle (heartbeat every
  10 s) and resumed live view immediately
- movie record: `record` started (`recording=true`, header `movie_recording=1`,
  remaining 1799000) and stopped cleanly (`recording=false`), ApplicationMode restored
- MF: `0x9204` returned `0x2019` in AF-F video mode and `0xA004` after temporarily setting
  `m_focus=MF` (restored). Remote shutter `0x9207` in the video selector returned `0xA202`; the
  Video tab uses `record` (`0x920A`/`0x920B`).
- auto-send transfer was verified on hardware at the protocol level: a camera-button shot with
  *Auto send* enabled produced `Z61_2312.JPG` (10.1 MB) at 0.88 MB/s via `0x9010`/`0x1008`/`0x101B`.
  Remote shots from the app (`0x9207`) are saved to the card but are **not** queued by the Z 6
  (announced with `0x4002` ObjectAdded only), so `0x9010` must never be called when the queue is
  empty. The Rust transfer path is covered by unit/mock tests and demo mode.

Graceful shutdown: dropping `Controller`/exiting the bridge now sends
EndMovie/restore ApplicationMode/EndLiveView/CloseSession if still connected. The UI was polished
with painted tab/overlay icons and hover states, accent check boxes, right-aligned card actions,
shadows on flyouts/toasts, an image-anchored histogram and a fading focus marker.

```sh
cargo run -p opentether-app -- --host <camera-ip>
# or headless bridge for the browser:
cargo run -p opentether-bridge -- --host <camera-ip> --static-dir crates/opentether-app/dist
```

## Keeping the camera awake

The Z 6 drops off Wi‑Fi when it enters standby. Two complementary measures:

1. **Camera setting (most reliable):** on the camera set
   **Custom Settings → C3 Power off delay → Standby timer → No limit** (or a long value such as
   30 min). The default standby timer is short, and when the camera sleeps it turns its Wi‑Fi off,
   so no computer can reconnect until it is woken again (half-press the shutter or re-open
   *Connect to PC*).
2. **OpenTether keep-awake (on by default):** while connected, the controller keeps the PTP/IP
   session open, polls events every 250 ms, and — with live view off — sends a lightweight
   heartbeat (`GetDeviceInfo` + `DeviceReady`) every 10 s. This is configurable in
   **Connection → Camera sleep → Keep camera awake while connected** (config key `keep_awake`,
   default `true`). When OpenTether is closed the session ends and the camera's own standby timer
   applies again; the app auto-reconnects every 3 s once the camera is reachable again.

## Implementation notes / deviations

- **egui/eframe 0.38** uses the UI-first `App::ui(&mut Ui, &mut Frame)` API and `egui::Panel`
  (not the older `TopBottomPanel`/`update(ctx)` API). The UI avoids `std::time::Instant`
  (unimplemented on `wasm32-unknown-unknown`) via a small `clock` module (`performance.now()` on
  web, `SystemTime` natively).
- The UI uses compact text labels (`Hist`, `Grid`, `Zebra`, `Info`, `AF`, `Zoom`, `↺`/`↻`,
  `−`/`+`) and painted controls; the dark compact panel theme lives in `opentether-app/src/theme.rs`.
  The capture row includes the self-timer button and countdown badge.
- Live view is drawn with a pure-Rust `image` JPEG decoder and egui textures; histogram, zebra,
  grid, info bar, AF box (white/deviated red/match green), click-to-focus (whole-image
  coordinates), detection boxes, electronic level and zoom-tool are computed in the UI.
- **UI responsiveness / scrolling**: on native builds live-view JPEG decode, rotation and
  histogram/zebra analysis run on a dedicated `opentether-lv-decode` background thread (latest
  frame only, stale frames are dropped), and the UI thread only uploads the finished texture.
  State snapshots are shared via `Rc` instead of cloned per frame, WebSocket text messages are
  deserialised directly without intermediate `serde_json::Value` clones, frames queued between UI
  passes are coalesced to the newest one, live-view frames wake the UI through the decode worker
  instead of a constant 10 Hz polling timer, and the `dev` Cargo profile optimises dependencies
  (`image`/zune-jpeg was ~33 ms per 640×360 frame in an unoptimised debug build vs ~1.5 ms
  optimised). Measured idle CPU with live view running at 25 fps dropped from ~5.0 s per 5 s
  (one core saturated) to ~0.6 s per 5 s. The web/WASM build keeps the synchronous decode path
  (no threads) but benefits from the optimised dependency profile as well.
- Desktop opens live view in a separate native viewport; on the web it is embedded by egui as a
  floating window with a responsive two-row toolbar at narrow widths (mobile-friendly).
- Demo camera implements the same `CameraOps` trait and PTP descriptor encodings as the real
  camera, including hidden `0xD1F0`/`0xD0A4` so movie start/stop exercises the real
  ApplicationMode flow; it adds Bulb/Time entries to the demo shutter list and simulates an
  11 MB download on remote shoot so those UI paths are testable without hardware.
- Not exposed in v1.0: custom Picture Control registration UI (`0x90CC/0x90CD/0x90CE/0x90CF`),
  StartTracking/EndTracking (`0x9424/0x9425`) buttons (AE lock is implemented), audio
  meters/timecode from the Ex header, spot WB, flash/SB ops, LSS/SnapBridge smart-device ops,
  card browsing beyond the auto-send queue, and direct connection (out of scope).
- Folder picker uses PowerShell FolderBrowserDialog on Windows and `zenity` if present on Linux;
  opening folders/photos uses `cmd /C start` / `open` / `xdg-open` through the bridge. Non-Windows
  hosts degrade gracefully (`cancelled` / error toast).

## Mobile readiness

`opentether-app` contains no native-only APIs and builds for `wasm32-unknown-unknown`; its widgets
are immediate-mode, touch-sized (60 px settings tiles, 36–48 px controls), and the live-view
toolbar collapses to two rows on narrow screens. For Android/iOS later, the plan is to compile
the same `opentether-app` with eframe's `android-native-activity` (cargo-apk) / iOS `wgpu`
support and run `opentether-bridge` (tokio + `opentether-core`) in-process, feeding
`App::new` a `ws://127.0.0.1:<port>/ws` URL. No mobile binaries are shipped yet.
