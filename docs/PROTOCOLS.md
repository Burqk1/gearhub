# Device protocols (implementation notes)

Written from the public sources below; our Rust code is an independent
implementation. P0 = first byte after the HID report ID.

Sources (pinned): liquidctl `292dc56136` (GPL-3.0+) hydro_platinum.py ·
OpenRGB `9c8911c688` (GPL-2.0+) AsusAuraUSBController · G-Helper `f4b1435fec`
(GPL-3.0) Peripherals · libratbag `1aec93b2f8` (MIT) asus.c.

## FORBIDDEN
Only the opcodes listed here may ever be sent. Never send firmware/bootloader
commands. ASUS: allowed = `12 xx` (reads), `50 02`, `50 03`, `50 55`, `51 xx`,
`C0 81`. **`50 40` on Delta II = factory reset — never send.** Corsair
lighting-enable packets only verbatim.

## Verified on the owner's PC (2026-11-28, read-only probe)
| Device | Collection used | Result |
|---|---|---|
| Gladius III WL AimPoint 0B05:1A72 | if0, UP FF01, unnumbered, write 65 | `12 07`, `12 00`, `12 04 00/02` OK |
| Azoth via OMNI 0B05:1ACE | if2, UP FF00, report 0x02, write 64 | `12 01`, `12 00` OK |
| Delta II 0B05:1AFA | if3, UP FF00, report 0xCC, write 64 | `12 07`, `12 08` OK |
| Aura ARGB 0B05:18A5 | if0, UP FF72, report 0xEC, write 65 | `EC 82` → AULA2-S433-0101, `EC B0` → 4 headers |
| H100i Platinum 1B1C:0C18 | if0, UP FF00 | found; not queried yet (Corsair.Service running) |

## Corsair H100i Platinum (1B1C:0C18)
- Unnumbered 64-byte reports; every write is followed by one 64-byte read; drain before write.
- P0=`3F`, P1=`(seq<<3)|low3` (seq 1..31 cycling), P2=command (cooling), P63=CRC-8 (poly 0x07, init 0, no reflect) over P1..P62. Reply CRC over P1..P63 == 0.
- Status: low3=0, P2=`FF`. Liquid °C = P8 + P7/255; fan1 duty P14 rpm LE P15..16; fan2 duty P21 rpm P22..23; pump duty P28 rpm P29..30.
- Set cooling (full state every time): low3=0, P2=`14`, P3..P10=`00 FF 05 FF FF FF FF FF`; fan1 mode P0x0B duty P0x10; fan2 mode P0x11 duty P0x16 (mode 0 curve, 2 fixed; duty=round(pct*2.55)); pump P0x17 (0 quiet,1 balanced,2 extreme); P0x1D=7; fan1 curve P0x1E..0x2B, fan2 P0x2C..0x39 (7×(°C, duty)), monotonic, failsafe (60°C,100%).
- Lighting: 24 LEDs, BGR, packets low3=4/5/6 (20 LEDs each, data at P2); enable packets low3=1/2/3 sent verbatim once after init (see liquidctl L333-340).
- Re-initialise (set cooling) after every power-on / resume.

## Gladius III Wireless AimPoint (1A72 dongle / 1A70 wired)
- if0 UP FF01, unnumbered, 64-byte payload; reply echoes P0..P1; `FF AA` = NAK/asleep. 300 ms timeout, 3 retries.
- Reads: `12 07` battery (P4 %, P5 power-off, P6 low-bat %, P9 charging) · `12 00` (P10 profile, P11 DPI stage, FW dongle P16.P15.P14) · `12 04 02` DPI u16 LE at P4+4i (dpi = v*50+50) · `12 04 03` stage colors RGB at P4+3i · `12 04 00` (P12&7 polling 0..3=125/250/500/1000, P14 debounce, P16 angle snap, P18..19 angle tune) · `12 06` (P7 lift-off) · `12 03 <zone>` lighting.
- Writes: profile `50 02 <0..4>` · stage `51 31 09 00 <1..4>` · DPI `51 31 <stage> 00 <lo> <hi> R G B` · polling `51 31 04 00 <0..3>` · debounce `51 31 05 00 <0..7>` · angle snap `51 31 06 00 <0/1>` · lift-off `51 35 FF 00 FF <0/1>` · lighting `51 28 <zone> 00 <mode> <bright> R G B <dir> <rand> <speed>` · energy `51 37 00 00 <off> 00 <lowbat>` · **save `50 03`**.

## Azoth via OMNI receiver (0B05:1ACE)
- Keyboard collection: if2 UP FF00, report ID 0x02, 64 bytes incl. ID (63 payload). Mouse collection UP FF01 report 0x03. Receiver UP FF02(?) report 0x01: `01 A0 00 00` lists paired PIDs.
- Reads: `12 01` battery (P5 %, P8 charging) · `12 00` (P10 profile 1..6 where 6=0, P9 effect, F1=direct).
- Writes: profile `51 00 00 00 <p>` · effect `51 2C <mode> 00 <speed> <bright%> <colormode> <dir> 02 RGB1 RGB2 RGB3` · per-key `C0 81 <n> 00 (led R G B)×n` (≤14 over OMNI) · save lighting `50 55` · energy `51 37 00 00 <lowbat>`, `51 38 00 00 <off>`.

## Delta II (0B05:1AFA)
- if3 UP FF00, report 0xCC, 64 bytes; echo P0..P1; `FF AA` NAK.
- Reads: `12 07` (P4 sleep, P5 battery %, P6 low-bat) · `12 08` charging P4 · `12 03`/`12 13` lighting.
- Writes: lighting `51 28 00 00 <mode1-5> <bright> R G B` · light on/off `51 10 00 00 01/00` · EQ `41 03/04/06` · sidetone `41 11`, `61 11` · energy `51 37 00 00 <sleep> <lowbat> <prompt>`. **Never `50 40`.**

## Aura addressable ARGB (0B05:18A5)
- Report 0xEC, 65-byte buffer incl. ID. `EC 82` FW string; `EC B0` config table (table[2] = header count; LED count not reported).
- Effect `EC 3B <ch> 00 <mode> R G B` (0 off,1 static,2 breathing,…,0xFF direct); direct `EC 40 <ch|flags> <offset> <n≤20> RGB×n` (0x80 apply on last packet, 0x10 offset>255). Save `EC 3F 55` unconfirmed on 18A5.

## Findings from static inspection of installed Armoury Crate (read-only, 2026-11-28)
- Real protocol code lives in native HAL DLLs (`C:\Program Files\ASUS\Aac_Keyboard\AacKbHal_x64.dll`, `Aac_Mouse\AacMouseHal_x64.dll`, `AacHeadSet\AacAudioHal_x64.dll`); the *SDK.dll files are front-ends.
- AC talks to the Azoth-through-OMNI on usage pages FF02 (main) + FFC2 (events); native Azoth uses FF00/FFC0. Report ID taken from the collection's output caps. (We use G-Helper's FF00/report 0x02 path, verified working.)
- Mouse: UP FF01 main + FFC1 events. DPI stored as index v = DPI/50 − 1 (matches our decode). Battery logged as % + mV.
- Delta II: output reports (HidD_SetOutputReport), ID 0xCC; `12 00 00 00` FW, `12 00 00 01` headset linked, `12 07` power (P5 = %), `12 08` charging, unsolicited `12 09 00 00 <bat%>`.
- Capability ranges (caps.json): Azoth polling 1000–8000 Hz, debounce 15–50 ms step 5, sleep ids 0–4 (1/2/3/5/10 min, 255 off), 5 profiles; Gladius DPI 100–36000 step 50, polling up to 1000 Hz (8000 with OMNI booster), 3 zones; Delta II EQ 8 bands, sidetone 0–20, LED modes 1–5, brightness 0–100 step 5.
- AVOID: anything in KbFWUpdate/MsFWUpdate/HsFWUpdate, ArmouryUpdate/LiveUpdate, dongle reset/pair/unpair, WriteMacroFlash.

## Hardware verification log: GLADIUS III setters (2026-11-28)

Each was tested on the real mouse (1A72 dongle, 2.4 GHz) as write → read back → restore. Readback used the matching `12 xx` query.

| Setter | Packet | Result |
|---|---|---|
| Polling rate | `51 31 04 00 <0..3>` | 1000→500→1000 Hz read back correctly. The write applies immediately; `50 03` is not needed before the readback. |
| Angle snapping | `51 31 06 00 <0/1>` | off→on→off OK |
| DPI stage | `51 31 09 00 <1..4>` | 3→2→3 OK |
| DPI value | `51 31 <st-1> 00 lo hi R G B` | stage 3 1100→1150→1100 OK. Stage colours were preserved because they are read first. |
| Lighting (zone 0, static) | `51 28 00 00 ...` | blue→red→blue OK |
| Profile | `50 02 <0..4>` | profile index 2→1→2 OK. Each profile has its own DPI set (P2: 1600, P3: 1100). |
| Save | `50 03` | OK while awake |

Every read and write returns `FF AA` while the mouse sleeps, which happens after about 3 min idle. The UI then shows "Fare uykuda".

GearHub (v0.7.2) uses these setters in the mouse Performans/Aydınlatma tabs and the profile dropdown. Every change is followed by `50 03`.

Still unverified (UI preview only): lift-off distance, button remapping, sleep timer, low-battery light warning, debounce. Also unverified: the keyboard and headset setters.

## Hardware verification log: DELTA II setters (2026-11-28)

| Setter | Result |
|---|---|
| Sleep timer (energy packet) | 5→10→5 min read back correctly. Low-battery 20 % and voice prompt were preserved. |
| Light on/off | off→on→off OK. The mode reads 0 while the light is off; on the next "on" it comes back as 5 (rainbow). |
| Lighting mode/colour | rainbow→static red→rainbow OK (brightness 50) |

GearHub v0.7.3 uses these in the headset Aydınlatma and Güç tabs.

AZOTH (via OMNI): not tested yet, because the keyboard was asleep and every `12 01` returned `FF AA`. While the keyboard sleeps, `12 00` is answered by the receiver with an almost empty frame (P4=08, P6=07, the rest 00). In that case `parse_state` correctly rejects profile 0. AC's saved effect for the current profile (`ProgramData\ASUS\ArmourySDK\Keyboard\ROG AZOTH\<serial>\EffectInfomation_Profile6.xml`) is wave (id 4), brightness 50, speed 1, with the default 7-stop gradient. Use it to restore the keyboard after effect tests.

## Hardware verification log: AZOTH via OMNI (2026-11-28, keyboard awake)

- `12 00` reply: P9 = effect id (4 = wave, matching AC's saved Profile6), P10 = 6, which is profile 0 internally. While the keyboard sleeps, only the receiver answers, with P8..P10 = 0.
- `12 01` reply: P5 = battery (0x27 = 39 %, matching AC), P6 = sleep id (2 = 3 min, matching AC). This confirms the P6 offset that was previously based only on a G-Helper comment.
- Sleep `51 38`: id 2→3→2 (3→5→3 min) read back correctly. Write echoes work through OMNI, which resolves risk #1.
- Effect: wave(4)→static red(0)→wave(4); the effect id read back each time. Colours and speed cannot be read back.
- `50 55` (save lighting): OK.

GearHub v0.8.0 uses these setters in the keyboard Aydınlatma (10 effects → ids 0..9) and Güç (sleep) tabs.

## Hardware verification log: round 2 (2026-11-28)

- Mouse energy `51 37 00 00 <off> 00 <lowbat>` and read `12 07` (P5 off code, P6 low-bat %): off 2→3→2 (3→5→3 min) and low-bat 20→30→20 both read back correctly. The current values (2, 20) matched AC.
- Mouse lift-off `51 35 FF 00 FF <0/1>` and read `12 06` P7: 0→1→0 OK.
- Headset low-battery warning through the energy packet (sleep and prompt kept): 20→30→20 OK.
- Keyboard low-battery warning: the write is `51 37 00 00 <pct>`. The readback is assumed to be `12 01` P9, which reads 0x14 = 20 and matches AC. The write test is pending until the keyboard is awake.
- Mouse button bindings (from G-Helper `AsusMouse`): read `12 05 00 00 00` gives u16 LE action codes at P4+2·slot. The slot order is left, right, middle, back (01E4), forward (01E5), DPI (01E6), scroll up (01E8), scroll down (01E9). Write is `51 21 00 00 <src lo hi> <dst lo hi>`. All 8 slots read back as their defaults. Forward→Back→Forward read back correctly. GearHub refuses to remap the left button. Live in v0.8.1 for the "Fare işlevi" category. v0.8.2 adds the multimedia codes (00F0..00F6): Forward→Mute→Forward read back correctly. Keyboard-key and macro bindings are still preview.

## Hardware verification log: round 3 (2026-11-28)

Source of the AZOTH power commands: `ArmouryKbSDK.dll` (AC KeyboardSDK) maps its XML keys to `51 xx` sub-commands: `blinking_lights` → `37`, `idle_mode` → `38`, `power_saving` → `39`, `low_power_mode` → `3A`. AC's own KeyboardSDK diagnosis log shows the AZOTH values `idle_mode 2`, `power_saving 0`, `low_power_mode 20`.

- Keyboard `51 37 00 00 <pct>` (the G-Helper generic low-battery command) is refused by the AZOTH with `FF AA`, even while it is awake. On this keyboard, `37` is AC's `blinking_lights`.
- Keyboard low-battery warning `51 3A 00 00 <pct>`: `12 01` P9 read back 20→30→20. Verified.
- Keyboard power saving `51 39 00 00 <0/1>`: `12 01` P7 read back 0→1→0. Verified.
- AZOTH OLED (G-Helper `Azoth`, keyboard-only extra allow-list):
  - Built-in animation `61 00 00 00 <0..5>`: read back through `21 00` P4, 0→1→0. Verified.
  - `69 00 00 00 <0/1>` (on/off) and `68 00 00 00 <pct>` (brightness): accepted. There is no readback; left on and at 100 %.
  - Clock `63 00 ...`: implemented, not hardware-verified yet.
  - Custom images and banners are uploads, and are deliberately not implemented.
- AZOTH key remap `51 20 <src> 00 <dst lo hi>` (keyboard key codes): F12→F11→F12 was accepted. The keyboard cannot report bindings, so GearHub records them in `%APPDATA%\GearHub\devstate.txt` and saves with `50 55`.
- Mouse keyboard-key binding (HID usage codes, G-Helper `KeyboardBindings`): Forward→A (0004)→Forward read back correctly through `12 05`. Verified.
- DELTA II EQ (`41 03` on, `41 04` table, `41 06` band; read `12 21`), sidetone (`41 11`/`61 11`; read `12 24`, `12 19`) and mic noise reduction (`41 02`/`41 10`; read `41 20`) are allowed for the headset connection only, as exact 2-byte prefixes. `50 40` stays refused even if a device list names it. Not hardware-tested yet (headset off).
  - AC's 8 EQ bars (125 Hz–16 kHz) are firmware bands 2..9; bands 0 and 1 (32/64 Hz) are kept.
  - AC's profile and preset curves were taken from `View\6906`.

## Firmware versions and update check (2026-11-29, read-only)
All three read from the `12 00` reply; versions are little-endian BCD (`11 00 02` = 2.00.11).
Each value was matched against what Armoury Crate logs for the same device (`ARMOURY CRATE Diagnosis\MouseSDK|KeyboardSDK|AudioSDK`).

| Device | Main firmware | Receiver firmware | AC log |
|---|---|---|---|
| GLADIUS III (1A72) | P4..P6 → 3.00.05 | P14..P16 → 2.00.11 (its own 2.4 GHz receiver) | `rf_version` 3.00.05, `version` 2.00.11 |
| AZOTH via OMNI (1ACE) | P11..P13 → 4.00.18 | P4..P6 → 7.00.08 (OMNI) | `version` 4.00.18, `dongle_version` 7.00.08 |
| DELTA II (1AFA) | P8..P11 → 00.04.09.00 ("USB FW") | P4..P7 → 00.04.09.00 | `dongleVersion` / `USB FW` 00.04.09.00 |

Which bytes are the device and which the receiver was confirmed by major-version family against ASUS's updater images (mouse `P711_MOUSE_V03_*`, OMNI `OMNI_RECEIVER_V07_*`, keyboard `M701_KEYBOARD_V04_*`).

Published versions (`src/fwcheck.rs`), no download:
- `GET https://www.asus.com/support/api/product.asmx/GetPDBIOS?website=global&model=<model>` lists the updater package (`Version` is the package version, e.g. 1.0.0.20, not a firmware version) and `DownloadUrl.Global` on `dlcdnets.asus.com`.
- An HTTP range request for the last 32 KB of that zip returns its central directory. Image names carry the firmware version: `P711_MOUSE_V03_00_10.bin`, `OMNI_RECEIVER_V07_00_02.bin`, `M701_KEYBOARD_V04_00_13.bin`, `OMNI_RECEIVER_V06_00_25.bin`.
- `ROG DELTA II` returns `Status: FAIL` for every model name tried; ASUS publishes no standalone firmware for it. The GLADIUS III's own receiver firmware is not in any package.
- Armoury Crate's own update channel (`rog-live-service.asus.com/service/update2`, Omaha protocol with per-machine IDs) is for AC software components and is not used.

## DELTA II audio effects in Windows APOs (2026-11-30)
Not HID. Registered on the DELTA II 2.4 GHz endpoints (`MMDevices\Audio\{Render,Capture}\{id}\FxProperties`):
- Render: Savitech "LHDC-X ASUS USB APO" (`LhdcXAsusUsbApo.dll`, stream + mode effect), driver extension 0.39.0.11.
- Capture: Fortemedia "FMUSBAPOMFX" (`fmapo_usb64.dll`), driver 12.1.6003.6125, plus the `FMUSBAPOService` Windows service.
Both are WHCP-signed driver extensions; Armoury Crate's uninstall tool does not reference them.

### Fortemedia (microphone) — implemented in `src/micfx.rs`
`FMAPOCTLAPI.dll` (x64, from AC `AudioSDK\AudioAgent\x64`), C exports, UTF-16 strings. Signatures come from the P/Invoke metadata of AC's `ForteMicRpcClient.dll`.
- Connect: `SelectRpcConnectedTable(1)` → `init()` → poll `Is_now_Rpc_init_ok()` (asynchronous, < 1 s). Table 0 does not connect.
- Per endpoint: `native_initEndpoint(ep)`, `UpdateSupportProperty(ep)` (returns 1 when supported). `ep` = `{0.0.1.00000000}.{capture endpoint GUID}`.
- `ForteMicAsusNoiseGateOnOff_get(ep)` / `_set(ep, 0|1)`, `ForteMicAsusNoiseGateLevel_get_0_100(ep, &lv)` / `_set_0_100(ep, lv)`; same for `PerfectVoice`. Setters return 1 on success.
- Verified: noise gate on→off→on and level 63→40/45→63 written, read back and restored (CLI and UI).
- AC's saved UI file (`ProgramData\ASUS\Framework\AudioSDK\p6906\sp_*_config.xml`) said both were off while the APO reported them on; the APO read-back is authoritative.

### Savitech (headset sound) — not implemented yet
Control engine `Savitech3darEngineApo.dll` is embedded as a resource in AC's .NET `LHDCX_ASUS_DLL.dll` and is **x86 only** (1.23.60.100), so a 64-bit process cannot load it. Exports include `Savitech_SetCompBassGain(double)`, `Savitech_SetUserDrcCompressor(u32)`, `Savitech_SetVoiceClarityLevel(double)`, `Savitech_SetReverbActivateRoomType(int)`, `Savitech_SetHrirCoefMode(int)`, `Savitech_InitialDependencyResource()`. The engine writes the endpoint's device property store; the APO watches it. A small 32-bit helper process is the planned route.
