# Contributing to OpenTether

Thanks for helping make open wireless tethering better! Bug reports, protocol findings, UI polish
and documentation fixes are all welcome.

## Project layout

```
crates/                 Rust workspace
  opentether-core/      platform-neutral PTP/IP, discovery, settings, controller, demo camera
  opentether-bridge/    native WebSocket + static-file bridge around the core
  opentether-app/       egui/eframe UI (desktop and WASM)
docs/                   protocol, options and property maps
assets/                 logo and screenshots
```

`docs/PROTOCOL.md` records every hardware-verified PTP/IP detail — read it before changing
protocol code, and note any new findings there.

## Before you start

- **No camera needed.** The workspace ships a simulated camera (`--demo`) and an offline test
  suite. Only change hardware-tested opcode sequences with a matching note in
  `docs/PROTOCOL.md` / `docs/OPTIONS.md`.
- **One connection at a time.** A real Nikon camera accepts a single PTP/IP client. Quit other
  tethering software first.
- **Never commit captured camera data or vendor binaries.** `research/` is local-only and
  gitignored.

## Development setup

Requires stable Rust (tested with 1.100).

```sh
cargo test --workspace                       # offline tests (31)
cargo run -p opentether-app -- --demo       # desktop UI, simulated camera
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
```

Web build (WASM + Trunk):

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
(cd crates/opentether-app && trunk build --release)
cargo run -p opentether-bridge -- --demo --port 8060 --static-dir crates/opentether-app/dist
# open http://127.0.0.1:8060/
```

On Linux, building the desktop app needs the usual eframe/winit system libraries (`libgtk-3-dev`,
`libxkbcommon-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`).

## Coding guidelines

- Keep `opentether-core` platform-neutral and `opentether-app` free of native-only APIs
  (`std::net`, `std::fs`, `std::process`) so the UI keeps compiling for WASM and mobile.
- Serialise PTP/IP operations; never block the UI thread; surface PTP response codes in errors.
- Add a test for every protocol, codec or controller behaviour change. Use the demo/mock backend
  rather than hardware in tests.
- Preserve the existing config keys (`%APPDATA%/OpenTether/config.json`) and the bridge WebSocket
  protocol unless the change is intentional and documented.
- Match the existing style (`cargo fmt`, max width 110) and keep UI colours/sizes in the theme
  rather than hard-coded.

## Pull requests

1. Fork the repository and create a topic branch.
2. Keep the change focused; update docs (`README.md`, `docs/`, `CHANGELOG.md`) with it.
3. Make sure `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets` and
   `cargo test --workspace` pass.
4. Describe what changed, why, and how you tested it (demo, unit tests, or real camera model and
   firmware).

By contributing you agree that your contributions are licensed under the MIT License.
