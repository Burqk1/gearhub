<p align="center"><img src="logo/gearhub-badge.png" width="128" alt="GearHub logo"></p>

# GearHub

GearHub is a single-file Windows app that replaces ASUS Armoury Crate and the Corsair iCUE service. It is written in Rust. It runs quietly in the tray, and when opened it shows a window that closely mimics the Armoury Crate interface. Settings are written straight to the devices over USB HID.

Measured difference (details in [Performance](#performance)):

| | Armoury Crate | GearHub (in tray) |
|---|---|---|
| Processes | 24 | 1 |
| Memory (working set) | ~685 MB | ~10 MB |
| Background CPU | ~49 ms/s | ~0.4 ms/s |

> This project was written for the owner's own hardware. Models other than the devices below are not supported and have not been tried.

## Download

**[Download gearhub.exe (latest release)](https://github.com/Burqk1/gearhub/releases/latest/download/gearhub.exe)**

No installer is needed. Download the file and double-click it. All releases are on the [Releases](https://github.com/Burqk1/gearhub/releases) page.

The exe is not code-signed, so Windows SmartScreen may show "Windows protected your PC" on first launch. Click **More info → Run anyway**. You can also [build it from source](#building-from-source).

## Contents

- [Download](#download)
- [Supported devices](#supported-devices)
- [Features](#features)
- [Safety rules](#safety-rules)
- [Installation](#installation)
- [Usage](#usage)
- [Command line](#command-line)
- [File locations](#file-locations)
- [Architecture](#architecture)
- [Interface and ASUS assets](#interface-and-asus-assets)
- [Performance](#performance)
- [Known limitations](#known-limitations)
- [Documents](#documents)
- [License and sources](#license-and-sources)

## Supported devices

| Device | USB ID | Connection | Status |
|---|---|---|---|
| ROG GLADIUS III Wireless AimPoint (mouse) | `0B05:1A72` | 2.4 GHz receiver, usage page `FF01` | Read and write |
| ROG AZOTH (keyboard) | `0B05:1ACE` | ROG OMNI receiver, report ID `0x02` | Read and write |
| ROG DELTA II (headset) | `0B05:1AFA` | Own receiver, report ID `0xCC` | Read and write |
| Corsair H100i PLATINUM (liquid cooler) | `1B1C:0C18` | USB | Status read, fan and pump settings |
| NVIDIA GPU (TUF RTX 3080) | NVML | – | Read only |
| ROG MAXIMUS XI FORMULA (motherboard Aura) | `0B05:18A5` | USB | Interface only (preview) |

## Features

"Verified" means the setting was written to the device, read back, and then restored to its old value. Details of every verification are in [docs/PROTOCOLS.md](docs/PROTOCOLS.md).

### Mouse: GLADIUS III

| Setting | Command | Status |
|---|---|---|
| Profile (1–5) | `51 00` | Verified |
| DPI stage, DPI values, stage colors | `51 31`, `50 02` | Verified |
| Polling rate (125–1000 Hz) | `51 31 04` | Verified |
| Angle snapping | `51 31 06` | Verified |
| Lift-off distance | `51 35` | Verified |
| Sleep timer and low-battery warning | `51 37` | Verified |
| Lighting (logo, wheel, bottom zones) | `51 28` | Verified |
| Button binding: mouse functions | `51 21` | Verified |
| Button binding: multimedia | `51 21` | Verified |
| Button binding: keyboard keys (104 keys) | `51 21` | Verified |
| Save | `50 03` | Automatic after every write |
| Macro binding, angle tuning | – | Not available (see limitations) |

Rebinding the left button is blocked in code. If it changed by mistake, the mouse could no longer click.

### Keyboard: AZOTH (via the OMNI receiver)

| Setting | Command | Status |
|---|---|---|
| 10 lighting effects, speed, brightness, color | `51 2C` | Verified |
| Save lighting | `50 55` | Verified |
| Sleep timer | `51 38` | Verified |
| Low-battery warning | `51 3A` | Verified |
| Power saving mode | `51 39` | Verified |
| OLED built-in animation (6) | `61 00` | Verified (read back with `21 00`) |
| OLED on/off, brightness | `69 00`, `68 00` | Accepted by the device, cannot be read back |
| OLED clock sync | `63 00` | Written, not tested |
| Key remapping | `51 20` | Accepted by the device, cannot be read back |
| Control knob functions | – | Preview (command unknown) |
| Custom OLED image, info banner, music mode | – | Disabled on purpose |

The keyboard does not report key remaps or OLED on/brightness values. GearHub stores them in its own `devstate.txt` after the device accepts them.

### Headset: DELTA II

| Setting | Command | Status |
|---|---|---|
| Light on/off, effect, color, brightness | `51 10`, `51 28` | Verified |
| Sleep timer, low-battery warning | `51 37` | Verified |
| Hardware equalizer (8 bands, AC profiles and presets) | `41 03`, `41 04`, `41 06` | Written, not tested |
| Sidetone | `41 11`, `61 11` | Written, not tested |
| Microphone noise reduction (3 levels) | `41 02`, `41 10` | Written, not tested |

The equalizer runs in the headset's own hardware, so it stays active even when GearHub is closed.

The other audio effects are not in the headset. They run in two audio processing objects (APOs) that Windows loads into its audio engine, installed with the headset's driver:

| Effect | Runs in | GearHub |
|---|---|---|
| Noise Gate (on/off, 0–100) | Fortemedia microphone APO | Verified |
| Perfect Voice (on/off, 0–100) | Fortemedia microphone APO | Written and read back |
| Bass boost, compressor, voice clarity, reverb, virtual surround | Savitech LHDC-X APO | Not yet (needs a 32-bit helper) |

GearHub sets the microphone effects through Fortemedia's own control library (`FMAPOCTLAPI.dll`), the same one Armoury Crate uses. It talks to the "Fortemedia USBAPO Control Service". The library is not in this repository. GearHub reads it from the installed Armoury Crate and keeps a local copy in `%APPDATA%\GearHub\assets\vendor\`, so the effects keep working after Armoury Crate is uninstalled.

The 8 bands Armoury Crate shows (125 Hz – 16 kHz) are bands 2–9 of the device's 10 bands. The 32 and 64 Hz bands are left untouched.

### Cooling: Corsair H100i PLATINUM

- Reads liquid temperature, fan and pump speed.
- Fan curve profiles: Quiet, Balanced, Performance, Full (100%).
- Pump modes: Quiet, Balanced, Extreme.
- Nothing is written to the device while the Corsair service is running. The service writes back its own curve at every start, so GearHub can stop the service and set it to manual start from the Settings page, or restore it.

### Firmware update check

Each device page has a **Firmware Update** tab, and **Settings → Update Center** lists every device with its installed firmware and whether ASUS has published a newer one. GearHub only compares versions. It never downloads, installs or writes firmware.

| Device | Installed version read from | Compared with |
|---|---|---|
| GLADIUS III mouse | `12 00` P4..P6 | `P711_MOUSE_V..` in ASUS's mouse updater |
| GLADIUS III receiver | `12 00` P14..P16 | Not published by ASUS |
| AZOTH keyboard | `12 00` P11..P13 | `M701_KEYBOARD_V..` in ASUS's keyboard updater |
| OMNI receiver | `12 00` P4..P6 (keyboard) | Newest `OMNI_RECEIVER_V..` in either updater |
| DELTA II headset | `12 00` P4..P11 | Not published by ASUS (updates only through Armoury Crate) |

How the check works:

1. GearHub asks ASUS's public support API which firmware updater is published for the model (`GetPDBIOS`).
2. It reads only the last 32 KB of that updater zip, which is the zip's table of contents. ASUS names the firmware files inside by version, e.g. `P711_MOUSE_V03_00_10.bin`.
3. It compares that version with the one the device reports.

The check runs when you open a firmware tab or the Update Center, or press **Check for updates**. It sends only the model name to `www.asus.com` and a range request to `dlcdnets.asus.com`, using Windows' built-in `curl.exe`. To update, use ASUS's "FW update" tool from the device's support page (the **Open ASUS page** button), and quit GearHub from the tray while it runs.

### Other pages

- **Dashboard:** CPU, RAM, disk and GPU usage; GPU temperature, fan, power and clocks; fan mode selection.
- **Devices:** all devices, with the same cards as Armoury Crate.
- **Game Library:** scans the Steam library (`libraryfolders.vdf`, `appmanifest`), lists games with cover art and launches them with `steam://rungameid`.
- **Settings:** start with Windows, start page, rendering style, low-battery notification, Corsair service control.
- **Tray:** left click shows battery levels. A Windows notification appears on low battery (20% and 10%).
- Aura, Scenario Profiles, Macros, Tools, Feature Library and User Center pages exist visually but are previews only.

The app interface is in Turkish, matching the Turkish Armoury Crate it mimics.

## Safety rules

Every packet sent to a device goes through `control::Conn::send` and is checked against an allow-list first. A command not on the list never reaches the device.

- **Common allow-list:** `12 xx` (reads), `50 02`, `50 03`, `50 55`, `51 xx`, `C0 81`.
- **Per-device extra list:** exact 2-byte prefixes. For example, for the headset only `41 02`, `41 03`, `41 04`, `41 06`, `41 10`, `41 11`, `41 20`, `61 11`. For the keyboard, the OLED commands. These are refused on other devices.
- **`50 40` is always forbidden.** On the DELTA II this is a factory reset. It is refused even if it appears in a device's extra list; a unit test checks this.
- **Never written to any device:** firmware, bootloader, DFU, pairing, unpairing, and commands that upload macros or images to device memory.
- Reads are retried on timeout. All writes carry absolute values, so a repeat is harmless.
- When a device is asleep it replies `FF AA`. The interface shows this as "press a key to wake it" and does not write again.

## Installation

### Prebuilt release

Download `gearhub.exe` from the [latest release](https://github.com/Burqk1/gearhub/releases/latest). Every push to `main` also produces a build under **Actions → Build → latest run → `gearhub-windows`** (requires a GitHub login).

### Building from source

Requirements: Windows 10/11 and current stable Rust.

```sh
git clone https://github.com/Burqk1/gearhub.git
cd gearhub
cargo build --release
```

Output: `target\release\gearhub.exe`. The release profile uses LTO and `strip`; it is a single file and needs no installation.

### Permanent setup

1. Copy `gearhub.exe` to `%LOCALAPPDATA%\GearHub\`.
2. Open the app and turn on **Settings → General Settings → Start with Windows**. This adds a `gearhub.exe tray` entry under `HKCU\...\CurrentVersion\Run`.
3. Armoury Crate and the Corsair service try to write to the devices at the same time. Close them while using GearHub.
4. Windows 11 puts new tray icons in the hidden overflow (the **^** arrow), so GearHub can be running without showing on the taskbar. To keep it visible: **Settings → Personalization → Taskbar → Other system tray icons → GearHub: On**.

At logon GearHub waits for the taskbar to be ready before it starts. If the window fails to start, it relaunches itself up to three times. Every start, exit and error is written to `%APPDATA%\GearHub\gearhub.log`.

To update: quit GearHub from the tray, copy the new `gearhub.exe` to the same place and start it again.

## Usage

- `gearhub.exe`: opens the window.
- `gearhub.exe tray`: starts in the tray only. Double-click the tray icon to open the window.

When a device page opens, current settings are read from the device. When you change a setting, the command is sent to the device immediately, read back, and the screen shows the value that was read. If a page has a "preview" note, settings in that section only change in the interface and are not sent to the device.

Devices sleep after about 3 minutes idle. The page is then locked with a warning. Moving the mouse or pressing a key on the keyboard is enough to wake it.

## Command line

For diagnostics and hardware tests. Every write command prints the current value first, then the value read back.

```text
gearhub probe [-v]            Read-only probe of all devices
gearhub batt                  Battery levels
gearhub aio | aio-quiet       H100i status / apply the quiet curve
gearhub fw                    Installed firmware vs. latest published by ASUS (no download)

gearhub mouse read            All mouse settings
gearhub mouse poll <hz>       125 | 250 | 500 | 1000
gearhub mouse snap <on|off>   Angle snapping
gearhub mouse stage <0-3>     Active DPI stage
gearhub mouse dpi <stage> <value>
gearhub mouse light ...       Lighting
gearhub mouse profile <0-4>
gearhub mouse energy <power-off> <low-battery>
gearhub mouse lod <0|1>       Lift-off distance
gearhub mouse buttons         Read button bindings
gearhub mouse bind <source> <target>   Hex codes, e.g. 01E5 0004
gearhub mouse save            50 03

gearhub kb read | raw         Status, power
gearhub kb sleep <id>         0..4 = 1/2/3/5/10 min, 255 = never
gearhub kb lowbat <percent>   0, 10..50
gearhub kb psave <on|off>     Power saving
gearhub kb fx <mode> <slow|normal|fast> <brightness> <r> <g> <b>
gearhub kb anim [0-5]         OLED animation (no argument: read)
gearhub kb oled <on|off>
gearhub kb oledbright <0-100>
gearhub kb bind <source> <target>     Hex; target = source restores
gearhub kb send <bytes...>    Raw packet (subject to the allow-list)
gearhub kb save               50 55

gearhub hs read | audio       Lighting and power / audio settings
gearhub hs sleep <min> | lowbat <percent>
gearhub hs lighton <on|off> | light <mode> <brightness> <r> <g> <b>
gearhub hs eqon <on|off>
gearhub hs eq <10 gains, 0..100>
gearhub hs sidetone <on|off> <0-20>
gearhub hs nr <on|off> <0-2>
gearhub hs mic                Microphone effects (Fortemedia APO)
gearhub hs ng <on|off> [0-100]   Noise Gate
gearhub hs pv <on|off> [0-100]   Perfect Voice
```

Command-line output is only visible when run from a console (cmd, Git Bash).

## File locations

| Path | Contents |
|---|---|
| `%APPDATA%\GearHub\config.txt` | Fan profile, pump mode, start page, rendering style |
| `%APPDATA%\GearHub\devstate.txt` | Values the device cannot report: keyboard key remaps, OLED on/brightness |
| `%APPDATA%\GearHub\battery.txt` | Last known battery levels (for the tray) |
| `%APPDATA%\GearHub\gearhub.log` | Start, exit and error log (rotated at 256 KB) |
| `%APPDATA%\GearHub\acnav-<version>.txt` | Cache of menu icons extracted from Armoury Crate |
| `%LOCALAPPDATA%\GearHub\gearhub.exe` | Recommended install location |

## Architecture

```text
main.rs        Entry point: command line, window or tray
app.rs         eframe app, page state, Windows integration
acpages.rs     Armoury Crate shell: sidebar, Dashboard, Devices, Settings...
devpages.rs    Device pages (mouse, keyboard, headset, OMNI, motherboard, GPU)
acui.rs        AC-style widgets, colors, fonts, image cache
worker.rs      Background thread: owns HidApi, device operations, polling
control/       Device protocols (pure packet builders + unit tests)
  mod.rs       Conn, allow-list, NAK handling
  mouse.rs     GLADIUS III
  keyboard.rs  AZOTH
  headset.rs   DELTA II
hid.rs         hidapi helpers (device lookup, request/response)
aio.rs         Corsair H100i PLATINUM
devices.rs     Battery readings
gpu.rs         NVML (read only)
sys.rs         CPU, RAM, disk
games.rs       Steam library
icons.rs       SVG rasterization (resvg)
images.rs      Device photos and backgrounds
probe.rs       Read-only diagnostics
fwcheck.rs     Firmware update check against ASUS's support API (read-only)
```

The interface never talks to devices directly. It sends a `Cmd` (such as `Cmd::Mouse(MouseOp::Dpi(..))`). The worker opens the device, writes the setting, saves if needed, reads it back and puts the result in the shared `Snapshot`. The interface shows that value on the next frame. This way the value on screen is always the one read from the device.

Packet builders are pure functions and are tested without hardware:

```sh
cargo test
```

## Interface and ASUS assets

The interface mimics Armoury Crate's layout, colors, tabs and Turkish text. Detailed measurements are in [docs/AC_UI_SPEC.md](docs/AC_UI_SPEC.md).

No ASUS images, icons or fonts are in this repository. GearHub reads them at runtime from the Armoury Crate files installed on the computer:

- **App package:** located through the `AppModel\Repository\Packages` registry key. Icons (`CC\Assets\Twentieth\...`), backgrounds and line drawings are read from here.
- **`ArmouryCrate.dll`:** menu icons are extracted from the SVG path data in it.
- **`C:\Program Files (x86)\ASUS\ArmouryDevice\View\<device>`:** device drawings, mouse part highlights and OLED previews (6770 = GLADIUS III, 6789 = AZOTH, 6906 = DELTA II).
- **`ProgramData\ASUS\ROG Live Service\DeviceContent`:** product photos.

While Armoury Crate is installed, GearHub copies the files it uses (about 80 MB) to `%APPDATA%\GearHub\assets` once per Armoury Crate version. After Armoury Crate is uninstalled, the interface reads everything from that copy. The copy stays on your computer. Set `GEARHUB_NO_AC=1` to run GearHub as if Armoury Crate were not installed.

If neither Armoury Crate nor the copy is there, fallback drawings or empty space appear instead; device control is not affected. `.gitignore` excludes all `*.png` files.

## Performance

Measured on 2026-11-28. System: i7-9700K (8 cores, 3.6 GHz), 32 GB RAM, RTX 3080, Windows 11. GearHub 0.9.1, measured with Armoury Crate running at the same time, over the same interval.

### Idle (tray only)

| Metric | Armoury Crate | GearHub |
|---|---|---|
| Processes | 24 | 1 |
| Threads | ~870 | 7 |
| Handles | ~15,900 | ~350 |
| Working set | ~685 MB | avg 9.7 MB, max 11.3 MB (2 min) |
| Private memory (commit) | ~2,313 MB | ~172 MB |
| CPU | ~49 ms/s (0.62% of all cores) | ~0.4 ms/s (0.005%) |

### Other GearHub states

| State | Result |
|---|---|
| Starting in tray (process creation) | ~60 ms |
| Working set with the window open | ~36 MB |
| Window open, Dashboard in front (live data) | ~20 ms/s CPU (0.25%) |
| Working set 10 s after the window closes | ~2 MB (then settles at ~10 MB) |
| Window appearing on second launch | under 100 ms |
| `gearhub.exe` size | 6.9 MB |

### Method

- **CPU:** per-process CPU cycles were counted with `QueryProcessCycleTime` and converted to time using the nominal clock speed. `TotalProcessorTime` was not used, because it samples on the 15.6 ms clock tick and can miss very short work entirely.
- **Memory:** working set sampled once per second. Private memory is `PrivateMemorySize64`.
- **Armoury Crate group:** `ArmouryCrate*`, `asus_framework`, `ROGLiveService`, `LightingService`, `AsusCertService`, `AsusFanControlService`, `AcPowerNotification`, `ArmourySocketServer`, `ArmourySwAgent`, `ArmouryAudioAgent`, `ArmouryHtmlDebugServer`, `GameSDK`.

### Why is private memory larger than the working set?

Most of GearHub's private memory is not its own code but the NVIDIA driver loaded for the OpenGL window. `nvgpucomp64.dll` holds 110 MB, `nvoglv64.dll` 41 MB, and `nvml.dll` (for GPU readings) 23 MB. Three seconds after the window is hidden, GearHub returns these pages to Windows with `K32EmptyWorkingSet`. That is why about 10 MB stays in physical memory while in the tray. When the window opens again, the needed pages are loaded back.

## Known limitations

- **Control knob (AZOTH):** the protocol for the knob's function list was not found. The page is a preview.
- **Macros and custom OLED content:** these upload data to device memory. Not implemented because of the risk of corruption.
- **Headset audio settings:** equalizer, sidetone and noise reduction are not yet verified on hardware.
- **Keyboard key remaps:** the keyboard cannot report its current remaps. Remaps made outside GearHub (for example with Armoury Crate) do not show up in GearHub.
- **Motherboard Aura and ARGB:** interface only. The on-board LEDs need a kernel driver.
- **Firmware updates:** GearHub checks whether one is available but never installs it. Use ASUS's own update tool.
- The app runs on Windows only.

## Documents

- [docs/PROTOCOLS.md](docs/PROTOCOLS.md): packet layout for each device, sources and hardware verification logs.
- [docs/AC_UI_SPEC.md](docs/AC_UI_SPEC.md): Armoury Crate interface measurements, colors and page layouts.

## License and sources

GPL-3.0-or-later.

Protocol details were verified against these open-source projects. The code was written independently:

- [G-Helper](https://github.com/seerge/g-helper) (GPL-3.0): ASUS mouse, keyboard and headset packets
- [liquidctl](https://github.com/liquidctl/liquidctl) (GPL-3.0): Corsair Hydro Platinum
- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB): ASUS Aura USB
- [libratbag](https://github.com/libratbag/libratbag), [HeadsetControl](https://github.com/Sapd/HeadsetControl)

Some AZOTH commands (`51 39`, `51 3A`) were found by examining Armoury Crate's own keyboard SDK and diagnostic logs.

ASUS, ROG, Armoury Crate and Corsair are trademarks of their respective owners. This project is not affiliated with these companies.
