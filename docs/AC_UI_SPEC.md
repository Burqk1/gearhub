# Armoury Crate UI spec for GearHub (1:1 replica reference)

Source: Armoury Crate 6.7.6.0 (UWP, package `B9ECED6F.ArmouryCrate_6.7.6.0_x64__qmba6cd70vzyy`), theme "20th Anniversary" (`Twentieth`), Turkish UI, captured 2026-11-28 on this PC.
Window: 1552x866 physical px (client starts y=33 under a 33 px title bar). All coordinates below are window pixels at 100% DPI as captured.
`PKG` = `C:\Program Files\WindowsApps\B9ECED6F.ArmouryCrate_6.7.6.0_x64__qmba6cd70vzyy` (readable from PowerShell only).
`CC` = `PKG\ArmouryCrate.Console.Uwp.CommonControl\Assets`
`SCR` = `C:\Users\burak\AppData\Local\Temp\claude\b87e469d6c239d81\19292f5e-8169-4382-b3ce-3146497e20cd\scratchpad`. Reference screenshots are `SCR\acspec_*.png`, plus older `SCR\ac_kb_*.png`, `SCR\ac_azoth.png`, `SCR\ac_hs.png` and `SCR\ac_ms.png`. Copy them into the repo if you want to keep them, because the scratchpad is temporary.

Investigation was read-only. Nothing was applied or saved. The keyboard (AZOTH) and the mouse (GLADIUS III) were asleep during the live pass, so their tabs come from earlier screenshots (keyboard) or are missing (mouse; only its offline overlay was captured).

---

## 1. Design tokens (sampled)

| Token | Hex | Where |
|---|---|---|
| Title bar / sidebar bg | `#181818` | title bar 0..33, sidebar x 8..255 |
| Content bg | `#101010` (~`#171717` under background art) | x >= 256 |
| Card / row bg | `#1B1B1B` | OLED rows, setting rows, disk rows |
| Card bg (alt, aura device cards) | `#262626`..`#2A2A2A` | Aura "Aygıtları Eşitle" cards |
| Primary text | `#F2F2F2` | headers, labels, nav icon stroke (ControlPrimary) |
| Nav item text | `#D5D4D2` | sidebar labels |
| Secondary text | `#B3B3B3` | Pano list rows, "Tümünü G..." |
| Description text | `#A4A5B3` | small grey subtitles under row titles |
| Disabled text/icon | `#414141`..`#4D4D4D` | İçerik platformu, Promosyon, disabled buttons |
| Nav icon fill (ControlNarture) | `#2E2E2E` | 2-tone nav icons (filled shape behind outline) |
| Gold accent (20th theme) | `#E0BE62` | sidebar selected left bar, section labels "Deneme alanı/Asistan/İçerikler", selected main-tab underline on Aura/Settings/Game Library |
| Selected nav bg | gradient `#413B2B` (left) to `#232221` (right) | selected sidebar row |
| ROG red | `#FF1929` | device tab underline, selected effect icon+label, red stripe title marker, selected list-card border, slider fill |
| Slider fill gradient | `#FF1A2A` to `#F5F5DC` (red to cream) | device sliders; Pano gauges use gold `#E0BE62` to cream `#F5F5DC` |
| Slider track | `#333333` (2 px) | |
| Button border | `#CCCCCC` 1 px, bg transparent/`#101010`, text `#F2F2F2`, radius ~2 | Uygula, Sıfırla, etc. |
| Primary (pressed-look) button | bg `#2B2B2B` with `#CCCCCC` border | "Uygula" (MB OLED), "Şimdi Aç" |
| Divider | `#4D4D4D` 1 px | sidebar divider at y=678 (x 20..242) |
| Card outline | `#666666` 1 px | Pano "Cihazlar (5)" box |
| Panel border (effect settings panel) | `#CCCCCC` 1 px | right-hand effect panel |
| Dropdown | border `#CBCBCB` 1 px, bg `#101010`, h 34, white chevron (filled triangle) at right | |
| Dropdown popup | bg `#2B2B2B`, item h 32, selected item bg `#1B1B1B` with rounded 4 px | |
| Focused dropdown | border `#0078D4`-ish blue chevron | (Windows accent, shown when open) |
| Warning triangle | red/pink glow `#FF1F5A` | offline device overlay |

Fonts: UI is Segoe UI (Turkish). Page titles: Segoe UI Bold 24 px (Pano: 32 px Bold). Device titles use the ROG font: `CC\..\ROGFonts-Regular_0.ttf` (family "ROG Fonts", also `ROGFontsv17` alias) at ~24 px, uppercase. Sidebar labels 15 px regular. Section labels 13 px gold. Tab labels 15 px. Row titles 15 px SemiBold. Row descriptions 11 px.

"Red stripe" section marker (TitleIconControl): 32x11 vector made of 4 parallelograms. Path data (viewBox 0 0 32 11.5, fill `#FF1929`):
`M5 0.5H0L11 11.5H16L5 0.5Z` `M13 0.5H8L19 11.5H24L13 0.5Z` `M21 0.5H16L27 11.5H32L21 0.5Z` (+ `M-3 0.5H-8L3 11.5H8L-3 0.5Z`, clipped). In the 20th theme the leftmost stripes fade to dots (dotted gradient), which is visible in screenshots as `·:\\\`.

Toggle switch: 52x20 rounded-rect outline `#F2F2F2` 1.5 px; OFF = white square knob at left + "OFF" text right; ON = "ON" text left + filled knob at right (white bg when ON on device pages).

---

## 2. Shell layout

- Title bar 0..33: app icon (16 px, `PKG\ArmouryCrate.Console.Uwp.Core\Assets\AC Logo.png`) at x 22, "Armoury Crate" Segoe UI 12 px at x 56. Standard caption buttons (min/max/close) at the right.
- Sidebar (NavigationView, PaneDisplayMode=Left, expanded width 248 px from x=8; collapsed width 48 px):
  - Hamburger at (32,57).
  - Items (icon centre x=32, label x=60, row height 42, selected row spans x 8..255 with a 3 px gold bar at x 8..10):
    | y | Label | Type |
    |---|---|---|
    | 103 | Pano | item |
    | 145 | Cihazlar | item |
    | 184 | Deneme alanı | header (gold, 13 px) |
    | 223 | Aydınlatma ve Aura Sync | item |
    | 262 | Asistan | header |
    | 301 | Senaryo Profili | item |
    | 343 | Makrolar | item |
    | 385 | Oyun Kitaplığı | item |
    | 427 | Araçlar | item |
    | 466 | İçerikler | header + download icon button at x=229 |
    | 505 | İçerik platformu | item (disabled grey) |
    | 547 | Promosyon | item (disabled grey) |
    | 678 | divider | |
    | 718 | Özellik Kitaplığı | footer item |
    | 760 | Kullanıcı merkezi | footer item |
    | 802 | Ayarlar | footer item (red dot badge when an update exists) |
  - Collapsed mode (`SCR\acspec_collapsed.png`): only icons; headers become 1 px grey horizontal separators (x 20..44); content shifts left to x=56.
- Background art (20th theme), drawn in the content area under every page:
  - `Twentieth_Left` = `PKG\ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_common_background_lu.png` (2576x1586, transparent PNG; big outlined "20" + "ANNIVERSARY" in `#1B1B1B`), anchored at the top-left of the content area. Visible at about x 312..770, y 100..370 at 1552 width, so it is scaled to roughly 0.5x.
  - `Twentieth_Down` = `PKG\ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_common_background_rd.png` (2576x1586; ROG eye logo + concentric elliptical rings, dark grey on black), anchored bottom-right, stretched to fill.
  - Optional animated layers: Lottie `PKG\ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_bg_animation_20th.json` and `...\ac_bg_animation_logo.json` (AnimatedVisualPlayer `player1/player2`). The two PNGs above are the static equivalents. Use them.
  - `CornerRadialGradient` / `GradientGrid` add a subtle dark vignette.

---

## 3. Pano (`SCR\acspec_pano.png`, `SCR\acspec_pano_scroll.png`)

- Title "Pano" (32 px bold) at (276,87). Top-right icon button (document+magnifier, ~24 px) at (1480,86).
- Left column (x 330..780):
  - Motherboard line-art image (`CC\ROG\06_Devices\ac_device default_img_motherboard.png`, white on transparent) centred at (540,270), ~200x250.
  - "ROG MAXIMUS XI FORMULA" in ROG font 17 px at y 409, centred.
  - "Intel® Core™ i7-9700K CPU @ 3.60GHz" 11 px at y 433. "DRAM (32GB & 4000) | BIOS ver.2004" at y 454.
  - "Cihazlar (5)" card: red stripe + label at (340,548); "Tümünü G..." + up-chevron at right (660..770,547). Box outline `#666666` x 332..779, y 565..782, with a bracket style (top and bottom lines with short vertical ends). It contains a horizontal list of device thumbnails (~120x110) with names below (13 px, centred, 2-line wrap with ellipsis): ROG AZOTH, ROG GLADIUS III WIRELESS..., ROG DELTA II. Wireless devices show a small hexagon wifi badge at the bottom-right of the image.
- Right column, "Sistem Monitörü" (red stripe + 15 px SemiBold at (885,164)):
  - 2 top groups side by side: **Sıklık** (x 838..1140) and **Sıcaklık** (x 1190..1500). Group title 28 px light at y 195, with a grey "\\\\" hatch glyph at the right end (x ~1120 / 1480).
  - Rows 13 px, row height 29; name left, value right-aligned. The first 2 rows of each group have a gauge bar under them (2 px, gold-to-cream gradient fill proportional to value, track `#101010`).
  - Sıklık rows (scrollable list, ~5 visible, height ~150): CPU (MHz), CPU BCLK, GPU Memory Clock, GPU Clock, Cores (Max), CPU Core 0..7, LLC/Ring...
  - Sıcaklık rows: CPU, GPU, GPU Memory, Motherboard, PCH (°C, value format "43,06 °C" with a Turkish decimal comma).
  - Bottom 3 groups (y 427): **Kullanım** (x 838..1020: CPU (Average) Usage, GPU, RAM Usage, Disc (C:) in %), **Yelpaze** (fans, x 1046..1230: CPU Fan, CPU_OPT, Chassis Fan 1..3 in RPM), **Voltaj** (x 1254..1500: CPU Core Voltage, CPU System Agent Voltage, CPU VCCIO Voltage, CPU Standby Voltage, CPU Graphics Voltage in V, "0,764 V").
  - "Fan Modu" (red stripe, y 651): 4 icon+label buttons (icon 30 px at y 725, label 15 px at y 766), x centres 894/1030/1166/1302: **Sessiz, Standart, Turbo, Tam hız**. Icons: `CC\Twentieth\01_Function icon\ac_function_mb mode_quiet_*.svg`, `..._standard_*`, `..._turbo_*`, `..._full_speed_*` (n/h/p/d states).

---

## 4. Cihazlar (`SCR\acspec_00.png`)

- Title "Cihazlar" 24 px bold at (292,67).
- Device grid: tiles ~210 px wide, x centres 395/605/815/1025/1235 with a 210 px pitch, wrapping. Row 1 image area y 150..340, label at y 365 (13 px, centred, wraps to 2 lines). Row 2 starts y ~460 (image) / 625 (label).
- No visible tile border/background. Hover adds a highlight.
- Images:
  | Device | Image |
  |---|---|
  | ROG MAXIMUS XI FORMULA | `CC\ROG\06_Devices\ac_device default_img_motherboard.png` (line art, 3367x3367 white on transparent) |
  | ROG AZOTH | `%LOCALAPPDATA%\Packages\B9ECED6F.ArmouryCrate_qmba6cd70vzyy\LocalState\ProductPNG\90MP0316*_crop.png` |
  | ROG GLADIUS III WIRELESS AIMPOINT | `...\ProductPNG\90MP02Y0*_crop.png` |
  | ROG DELTA II | `...\ProductPNG\90YH03W0*_crop.png` |
  | TUF-RTX3080 | `CC\ROG\06_Devices\ac_device default_img_graphic card.png` (line art) |
  | ROG OMNI RECEIVER | `PKG\DevicePlugin\Assets\Omni Receiver_1.png` |
  The MB/GPU fall back to line art because the "photographic" style failed to load (Ayarlar > Cihaz Görüntü Stili is set to photographic). Other line-art fallbacks are in the same folder: keyboard, mouse, headset, dongle, monitor, fan, aio cooler and more (31 files). Light-theme and high-contrast variants are in `CC\Light\06_Devices`, `CC\HighContrast\06_Devices`.
- The wifi hexagon badge (~26 px) sits at the image bottom-right for wireless devices.

### 4.1 Common device-page chrome
- Device title in ROG font 24 px at (292,66). TUF devices show a TUF GAMING logo at the left and the name in Segoe Bold. OMNI shows a ROG eye logo + ROG-font name.
- Right header (peripherals): profile dropdown "Default Profile" (x 1136..1435, y 49..83), kebab button (1460,66), Scenario-link button (equalizer icon, 1496,66).
  - Kebab menu: **Çoğalt, Dışa aktar, Y. adlandır**, separator, **Yeni oluştur, İçe aktar, Geçerli profili senkronize et**.
  - Scenario button opens the dialog "Senaryo Profillerine Bağlantı": "Bağlı uygulama bulunamadı. Profil ayarlarını belirli uygulamaya hızlı bir şekilde uygulamak için Senaryo Profilleri'ndeki ayarları değiştirin." Buttons **Kur**, **Kapat** (dialog 420x250 centred, bg `#101010`, border `#CCCCCC`).
- Tab strip: y 100..148, each tab 184 px wide starting at x 256 (centres 348, 532, 716, 900, 1084, 1266), label 15 px. Selected tab: dark red gradient bg (`#1E1011` fading up) + 3 px red underline `#FF1929`. Overflow "•••" button at (1372,123) opens a flyout listing the hidden tabs. A 1 px grey line runs under the strip to x 1175/1360.
- "Sıfırla" button (130x32) at the top-right of the content (≈ x 1350..1482, y 172..205).
- Offline overlay: content dimmed and blurred, red glowing warning triangle (~95 px) at (900,325), bold white text below. Keyboard: "Cihaz ayarlarını değiştirmeden önce, cihazınızın aktif olduğundan ve RF 2,4 GHz moduna ayarlandığından emin olun. ..." + numbered steps + red text with an underlined link "ROG Omni Alıcı". Mouse: "Aygıt ayarlarınızı değiştirmeden önce farenizin açıldığından ve RF 2.4GHz moduna getirildiğinden emin olun."
- Loading state: white diagonal-stripe square (100x100) + "Yükleniyor..." bold at the centre.

### 4.2 ROG MAXIMUS XI FORMULA (motherboard)
Tabs: **OLED | Kapatma efekti | Adreslenebilir başlıklar | RGB başlıkları | Disk Bilgisi** (no profile dropdown). OLED shows "Uygula" (1205..1336,162..194) + "Sıfırla" (1352..1483).

**OLED** (`SCR\acspec_mb1*.png`)
- Left list (x 308..603), a "sliders" icon button at (592,250). 3 mode cards 296x46 with a cut top-right corner, gap 10: **Donanım izleyici**, **Görüntü veya animasyon**, **Özel bilgi başlığı**. Selected = dark red bg `#2A1214` + 1 px red border.
- Donanım izleyici: description text (13 px, x 708..1300): "Sistem bilgilerini izlemek amacıyla aygıtınızda OLED paneli kullanmak için aşağıdaki seçenekler arasından seçim yapın. Liste öğeleri ana kartınızdaki konektörlere bağlı olarak farklılık gösterecektir." Then 5 rows (x 708..1515, h 76, gap 13, cut corner), each with 2 dropdowns: category (733..951) + sensor (970..1491). Rows 2..5 show "---" and are disabled until the previous row is set.
  - Category options: **Frequency, Voltage, Temperature, Fan, Water flow**.
  - Temperature sensors: **CPU Temp., MB Temp., PCH Temp., T Sensor, EXT_Sensor1, EXT_Sensor2, EXT_Sensor3, W. In Temp., W. Out Temp., Node PSU**.
- Görüntü veya animasyon: text "Özel bir animasyon yükleyin veya önceden ayarlanmış animasyonlardan birini seçin. Özel dosya 256 x 64 piksel çözünürlükte siyah ve beyaz olmalıdır. Dosya boyutu 100KB'yi aşamaz." Radio **Özel Animasyon** + file textbox (742..1042) + disabled "Dosya Yükle" button; radio **Önayar animasyonu** + a 3x3 grid of radio + 128x32 preview images (ROG logo, shark, ...).
- Özel bilgi başlığı: "Önceden ayarlanmış ROG logolarının yanında özel bir mesaj görüntüle"; "ADIM 1. Bir görüntü seçin" with 3 radio + 208x50 image options; "ADIM 2. Metin girin (yalnızca İngilizce)" multi-line textbox 252x102.

**Kapatma efekti**: ON/OFF toggle (312,188); "Temel Efektler" (red stripe). Icon grid (icon 60 px, label 13 px, column pitch 132, row pitch 128, origin x 372 y 315): **Statik, Nefes Alıp Verme, Hızla yanıp sönme, Renk döngüsü, Gökkuşağı** / **Yıldızlı Gece, Bölüm**. Selected = red icon + red label. Right panel (1106..1487 x 229..703, 1 px `#CCCCCC` border): title = effect name, divider, "Hız" with a 3-stop slider labelled **Yavaş / Normal / Hızlı** (tick dots above the track, current Normal).

**Adreslenebilir başlıklar**: text "AURA Sync ile uygulanan aydınlatma efektleri." 2 cards (260x216, cut corner, bg `#1B1B1B`): "Gen 1", "LED sayısı  240 / 500", numeric textbox "120", disabled "Bitti" button.

**RGB başlıkları**: diagram image (RGB Header pinout: 12V G R B) centred; bullets "RGB LED şeridinizin doğru bağlandığından emin olun." / "AURA Sync ile uygulanan aydınlatma efektleri."; "Ölçümleme" button (130x32) centred.

**Disk Bilgisi**: disk dropdown (440..951,188..221) "Samsung SSD 970 EVO Plus 500GB". Left table (440..891), 5 rows h 40 alternating, cut corner: Sıcaklık 54 ℃ / Toplam Ana Bilgisayar Okumaları 261754 GB / Toplam Ana Bilgisayar Yazmaları 277341 GB / Güç Açma Sayısı 4182 Sayı / Güç Ama Saatleri 25820 Hours (values bold). Right key/value (x 924 / 1130): Üretici yazılımı 2B2QEXM7, Arabirim NVM Express, Aktarım Modu PCIe 3.0 x4 | PCIe 3.0 x4, Sürücü Harfi C:, Standart NVM Express 1.3. Divider y 473. "S.M.A.R.T" section: rows (440..1359, h 40, every other row boxed with a 1 px grey border): `01 Critical Warning 0 count`, `03 Available Spare 100 %`, `05 Percentage Used 37 %`, `0B Power Cycles 4182 count`, `0D Unsafe Shutdowns 1266 count`, `0F Number of Error Information Log Entries 32497`.

### 4.3 ROG AZOTH (keyboard) (`SCR\ac_azoth.png`, `SCR\ac_kb_light.png`, `SCR\ac_kb_power.png`, `SCR\ac_kb_perf.png`, `SCR\ac_kb_more.png`)
Tabs: **Tuşlar | Aydınlatma | Kontrol Düğmesi | OLED | Güç | Gear Link | •••** (overflow: **Performans, Aygıt Yazılımı Güncellem...**).
- **Tuşlar**: red "?" help icon (362,224); 75% keyboard drawn as outlined keycaps (~28x26, 1 px `#CCCCCC`, glyph labels 7 px) at x 350..927, y 242..462. Right panel (1053..1475 x 212..630): "Lütfen bir tekli tuş seçin ve tuşun ayarlarını düzenleyin." "Oyun modu tercihi:" (red stripe) with checkboxes **Alt + Tab devre dışı bırak**, **Alt + F4 devre dışı bırak**.
- **Aydınlatma**: ON toggle; "Temel Efektler" grid (icons 60 px, 5 columns at x 372/504/636/768/900, rows y 300/415/520): **Statik, Nefes Alıp Verme, Renk döngüsü, Tepkili, Gökkuşağı** / **Dalgacık, Yıldızlı Gece, Akar Kum, Mevcut, Yağmur damlası** / (collapse chevron "^"). "Gelişmiş Efektler": Aura Creator icon (70 px) + "Aura Creator" button (406..625) + description "Özel aydınlatma efektleri oluşturmak ve bunları uyumlu cihazlar arasında senkronize etmek için Aura Creator'u kullanın." A vertical scrollbar line sits at x 1084. Right panel (1106..1481 x 229..703): title "Gökkuşağı"; "Renk", "Önayar modelleri" gradient dropdown (rainbow bar), 7 colour swatches (magenta, blue, cyan, green, yellow, orange, red; 14 px squares with a white border) above a rainbow gradient bar with − / + buttons; "LED Parlaklığı" + red info icon, 5-stop slider **0% 25% 50% 75% 100%** (current 50%); "Hız" slider **Yavaş / Normal / Hızlı**.
- **Güç**: "Kablosuz Güç Tasarrufu Seçenekleri:" (red stripe); battery icon + "40%" (bold 20 px). Rows (280..1513, h 76, cut corner): "Pil bildirimi" + desc "Düşük pil bildirim afişlerini etkinleştirmek ve görev çubuğu bildirim alanında pil bilgilerini göstermek için düğmeye tıklayın." + button **Şimdi Aç**; "Pil Yüzdesine Ulaşıldığında Aydınlatma Uyarısı:" dropdown "20%"; "Uyku Modundan Önce Boşta Kalma Süresi:" dropdown "3 Dakika"; "Güç tasarrufu modu" toggle OFF + expand chevron.
- **Performans**: row "Titreşim bastırma (Debounce) süresi" + desc "Bu değerin çok yüksek ayarlanması anahtar etkinleştirme sorunlarına neden olabilir. Lütfen kullanım ortamınıza daha iyi uyacak şekilde ayarlayın." dropdown "15ms".
- Kontrol Düğmesi / OLED / Gear Link were not captured (device offline). Gear Link likely matches the headset one (4.5).

### 4.4 ROG GLADIUS III WIRELESS AIMPOINT (mouse)
Only the offline overlay was captured. Tab labels behind the blur are roughly: Düğmeler | Performans | Aydınlatma | Ölçümleme | Güç | Aygıt Yazılımı Güncellemesi. The page body shows a mouse line drawing in the centre with button-assignment dropdowns on both sides (x 315..555 and 805..1045) and a right panel. Recapture this when the mouse is awake.

### 4.5 ROG DELTA II (headset) (`SCR\acspec_hs_*.png`)
Tabs: **Ses | Mikrofon | Ayarlar | Aydınlatma | Güç | Gear Link | •••** (overflow: **Aygıt Yazılımı Güncellem...**).
- **Ses**: "Ses Optimizasyonu" (red stripe, 368,183). Headset line-art at left (x 300..585, y 280..635). Preset dropdown (668..1262,215..248) "Oyun", options: **İletişim, Düz, FPS, Oyun, Film, Müzik, Yarış, RPG, Özelleştir**. "Sıfırla" (1283..1414). Sub-tabs (underline style, red 3 px): **Ekolayzer | Optimize edildi | Evrim Geliştir** (668..1075, y 294). EQ box (668..1428 x 340..695, 1 px `#CCCCCC`): disabled dropdown "Varsayılan" (719..1299) + OFF toggle (1326,388); band group labels **Düşük | Orta | Yüksek** separated by dotted vertical lines; 8 vertical sliders (track 2 px grey, h 170, y 470..638, flat rectangular thumb 16x10 at the centre = 0 dB) at x 733/823/913/1003/1093/1183/1273/1363, with labels **125, 250, 500, 1K, 2K, 4K, 8K, 16K**.
- **Mikrofon**: rows (309..1484, h 76): "Gürültü Geçidi" / "Net oyun içi iletişim için gürültüleri filtreleme" with slider (1173..1372) + OFF toggle; "Mükemmel Ses" / "Net iletişim sağlamak için vokal sesi artırma" slider + toggle; "Yankı Engelleme ve Gürültü Azaltma" toggle + expand chevron.
- **Ayarlar**: segmented sub-tabs (box style; selected = white filled pill with black text): **Ses Düzeyi | Gelişmiş | Kısayol Tuşu Talimatı**.
  - Ses Düzeyi: "Oynat" (red stripe) + right label "Varsayılan Oynatma Aygıtı"; rows: "Ses Düzeyi" (desc "Bu aygıt yalnızca varsayılan aygıt olarak ayarlandığında sistem sesini kontrol edebilir.") speaker icon + slider (1207..1445); "Kanal karıştırıcı gösterge tablosu" (expander); "Kanal Ses Düzeyi" / "Sistemdeki her kanalın ses seviyesini gösterir." (expander); "Biçimlendir" (expander). "Kayıt" (red stripe) + button "Varsayılan olarak ayarla"; "Ses Düzeyi" slider (mic); "Bu Cihazı Dinle" toggle OFF.
  - Gelişmiş: "Sesli Komut İstemi Dili" dropdown "Türkçe"; "Bağlantı Önceliği (sadece RF 2,4GHz modu)" expander; "Yan Ses" slider + OFF toggle.
  - Kısayol Tuşu Talimatı: headset diagram with numbered callouts 1..6; two columns "Düğmeler ve anahtarlar" (① Ses kontrol tekerleği (2.4GHz): Ses düzeyi arttır = Yukarı kaydır, Ses düzeyi azalt = Aşağı kaydır, Sesi Kapat/Sesi Aç = 1 kez basın; ② Fonksiyon düğmesi (2.4GHz): Oynat/Duraklat = 1 kez basın, Sonraki parça = 2 kez basın, Önceki parça = 3 kez basın ...) and "LED Göstergeleri" (② Fonksiyon düğmesi LED'i (2.4GHz): Kesintisiz (kırmızı) = Kulaklık şarjı, Hızlı yanıp sönme (kırmızı) = Pil az, Işık yok = Kulaklık kapalı/Tam şarjlı, Katı (mavi) = Bir cihaza bağlanıyor, Hızlı yanıp sönme (mavi) = Dongle aranıyor; ⑥ Mikrofon göstergesi LED'i: Kesintisiz (kırmızı) = Mikrofon sesi kapalı ...). Rows are separated by 1 px lines.
- **Aydınlatma** (currently OFF, so everything is greyed): Temel Efektler **Statik, Nefes Alıp Verme, Hızla yanıp sönme, Renk döngüsü, Gökkuşağı, Aura Sync**; Gelişmiş Efektler Aura Creator; right panel "Gökkuşağı" + "LED Parlaklığı" slider.
- **Güç**: battery "82%"; Pil bildirimi / **Şimdi Aç**; "Pil Yüzdesine Ulaşıldığında Aydınlatma Uyarısı:" "20%" + expander; "Uyku Modundan Önce Boşta Kalma Süresi:" "5 Dakika".
- **Gear Link**: centred cube logo (90 px) + bold "Bu cihaz artık Gear Link aracılığıyla cihaz yapılandırmasını desteklemektedir." + "Gear Link kurulum gerektirmeden sorunsuz bir aygıt yapılandırması sunar." + button "Gear Link".

### 4.6 TUF-RTX3080 (`SCR\acspec_gpu1.png`)
Legacy (TUF-styled) device page: TUF GAMING logo + "TUF-RTX3080" (Segoe Bold 24). Disabled "Profile 1" dropdown + kebab at the top right. A single tab "Aydınlatma" (white underline). Sıfırla button with a cut-corner style. ON toggle; "Temel Efektler": **Statik, Nefes Alıp Verme, Renk döngüsü, Gökkuşağı, Kuyruklu Yıldız / Parlayan Yoyo, Yıldızlı Gece, Parlama ve fırlama, Hızla yanıp sönme, Aura Sync** (selected = yellow `#F5B800` icon). Right panel with a hatched background: yellow Aura Sync logo + "Aygıt Aura Sync ile eşitlendi." Gelişmiş Efektler: Aura Creator. Background is a dark diagonal hatch texture with triangle shapes.

### 4.7 ROG OMNI RECEIVER (`SCR\acspec_omni1.png`)
ROG eye + ROG-font title. Tabs **Alıcı | Aygıt Yazılımı Güncellemesi** (selected = cyan-teal underline + teal glow). "Eşleştirilmiş Cihaz" (bold) + white text + red warning text. 2 slot cards (248x125, bracket corners): "Klavye / ROG AZOTH" with keyboard icon + (x) remove; "Aygıt Yok". Note "Alıcınız bir ROG Omni alıcı değilse, yükseltmek için buraya tıklayın tuşunu kullanın." Button "Sıfırlama ve Eşleştirme". Divider. "Eşleştirme Cihazı Ekle": 2 square tiles (100x100) "fare" (active, white border) and "Klavye" (disabled), each with a ⊕ at the bottom.

---

## 5. Aydınlatma ve Aura Sync (`SCR\acspec_aura1.png`, `SCR\acspec_aura_fx.png`, `SCR\acspec_aura_ai.png`, `SCR\acspec_aura_sync_s1.png`)
Title 24 bold. Main tabs (gold underline 3 px + gold-tinted gradient bg when selected; 196 px each from x 288; 15 px SemiBold): **Aygıtları Eşitle | Aura Efektleri | AI Aura Aydınlatma**.
- **Aygıtları Eşitle**: 3-line description (13 px) with an underlined "FAQ" link; "Tümünü seç" checkbox; device cards 285x232 (cut top-right corner, bg `#262626`, 3 per row, gap 14) with a checkbox at the top-left, a 64 px device-type icon (`CC\Twentieth\02_Device icon\ac_device_*_n.svg`), the name (15 px, centred), an underlined link "Aygıt ışığını ayarlayın", and a rainbow gradient bottom edge (3 px) when synced. Disabled card (ROG DELTA II) is grey with a yellow ⓘ. Bottom row "Aura Performans Modu" + desc + ⓘ + OFF toggle + chevron.
- **Aura Efektleri**: "Temel Efektler" grid (6 columns, pitch 120, icon 60 px): **Sabit, Nefes Alma, Flaş, Renk döngüsü, Gökkuşağı, Yıldızlı Gece / Müzik, Akıllı, Uyarlamalı Renk, Sürükleyici, Koyu (Kapalı), AI Aura Aydınl...** (selected = gold icon + gold label in the 20th theme). "Gelişmiş efktlr" (sic): empty dropdown (422..725) + Aura Creator icon + text "Senkronize cihazlar arasında benzersiz aydınlatma efektleri oluşturmak için Aura Creator'ı kullanın." + "Aura Creator" button. "Varsayılna sfrl" (sic) button at the top right. Right panel: "Gökkuşağı" / "Desen" gradient dropdown / "Hız" 5-dot slider (gold fill). Bottom row "Oyun içi aydınlatma" + "Oyun listesi" button + ON toggle + chevron.
- **AI Aura Aydınlatma**: "Aydınlatma Oluşturma Paneli" + "Deneysel" tag; terms line with the underlined link "Şartları"; buttons "Yeni oluştur" (disabled), "Aydınlatma Galerisi". Hero card (312..1487 x 271..833): orange/green/purple gradient, "Sizin Tarzınız, Parlayan Işıltınız!" 64 px bold, subtitle, "Log in" button.

Aura effect icon files (`CC\Twentieth\03_Aura Lighting icon\ac_aura_<name>_{n,h,s}.svg`): static, breathing, strobing (Flaş/Hızla yanıp sönme), colorcycle, rainbow, starrynight, musiceffect (Müzik), smart (Akıllı), screenextension? (Uyarlamalı Renk), immersion (Sürükleyici), dark (Koyu), ai lighting, recative (Tepkili), ripple (Dalgacık), quicksand (Akar Kum), currents (Mevcut), rain / pouring_rain (Yağmur damlası), comet (Kuyruklu Yıldız), glowing_yo (Parlayan Yoyo), flashanddash (Parlama ve fırlama), aurasync, and more.

## 6. Senaryo Profili (`SCR\acspec_scen2.png`, `SCR\acspec_scen3.png`)
On entry it opens the "Profili Düzenle" modal (600..1199 x 210..680): "Düzenlenecek profili seçin", "Yeni Oluştur" button, profile tiles (60 px gold "D▷" icon + name), "İptal". After choosing a profile: title "Senaryo Profili"; top-right profile icon (bracket frame) + kebab. Left: big profile icon (72 px gold on black) + "Profil Adı" textbox "Profile 1"; panel (312..687 x 210..765, 1 px border) "Bağlanacak Uygulamaları Seçin" + button "Seçeneklere Bakın" + hint text. Right: "Konfigürasyon" (red stripe) + edit and reset icons; "▲ Bağlı Aygıt Yapılandırması" (gold triangle) with rows (764..1508, h 52, alternating `#1B1B1B`): red "N" badge, device icon, name, dropdown "Yeni Cihaz" (1253..1492) for ROG AZOTH / ROG GLADIUS III WIRELESS AIMPOINT / ROG DELTA II; "▲ Uygulama Yapılandırması": Aura Sync dropdown "Gökkuşağı", "Önbelleği Temizle" toggle OFF. Bottom right: "Kaydet" (disabled), "Uygula ve Kaydet".

## 7. Makrolar (`SCR\acspec_macro1.png`)
Title "Makrolar". Macro dropdown "Macro01" (1036..1331) + kebab. Small buttons "• Kayıt" (red dot) and "Insert (Ekle)" (104x20). Undo/redo + settings icons; "Tümünü sil" (disabled). Table header "Süre | İşlem (0/100)" + "Toplam süre: 0,000 sn". Empty text: "Macro dosyasını düzenlemeye başlamak için lütfen "Kayıt" veya "Ekle" düğmesine basın. Makro profil başına eylem sayısı 100 ile sınırlıdır." Right panel "Özellikler" (1168..1471 x 155..777) with the M logo (`ac_function_marco_n.svg`) + "Özelliklerini ayarlamak için bir öğe seçin." Buttons "Kaydet", "İptal et" (disabled).

## 8. Oyun Kitaplığı (`SCR\acspec_glib1.png`, `SCR\acspec_after_esc.png`)
Tabs **Cihazda | Remote Play (Beta)**. Filter bar: "Kategori" dropdown "Tümü", "Sıralama ölçütü" dropdown "Yakınlarda Çalınanlar", search box "Ara" with a magnifier, list-view icon, kebab. Game tiles 383x213 (3 per row, gap 12) with banner art, a bottom gradient, a launcher icon (Steam/Xbox) + name. Remote Play: first-run 4-step carousel modal ("Remote Play'a hoş geldiniz", Atla / İleri), then a "Remote Play etkin" toggle + GlideX install prompt.

## 9. Araçlar (`SCR\acspec_tools1.png`)
Centred blue gear image + "Araçlar sayfası yakında hizmet vermeyecek. Bilgisayarınız için en son sürücü güncellemelerini edinmek için lütfen ASUS DriverHub web sitesini ziyaret edin." + button "Şimdi kontrol et".

## 10. Özellik Kitaplığı (`SCR\acspec_flib1.png`)
Button "Özellikleri seçin" (top right). Section cards (312..1467, cut corner): "Deneme alanı" title 20 px + description; inner panel with a hero image (480x260, `PKG\ArmouryCrate.Console.Uwp.Core\Assets\ac_featureset_img_playground.png`), "Dahil Olan Özellikler" with segmented chips **Aydınlatma... | AniMe Vision | Aura Duvar...** + paragraph; bullets (red dot) "Deneme Alanı Çekirdeği" + desc + "Kaldır" button; "Aura Duvar Kağıdı" + "Yükle". Next section "Asistan" ("Daha üretken bir yaşam tarzı için ..." + "Kaldır"), then "İçerikler" further down. Images: `ac_featureset_img_content.png`, `ac_featureset_img_intelligent.png`.

## 11. Kullanıcı merkezi (`SCR\acspec_ucenter1.png`)
Top card (312..1487 x 120..308): circle avatar (128 px, 1 px grey ring) with the user icon, "ASUS hesabına oturum aç" 22 px, gold-dot bullet "Senaryonuzu yedekleyin. Profil Ayarları", button "Oturum Aç". Segmented sub-tabs **Ürünüm | Ödeme | Kayıtlı etkinlikler | Gelen Kutusu**. Tile "Yeni ürün kaydı yap" (285x255) with a bracketed + icon.

## 12. Ayarlar (`SCR\acspec_set1.png`, `SCR\acspec_set_*.png`)
Tabs (gold style as in Aura): **Genel Ayarlar | Güncelleme Merkezi | Hakkında**.
- **Genel Ayarlar**: row "Birlikte başlat" / "Giriş sayfanızı seçin" with dropdown "Son sayfa"; options: **Son sayfa, Pano, Cihazlar, Aydınlatma ve Aura Sync, Senaryo Profili, Makrolar, Oyun Kitaplığı, Araçlar, Özellik Kitaplığı, Kullanıcı merkezi, Ayarlar** (hovered item = red `#FF1929` bg). Expander "Temayı Özelleştir": "Koyu mod" radios with 200x72 theme cards (ROG, TUF GAMING, ASUS PRIME, ProArt, 20th Anniversary [selected, ⓘ badge]); "Açık mod" (ROG light); "Sistem ayarını kullan" (half-and-half ROG). Card images: `PKG\ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_{rogtheme,tuftheme,asustheme,proarttheme,20th,lighttheme,follow system}.png`. Expander "Cihaz Görüntü Stili" / "Bir görüntü stili seçin.Fotoğrafik stili seçerseniz ve bu stil yüklenemezse bunun yerine Çizim stilinde bir görüntü göste..." + button "Cihaz Görüntüsünü Yeniden Yükle"; 2 radio cards 200x200 (photographic | line drawing).
- **Güncelleme Merkezi**: "Güncellemeleri Denetle" button; expander "UWP Uygulaması ve Çekirdek Hizmeti" + "Güncelle" button; inner table with header pill "Güncelleme var", columns Ad | Sürüm (VGADII 0.0.8.1). Expander "Aygıt ve Bileşen" + "Tümünü Güncelle" (disabled); pill "Güncel", columns Ad | Module | Sürüm | Tarih; rows: Aura Hizmeti / Service / 3.11.08 / 2026/10/08; AURA lighting effect add-on / Service / 0.0.61; ASUS Windows Dynamic Lighting Plug-in / HAL / 7.24.0.0; ASUS HAL Central / Application / 1.8.9.1 / 2026/11/19; ROG MAXIMUS XI FORMULA / Motherboard (chevron); Addressable LED Strip / AddressableStrip / 20210205; TUF-RTX3080 / VGA card; ROG OMNI RECEIVER / Dongle; ROG DELTA II / Headset; ROG GLADIUS III WIRELESS AIMPOINT / Mouse; ROG AZOTH / Keyboard (each with an expand chevron at x 1204).
- **Hakkında**: "Uygulama Sürümü 6.7.6.0"; "Hizmet sürümü" / "Hizmeti kontrol edin / HAL hizmeti" + "Denetim"; expander "Uygulama tanılamaları" + "Günlük verileri oluştur" (disabled) + checkbox "Kayıt günlüğü" + gold ⓘ; "Gizlilik İlkesi" with a gold underlined link; "Son Kullanıcı Lisans Sözleşmesi" with a gold link; "ASUS ile İletişime Geçin".

Setting rows: full-width cards (312..1474), bg `#1B1B1B` at ~60% over the background art, cut top-right corner (~14 px diagonal), title 15 px SemiBold at x 348, description 13 px grey under it, control right-aligned at x ~1437, expand chevron at x 1426.

---

## 13. Icon mapping (what GearHub needs → source)

Nav icons are **not** files and not a font. They are 24x24 XAML path strings compiled into `PKG\ArmouryCrate.dll` (.NET Native), drawn as 2 layers: a filled background shape in `ControlNartureBrush` (`#2E2E2E`) and an outline/glyph in `ControlPrimaryBrush` (`#F2F2F2`). Selected/disabled states only change the brushes. Full path data is in Appendix A (render with egui `Shape::Path`, or convert to SVG with `viewBox="0 0 24 24"`).

| UI icon | Source |
|---|---|
| Hamburger (pane toggle) | WinUI NavigationView default: font **Segoe Fluent Icons** (fallback Segoe MDL2 Assets) **U+E700** GlobalNavButton, 16 px |
| Pano (home) | ArmouryCrate.dll path A0 (fill) + A1 (outline) |
| Cihazlar | path A27 (fill) + A28 (outline: monitor + hexagon "•••" badge) |
| Aydınlatma ve Aura Sync | path A3 (fill hexagon) + A2 (outline) |
| Senaryo Profili | path A12 (fill bars) + A13 (outline sliders) |
| Makrolar | path A18 (fill) + A19 (outline "M"). Same glyph as file `CC\Twentieth\01_Function icon\ac_function_marco_{n,h,p,d}.svg` |
| Oyun Kitaplığı | path A14 (fill) + A15 (outline folder with gamepad) |
| Araçlar | paths A29..A33 (screwdriver tip/handle, hammer head, wrench A32) |
| İçerik platformu | path A8 (fill) + A9 (outline layers) |
| Promosyon | path A10 (fill circle) + A11 (outline badge with star) |
| Özellik Kitaplığı | path A20 (fill dot) + A21 (outline squares + plus) |
| Kullanıcı merkezi | path A22 (outline only). Same as `CC\Twentieth\00_Common icon\ac_common_user_n.svg` |
| Ayarlar | path A23 (fill gear) + A24 (outline gear). Same as `CC\Twentieth\00_Common icon\ac_common_settings_n.svg` |
| İçerikler download button | `CC\Twentieth\01_Function icon\ac_function_download_{n,h,p,d}.svg` |
| (extra nav icons for other models) | A4/A5 Aura Wallpaper, A6/A7 Matrix/AniMe, A16/A17 Slash, A25/A26 MB/AI Suite, A34/A35 GameFirst, A36/A37 GameVisual/monitor |
| Red stripe section marker | TitleIconControl paths (section 1) |
| Fan mode icons (Pano) | `CC\Twentieth\01_Function icon\ac_function_mb mode_{quiet,standard,turbo,full_speed}_{n,h,p,d}.svg` |
| Aura effect icons | `CC\Twentieth\03_Aura Lighting icon\ac_aura_<effect>_{n,h,s}.svg` (list in section 5) |
| Device-type icons (Aura sync cards, scenario rows) | `CC\Twentieth\02_Device icon\ac_device_{motherboard,keyboard,mouse,headset,graphic card,led,...}_{n,h,p,d}.svg` |
| Promotion / MyASUS / register (title bar) | `CC\Twentieth\01_Function icon\ac_function_promotion_*.svg`, `ac_function_myasus_*.svg`, `CC\Twentieth\00_Common icon\ac_common_register_*.svg` |
| Background art, top-left "20 ANNIVERSARY" | `PKG\ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_common_background_lu.png` (2576x1586 RGBA) |
| Background art, bottom-right ROG eye + rings | `PKG\ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_common_background_rd.png` (2576x1586) |
| Background animation (optional) | `PKG\ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_bg_animation_20th.json`, `ac_bg_animation_logo.json` (Lottie) |
| Device tile: motherboard line art | `CC\ROG\06_Devices\ac_device default_img_motherboard.png` (3367x3367 white on transparent) |
| Device tile: GPU line art | `CC\ROG\06_Devices\ac_device default_img_graphic card.png` |
| Device tile: other fallbacks | `CC\ROG\06_Devices\ac_device default_img_{keyboard,mouse,headset,dongle,...}.png` |
| Device tile: keyboard/mouse/headset photos | `%LOCALAPPDATA%\Packages\B9ECED6F.ArmouryCrate_qmba6cd70vzyy\LocalState\ProductPNG\{90MP0316,90MP02Y0,90YH03W0}*_crop.png` |
| Device tile: OMNI | `PKG\DevicePlugin\Assets\Omni Receiver_1.png` |
| App icon (title bar) | `PKG\ArmouryCrate.Console.Uwp.Core\Assets\AC Logo.png` |
| Theme preview cards | `PKG\ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_*.png` |
| Feature library hero images | `PKG\ArmouryCrate.Console.Uwp.Core\Assets\ac_featureset_img_{playground,content,intelligent}.png` |
| ROG font | `PKG\ArmouryCrate.Console.Uwp.CommonControl\ROGFonts-Regular_0.ttf` (family "ROG Fonts") |

How the nav icons were found: `resources.pri` was dumped with `makepri dump /dt detailed`, and all 703 embedded XBF files were extracted (`SCR\pri\xbf\`). `Shell.xbf` shows that `navView` (Microsoft.UI.Xaml NavigationView) items are built in code (`GetFeatureMenus`, `ACNavigationViewItem`). The UTF-16 strings of `ArmouryCrate.dll` (`SCR\pri\dllstr.txt`, lines 19545..19582) contain the 38 icon paths right after the brush keys `ControlPrimary` and `ControlNarture`. A render of all of them is at `SCR\navsvg\a.png`.

---

## Appendix A: nav icon path data

Not stored in the repo (ASUS artwork). GearHub extracts the 38 paths from the local ArmouryCrate.dll at runtime (src/acui.rs, nav_paths) and caches them in %APPDATA%\GearHub\acnav-<version>.txt. Run `gearhub navicons` to print them.
