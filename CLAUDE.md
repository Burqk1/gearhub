# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

GearHub is a single-binary Windows (Rust, eframe/egui) replacement for ASUS Armoury Crate and Corsair iCUE. It runs in the tray and writes settings directly to the owner's own devices over USB HID: ROG GLADIUS III mouse, ROG AZOTH keyboard (via OMNI receiver), ROG DELTA II headset, Corsair H100i PLATINUM AIO, plus read-only NVIDIA GPU stats (NVML). Only those exact devices are supported. The app UI copies Armoury Crate's layout and Turkish text, so in-app strings and error messages are Turkish (ASCII-transliterated in error strings, e.g. `"cihaz bulunamadi"`). Everything on GitHub (README, docs, CLAUDE.md, commit messages, release notes) is in English.

## Commands

```sh
cargo build --release          # target/release/gearhub.exe (LTO, strip, panic=abort)
cargo test                     # packet builder / allow-list unit tests, no hardware needed
cargo test allow_list          # run a single test by name filter
cargo test control::mouse      # run one module's tests
```

CI (`.github/workflows/build.yml`, windows-latest) runs `cargo test --release` and `cargo build --release` on every push to `main` and uploads the exe as an artifact. Pushing a `v*` tag (e.g. `git tag v0.9.1 && git push origin v0.9.1`) also publishes a GitHub Release with `gearhub.exe` attached; the README download link points at `releases/latest/download/gearhub.exe`. Keep the tag in sync with `version` in `Cargo.toml`. Windows-only; no lint config beyond default rustc/clippy.

Running: `gearhub.exe` opens the window, `gearhub.exe tray` starts tray-only. A named mutex (`main.rs`) makes a second launch show the running window instead of starting another instance. The CLI subcommands (`probe`, `batt`, `aio`, `mouse ...`, `kb ...`, `hs ...`, full list in README "Command line") are the hardware test harness: each write prints the current value, then the read-back value. Output only shows when launched from a console.

The `.bat` files stop/restart `CorsairService` (it overwrites the AIO curve while running) around `gearhub aio` / `aio-quiet`.

## Architecture

- **UI never touches HID.** `app.rs` / `acpages.rs` / `devpages.rs` send a `worker::Cmd` (e.g. `Cmd::Mouse(MouseOp::Dpi(..))`) over a channel. `worker::run` (background thread, owns the `HidApi`) opens the device, writes, saves if needed, **reads the value back**, and stores it in the shared `Snapshot` (`Arc<Mutex<..>>`), then requests a repaint via the stored `egui::Context`. The screen always shows the device's read-back value, never the requested one. Keep this flow when adding settings.
- **`control/`** holds device protocols as pure packet builders/parsers (unit-tested) plus `Conn`. `hid.rs` handles device discovery (`Target`: VID/PID/usage page/interface) and `Framing` (report ID, write length).
- **Safety gate: every packet goes through `control::Conn::send` → `check_allowed_for`.** Common allow-list: `12 xx`, `50 02`, `50 03`, `50 55`, `51 xx`, `C0 81`. Per-device extras are exact 2-byte prefixes attached via `Conn::with_extra` (e.g. headset `41 xx`/`61 11`, keyboard OLED commands). `50 40` (DELTA II factory reset) is refused unconditionally and a test asserts it. Never add firmware/bootloader/DFU/pairing/macro-or-image-upload commands. Any new opcode must be added to the relevant device's extra list deliberately, not to the common list.
- Device replies: `FF AA` = NAK / device asleep (`control::is_nak`); the UI shows "wake the device" and does not retry. Timeouts are retried because all writes carry absolute values. Parse replies with `control::at` / `rgb_at` (errors on short replies, no panics). Offsets are payload offsets: P0 = first byte after report ID (G-Helper `packet[n]` = our `P(n-1)`).
- Mouse settings require `50 03` save after writes; keyboard lighting uses `50 55`. Left mouse button remapping is blocked in code on purpose.
- Values the device cannot report back (keyboard key remaps, OLED on/brightness) are persisted by GearHub in `%APPDATA%\GearHub\devstate.txt` after the device accepts them. Other state: `config.txt` (`config.rs`), `battery.txt` (tray battery cache), `acnav-<ver>.txt`.
- Corsair AIO (`aio.rs`): separate protocol (sequence byte + CRC-8), full cooling state sent on every write. Do not write while `CorsairService` runs (`worker::corsair_running`).
- **No ASUS assets in the repo** (`.gitignore` excludes `*.png`). `images.rs`, `icons.rs` (resvg) and `acui.rs` load icons, backgrounds and device art at runtime from the installed Armoury Crate package/`ArmouryCrate.dll`/`ArmouryDevice\View`. Missing files must fall back gracefully.
- Firmware update check (`fwcheck.rs`, `Cmd::Firmware`): the worker reads versions from `12 00` (offsets in `docs/PROTOCOLS.md`), then a spawned thread queries ASUS's `GetPDBIOS` API and reads only the last 32 KB of the updater zip to get image versions from file names (`P711_MOUSE_V03_00_10.bin`). Results live in `Shared::fw`, not `Snapshot`, because the worker republishes its own `Snapshot` and would overwrite them. HTTP goes through Windows' `curl.exe` (no HTTP crate). It must never download or flash firmware.
- DELTA II microphone effects (`micfx.rs`, `Cmd::MicFx`) are not HID: they go through Fortemedia's `FMAPOCTLAPI.dll` (vendor library, loaded at runtime from AC or the `%APPDATA%\GearHub\assets\vendor` copy) to the Fortemedia APO service. The Savitech headset-sound effects need a 32-bit helper (engine DLL is x86 only); see `docs/PROTOCOLS.md`.
- Memory: when the window hides, `app.rs::trim_when_hidden` calls `K32EmptyWorkingSet` after a delay (tray target ~10 MB). Avoid background work that keeps the hidden process busy. Tray/show events have to wake the hidden window (`wake_window`).

## Docs to consult

- `docs/PROTOCOLS.md`: byte layouts per device, pinned upstream sources (G-Helper, liquidctl, OpenRGB, libratbag), hardware verification log. Update it when adding or verifying a command.
- `docs/AC_UI_SPEC.md`: Armoury Crate UI measurements, colors, page layouts.
- README feature tables track each setting's status ("Verified" = written, read back, and restored on real hardware vs. "Written, not tested"). Keep them accurate.
