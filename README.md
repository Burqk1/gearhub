# GearHub

GearHub, ASUS Armoury Crate ile Corsair iCUE servisinin yerine geçen tek dosyalık bir Windows uygulamasıdır. Rust ile yazıldı. Tepside sessizce çalışır, açıldığında Armoury Crate'in arayüzünü birebir taklit eden bir pencere gösterir ve ayarları doğrudan cihazlara USB HID üzerinden yazar.

Ölçülen fark (ayrıntılar [Performans](#performans) bölümünde):

| | Armoury Crate | GearHub (tepside) |
|---|---|---|
| Süreç | 24 | 1 |
| Bellek (çalışan küme) | ~685 MB | ~10 MB |
| Arka plan CPU | ~49 ms/sn | ~0,4 ms/sn |

> Bu proje sahibinin kendi donanımı için yazıldı. Aşağıdaki cihazlar dışındaki modeller desteklenmez; başka bir cihazla denenmemiştir.

## İçindekiler

- [Desteklenen cihazlar](#desteklenen-cihazlar)
- [Özellikler](#özellikler)
- [Güvenlik kuralları](#güvenlik-kuralları)
- [Kurulum](#kurulum)
- [Kullanım](#kullanım)
- [Komut satırı](#komut-satırı)
- [Dosya konumları](#dosya-konumları)
- [Mimari](#mimari)
- [Arayüz ve ASUS görselleri](#arayüz-ve-asus-görselleri)
- [Performans](#performans)
- [Bilinen sınırlamalar](#bilinen-sınırlamalar)
- [Belgeler](#belgeler)
- [Lisans ve kaynaklar](#lisans-ve-kaynaklar)

## Desteklenen cihazlar

| Cihaz | USB kimliği | Bağlantı | Durum |
|---|---|---|---|
| ROG GLADIUS III Wireless AimPoint (fare) | `0B05:1A72` | 2,4 GHz alıcı, kullanım sayfası `FF01` | Okuma ve yazma |
| ROG AZOTH (klavye) | `0B05:1ACE` | ROG OMNI alıcısı, rapor ID `0x02` | Okuma ve yazma |
| ROG DELTA II (kulaklık) | `0B05:1AFA` | Kendi alıcısı, rapor ID `0xCC` | Okuma ve yazma |
| Corsair H100i PLATINUM (sıvı soğutma) | `1B1C:0C18` | USB | Durum okuma, fan ve pompa ayarı |
| NVIDIA GPU (TUF RTX 3080) | NVML | – | Yalnızca okuma |
| ROG MAXIMUS XI FORMULA (anakart Aura) | `0B05:18A5` | USB | Yalnızca arayüz (önizleme) |

## Özellikler

"Doğrulandı" işareti, ayarın cihaza yazılıp geri okunduğu ve sonra eski değerine döndürüldüğü anlamına gelir. Her doğrulamanın ayrıntısı [docs/PROTOCOLS.md](docs/PROTOCOLS.md) içindedir.

### Fare: GLADIUS III

| Ayar | Komut | Durum |
|---|---|---|
| Profil (1–5) | `51 00` | Doğrulandı |
| DPI aşaması ve DPI değerleri, aşama renkleri | `51 31`, `50 02` | Doğrulandı |
| Raporlama hızı (125–1000 Hz) | `51 31 04` | Doğrulandı |
| Açı yakalama | `51 31 06` | Doğrulandı |
| Kalkış mesafesi (lift-off) | `51 35` | Doğrulandı |
| Uyku süresi ve düşük pil uyarısı | `51 37` | Doğrulandı |
| Aydınlatma (logo, tekerlek, alt bölgeler) | `51 28` | Doğrulandı |
| Düğme atama: fare işlevleri | `51 21` | Doğrulandı |
| Düğme atama: multimedya | `51 21` | Doğrulandı |
| Düğme atama: klavye tuşları (104 tuş) | `51 21` | Doğrulandı |
| Kaydet | `50 03` | Her yazmadan sonra otomatik |
| Makro atama, açı ayarı | – | Yok (bkz. sınırlamalar) |

Sol düğmenin ataması kodda engellidir. Yanlışlıkla değişirse fareyle tıklanamaz.

### Klavye: AZOTH (OMNI alıcısı üzerinden)

| Ayar | Komut | Durum |
|---|---|---|
| 10 aydınlatma efekti, hız, parlaklık, renk | `51 2C` | Doğrulandı |
| Aydınlatmayı kaydet | `50 55` | Doğrulandı |
| Uyku süresi | `51 38` | Doğrulandı |
| Düşük pil uyarısı | `51 3A` | Doğrulandı |
| Güç tasarrufu modu | `51 39` | Doğrulandı |
| OLED hazır animasyonu (6 adet) | `61 00` | Doğrulandı (`21 00` ile geri okunuyor) |
| OLED açma/kapama, parlaklık | `69 00`, `68 00` | Cihaz kabul ediyor, geri okunamıyor |
| OLED saatini eşitleme | `63 00` | Yazıldı, test edilmedi |
| Tuş atama | `51 20` | Cihaz kabul ediyor, geri okunamıyor |
| Kontrol düğmesi işlevleri | – | Önizleme (komut bilinmiyor) |
| Özel OLED görseli, bilgi başlığı, müzik modu | – | Bilerek kapalı |

Klavye tuş atamalarını ve OLED açık/parlaklık değerlerini geri bildirmez. GearHub bunları cihaz kabul ettikten sonra kendi `devstate.txt` dosyasına yazar.

### Kulaklık: DELTA II

| Ayar | Komut | Durum |
|---|---|---|
| Işık açma/kapama, efekt, renk, parlaklık | `51 10`, `51 28` | Doğrulandı |
| Uyku süresi, düşük pil uyarısı | `51 37` | Doğrulandı |
| Donanım ekolayzeri (8 bant, AC'nin profil ve hazır ayarları) | `41 03`, `41 04`, `41 06` | Yazıldı, test edilmedi |
| Yan ses (sidetone) | `41 11`, `61 11` | Yazıldı, test edilmedi |
| Mikrofon gürültü azaltma (3 seviye) | `41 02`, `41 10` | Yazıldı, test edilmedi |

Armoury Crate'teki bas güçlendirme, kompresör, sanal surround, Gürültü Geçidi ve Mükemmel Ses kulaklıkta değil, ASUS'un Windows ses sürücüsünde çalışır. GearHub bunları sağlamaz. Ekolayzer ise kulaklığın kendi donanımında çalıştığı için GearHub kapalıyken de etkin kalır.

Armoury Crate'in gösterdiği 8 bant (125 Hz – 16 kHz), cihazın 10 bandından 2–9 numaralı olanlardır. 32 ve 64 Hz bantlarına dokunulmaz.

### Soğutma: Corsair H100i PLATINUM

- Sıvı sıcaklığı, fan ve pompa devri okunur.
- Fan eğrisi profilleri: Sessiz, Dengeli, Performans, Tam (%100).
- Pompa modları: Sessiz, Dengeli, Ekstrem.
- Corsair servisi açıkken cihaza yazılmaz. Servis her açılışta kendi eğrisini geri yazdığı için GearHub, Ayarlar sayfasından servisi durdurup elle başlatmaya alabilir veya eski haline döndürebilir.

### Diğer sayfalar

- **Pano:** CPU, RAM, disk ve GPU kullanımı; GPU sıcaklığı, fan, güç ve saat hızları; fan modu seçimi.
- **Cihazlar:** tüm cihazlar Armoury Crate'teki kartlarla.
- **Oyun Kitaplığı:** Steam kütüphanesi taranır (`libraryfolders.vdf`, `appmanifest`), kapak görselleriyle listelenir ve `steam://rungameid` ile başlatılır.
- **Ayarlar:** birlikte başlatma, giriş sayfası, çizim stili, düşük pil bildirimi, Corsair servis kontrolü.
- **Tepsi:** sol tık pil durumlarını gösterir. Düşük pilde Windows bildirimi gelir (%20 ve %10).
- Aura, Senaryo Profili, Makrolar, Araçlar, Özellik Kitaplığı ve Kullanıcı merkezi sayfaları görünüş olarak vardır, işlev olarak önizlemedir.

## Güvenlik kuralları

Cihazlara gönderilen her paket `control::Conn::send` içinden geçer ve önce bir izin listesinden kontrol edilir. Listede olmayan komut cihaza hiç ulaşmaz.

- **Ortak izin listesi:** `12 xx` (okuma), `50 02`, `50 03`, `50 55`, `51 xx`, `C0 81`.
- **Cihaza özel ek liste:** tam 2 baytlık önekler. Örneğin kulaklık için yalnızca `41 02`, `41 03`, `41 04`, `41 06`, `41 10`, `41 11`, `41 20`, `61 11`. Klavye için OLED komutları. Bu komutlar diğer cihazlarda reddedilir.
- **`50 40` her zaman yasak.** Bu, DELTA II'de fabrika sıfırlamasıdır. Bir cihazın ek listesinde yer alsa bile reddedilir; birim testi bunu kontrol eder.
- **Hiçbir cihaza yazılmayanlar:** aygıt yazılımı (firmware), önyükleyici, DFU, eşleştirme, eşleştirmeyi kaldırma ve cihaz belleğine makro/görsel yükleme komutları.
- Okumalar zaman aşımında tekrar denenir. Tüm yazmalar mutlak değer taşıdığı için tekrar zararsızdır.
- Cihaz uykudaysa `FF AA` döner. Arayüz bunu "uyandırmak için bir tuşa basın" olarak gösterir; tekrar yazmaz.

## Kurulum

### Hazır sürüm

Her `main` gönderiminde GitHub Actions bir Windows derlemesi üretir. **Actions → Build → son çalıştırma → `gearhub-windows`** içinden `gearhub.exe` indirilir.

### Kaynaktan derleme

Gerekenler: Windows 10/11 ve güncel Rust (stable).

```sh
git clone https://github.com/Burqk1/gearhub.git
cd gearhub
cargo build --release
```

Çıktı: `target\release\gearhub.exe`. Sürüm profili LTO ve `strip` ile derlenir; tek dosyadır, kurulum gerektirmez.

### Kalıcı kurulum

1. `gearhub.exe` dosyasını `%LOCALAPPDATA%\GearHub\` klasörüne kopyalayın.
2. Uygulamayı açın, **Ayarlar → Genel Ayarlar → Birlikte başlat** seçeneğini açın. Bu, `HKCU\...\CurrentVersion\Run` altına `gearhub.exe tray` kaydını ekler.
3. Armoury Crate ve Corsair servisleri cihazlara aynı anda yazmaya çalışır. GearHub'ı kullanırken bunları kapatın.

Güncellemek için: tepsideki GearHub'ı kapatın, yeni `gearhub.exe` dosyasını aynı yere kopyalayın ve yeniden başlatın.

## Kullanım

- `gearhub.exe`: pencereyi açar.
- `gearhub.exe tray`: yalnızca tepside başlar. Pencereye tepsiden çift tıklayarak ulaşılır.

Cihaz sayfaları açıldığında cihazdan güncel ayarlar okunur. Bir ayarı değiştirdiğinizde komut cihaza hemen gönderilir, cihazdan geri okunur ve ekran okunan değeri gösterir. Bir sayfada "önizleme" notu varsa o bölümdeki ayarlar yalnızca arayüzde değişir, cihaza gönderilmez.

Cihazlar yaklaşık 3 dakika boşta kalınca uyur. Bu sırada sayfa bir uyarıyla kilitlenir. Fareyi oynatmak veya klavyede bir tuşa basmak yeterlidir.

## Komut satırı

Teşhis ve donanım testleri için. Her yazma komutu önce mevcut değeri, sonra geri okunan değeri yazdırır.

```text
gearhub probe [-v]            Tüm cihazları salt okunur yoklar
gearhub batt                  Pil durumları
gearhub aio | aio-quiet       H100i durumu / sessiz eğriyi uygula

gearhub mouse read            Tüm fare ayarları
gearhub mouse poll <hz>       125 | 250 | 500 | 1000
gearhub mouse snap <on|off>   Açı yakalama
gearhub mouse stage <0-3>     Etkin DPI aşaması
gearhub mouse dpi <aşama> <değer>
gearhub mouse light ...       Aydınlatma
gearhub mouse profile <0-4>
gearhub mouse energy <kapanma> <düşük pil>
gearhub mouse lod <0|1>       Kalkış mesafesi
gearhub mouse buttons         Düğme atamalarını oku
gearhub mouse bind <kaynak> <hedef>   Onaltılık kodlar, ör. 01E5 0004
gearhub mouse save            50 03

gearhub kb read | raw         Durum, güç
gearhub kb sleep <id>         0..4 = 1/2/3/5/10 dk, 255 = asla
gearhub kb lowbat <yüzde>     0, 10..50
gearhub kb psave <on|off>     Güç tasarrufu
gearhub kb fx <mod> <slow|normal|fast> <parlaklık> <r> <g> <b>
gearhub kb anim [0-5]         OLED animasyonu (argümansız: oku)
gearhub kb oled <on|off>
gearhub kb oledbright <0-100>
gearhub kb bind <kaynak> <hedef>      Onaltılık; hedef = kaynak geri alır
gearhub kb send <bayt...>     Ham paket (izin listesine tabi)
gearhub kb save               50 55

gearhub hs read | audio       Aydınlatma ve güç / ses ayarları
gearhub hs sleep <dk> | lowbat <yüzde>
gearhub hs lighton <on|off> | light <mod> <parlaklık> <r> <g> <b>
gearhub hs eqon <on|off>
gearhub hs eq <10 kazanç, 0..100>
gearhub hs sidetone <on|off> <0-20>
gearhub hs nr <on|off> <0-2>
```

Komut satırı çıktısı yalnızca bir konsoldan (cmd, Git Bash) çalıştırıldığında görünür.

## Dosya konumları

| Yol | İçerik |
|---|---|
| `%APPDATA%\GearHub\config.txt` | Fan profili, pompa modu, başlangıç sayfası, çizim stili |
| `%APPDATA%\GearHub\devstate.txt` | Cihazın geri bildiremediği değerler: klavye tuş atamaları, OLED açık/parlaklık |
| `%APPDATA%\GearHub\battery.txt` | Son bilinen pil değerleri (tepsi için) |
| `%APPDATA%\GearHub\acnav-<sürüm>.txt` | Armoury Crate'ten çıkarılan menü simgesi önbelleği |
| `%LOCALAPPDATA%\GearHub\gearhub.exe` | Önerilen kurulum yeri |

## Mimari

```text
main.rs        Giriş noktası: komut satırı, pencere veya tepsi
app.rs         eframe uygulaması, sayfa durumu, Windows entegrasyonu
acpages.rs     Armoury Crate kabuğu: kenar çubuğu, Pano, Cihazlar, Ayarlar...
devpages.rs    Cihaz sayfaları (fare, klavye, kulaklık, OMNI, anakart, GPU)
acui.rs        AC görünümlü bileşenler, renkler, yazı tipleri, görsel önbelleği
worker.rs      Arka plan iş parçacığı: HidApi sahibi, cihaz işlemleri, yoklama
control/       Cihaz protokolleri (saf paket oluşturucular + birim testleri)
  mod.rs       Conn, izin listesi, NAK işleme
  mouse.rs     GLADIUS III
  keyboard.rs  AZOTH
  headset.rs   DELTA II
hid.rs         hidapi yardımcıları (cihaz bulma, istek/cevap)
aio.rs         Corsair H100i PLATINUM
devices.rs     Pil okumaları
gpu.rs         NVML (salt okunur)
sys.rs         CPU, RAM, disk
games.rs       Steam kütüphanesi
icons.rs       SVG rasterleştirme (resvg)
images.rs      Cihaz fotoğrafları ve arka planlar
probe.rs       Salt okunur teşhis
```

Arayüz cihazlarla hiçbir zaman doğrudan konuşmaz. Arayüz bir `Cmd` gönderir (`Cmd::Mouse(MouseOp::Dpi(..))` gibi). Worker cihazı açar, ayarı yazar, gerekiyorsa kaydeder, geri okur ve sonucu ortak `Snapshot` içine koyar. Arayüz bir sonraki karede bu değeri gösterir. Böylece ekrandaki değer her zaman cihazdan okunan değerdir.

Paket oluşturucular saf fonksiyonlardır ve donanım olmadan test edilir:

```sh
cargo test
```

## Arayüz ve ASUS görselleri

Arayüz, Armoury Crate'in düzenini, renklerini, sekmelerini ve Türkçe metinlerini taklit eder. Ayrıntılı ölçüler [docs/AC_UI_SPEC.md](docs/AC_UI_SPEC.md) içindedir.

ASUS'a ait hiçbir görsel, simge veya yazı tipi bu depoda yoktur. GearHub bunları çalışırken bilgisayarda kurulu Armoury Crate dosyalarından okur:

- **Uygulama paketi:** yeri kayıt defterindeki `AppModel\Repository\Packages` anahtarından bulunur. Buradan simgeler (`CC\Assets\Twentieth\...`), arka planlar ve çizgi çizimler okunur.
- **`ArmouryCrate.dll`:** menü simgeleri buradaki SVG yol verilerinden çıkarılır.
- **`C:\Program Files (x86)\ASUS\ArmouryDevice\View\<cihaz>`:** cihaz çizimleri, fare parça vurguları ve OLED önizlemeleri (6770 = GLADIUS III, 6789 = AZOTH, 6906 = DELTA II).
- **`ProgramData\ASUS\ROG Live Service\DeviceContent`:** ürün fotoğrafları.

Bu dosyalar yoksa ilgili yerlerde yedek çizimler veya boş alan görünür; cihaz kontrolü etkilenmez. `.gitignore` tüm `*.png` dosyalarını dışarıda tutar.

## Performans

Ölçüm tarihi: 28.11.2026. Sistem: i7-9700K (8 çekirdek, 3,6 GHz), 32 GB RAM, RTX 3080, Windows 11. GearHub 0.9.1, Armoury Crate aynı anda çalışırken ve aynı zaman aralığında ölçüldü.

### Boşta (yalnızca tepsi)

| Ölçüt | Armoury Crate | GearHub |
|---|---|---|
| Süreç sayısı | 24 | 1 |
| İş parçacığı | ~870 | 7 |
| Tanıtıcı (handle) | ~15 900 | ~350 |
| Çalışan küme (working set) | ~685 MB | ort. 9,7 MB, en çok 11,3 MB (2 dk) |
| Özel bellek (commit) | ~2 313 MB | ~172 MB |
| CPU | ~49 ms/sn (%0,62 tüm çekirdekler) | ~0,4 ms/sn (%0,005) |

### GearHub'ın diğer durumları

| Durum | Sonuç |
|---|---|
| Tepside başlatma (süreç oluşması) | ~60 ms |
| Pencere açıkken çalışan küme | ~36 MB |
| Pencere açık, Pano önde (canlı veri) | ~20 ms/sn CPU (%0,25) |
| Pencere kapandıktan 10 sn sonra çalışan küme | ~2 MB (sonra ~10 MB'ta sabitlenir) |
| İkinci kez başlatınca pencerenin görünmesi | 100 ms altında |
| `gearhub.exe` boyutu | 6,9 MB |

### Ölçüm yöntemi

- **CPU:** `QueryProcessCycleTime` ile süreç başına CPU döngüsü sayıldı ve nominal saat hızıyla süreye çevrildi. `TotalProcessorTime` kullanılmadı, çünkü 15,6 ms'lik saat tıkıyla örnekleme yapar ve çok kısa işleri hiç saymayabilir.
- **Bellek:** çalışan küme 1 saniyede bir örneklendi. Özel bellek `PrivateMemorySize64` değeridir.
- **Armoury Crate grubu:** `ArmouryCrate*`, `asus_framework`, `ROGLiveService`, `LightingService`, `AsusCertService`, `AsusFanControlService`, `AcPowerNotification`, `ArmourySocketServer`, `ArmourySwAgent`, `ArmouryAudioAgent`, `ArmouryHtmlDebugServer`, `GameSDK`.

### Neden özel bellek çalışan kümeden büyük?

GearHub'ın özel belleğinin büyük kısmı kendi kodu değil, OpenGL penceresi için yüklenen NVIDIA sürücüsüdür. `nvgpucomp64.dll` 110 MB, `nvoglv64.dll` 41 MB, GPU okuması için `nvml.dll` 23 MB tutar. Pencere gizlendikten 3 saniye sonra GearHub `K32EmptyWorkingSet` ile bu sayfaları Windows'a geri verir. Bu yüzden tepsideyken fiziksel bellekte yaklaşık 10 MB kalır. Pencere tekrar açıldığında gereken sayfalar geri yüklenir.

## Bilinen sınırlamalar

- **Kontrol düğmesi (AZOTH):** düğme işlev listesinin protokolü bulunamadı. Sayfa önizlemedir.
- **Makrolar ve özel OLED içerikleri:** cihaz belleğine veri yükler. Bozulma riski nedeniyle uygulanmadı.
- **Kulaklık ses ayarları:** ekolayzer, yan ses ve gürültü azaltma henüz donanımda doğrulanmadı.
- **Klavye tuş atamaları:** klavye mevcut atamaları bildiremez. GearHub dışında (örneğin Armoury Crate ile) yapılan atamalar GearHub'da görünmez.
- **Anakart Aura ve ARGB:** yalnızca arayüz. Kart üzerindeki LED'ler için çekirdek sürücüsü gerekir.
- **Aygıt yazılımı güncellemesi:** yapılmaz. ASUS'un kendi güncelleme aracı kullanılmalıdır.
- Uygulama yalnızca Windows'ta çalışır.

## Belgeler

- [docs/PROTOCOLS.md](docs/PROTOCOLS.md): her cihazın paket yapısı, kaynakları ve donanım doğrulama kayıtları.
- [docs/AC_UI_SPEC.md](docs/AC_UI_SPEC.md): Armoury Crate arayüz ölçüleri, renkleri ve sayfa düzenleri.

## Lisans ve kaynaklar

GPL-3.0-or-later.

Protokol bilgileri şu açık kaynak projelerle karşılaştırılarak doğrulandı. Kod bağımsız olarak yazılmıştır:

- [G-Helper](https://github.com/seerge/g-helper) (GPL-3.0): ASUS fare, klavye ve kulaklık paketleri
- [liquidctl](https://github.com/liquidctl/liquidctl) (GPL-3.0): Corsair Hydro Platinum
- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB): ASUS Aura USB
- [libratbag](https://github.com/libratbag/libratbag), [HeadsetControl](https://github.com/Sapd/HeadsetControl)

Bazı AZOTH komutları (`51 39`, `51 3A`) Armoury Crate'in kendi klavye SDK'sı ve tanı günlükleri incelenerek bulundu.

ASUS, ROG, Armoury Crate ve Corsair kendi sahiplerinin ticari markalarıdır. Bu proje bu şirketlerle ilişkili değildir.
