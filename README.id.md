<p align="center"><a href="README.md">English</a> · <b>Bahasa Indonesia</b></p>

<p align="center">
  <img src="docs/media/fpvi-banner.webp" alt="FPVI" width="100%">
</p>

<p align="center">
  <b>Simulator drone FPV untuk port GTA VI, dengan radio USB dan firmware Betaflight asli.</b><br>
  Ditulis dengan Rust, dimuat lewat ViceHook.
</p>

<p align="center">
  <img alt="versi" src="https://img.shields.io/badge/versi-1.2.0-2ee6c8">
  <img alt="lisensi" src="https://img.shields.io/badge/lisensi-GPL--3.0-blue">
  <img alt="game" src="https://img.shields.io/badge/game-build%201.0.2.1-orange">
  <img alt="platform" src="https://img.shields.io/badge/Windows-10%20%7C%2011-lightgrey">
</p>

<p align="center"><a href="https://abelbrata.github.io/fpvi/"><b>Situs web</b></a> · <a href="https://github.com/abelbrata/fpvi/releases/latest"><b>Unduh</b></a> · <a href="CHANGELOG.md"><b>Changelog</b></a> · <a href="https://ko-fi.com/abelbrata"><b>Traktir kopi</b></a></p>

---

## Isi

- [Tampilan](#tampilan)
- [Fitur](#fitur)
- [Yang dibutuhkan](#yang-dibutuhkan)
- [Cara pasang](#cara-pasang)
- [Terbang pertama kali](#terbang-pertama-kali)
- [Radio dan remote DJI](#radio-dan-remote-dji)
- [Tombol](#tombol)
- [Menu](#menu)
- [Pilihan drone](#pilihan-drone)
- [Balapan](#balapan)
- [Kamikaze](#kamikaze)
- [Titik start dan reset](#titik-start-dan-reset)
- [Performa](#performa)
- [Pembaruan](#pembaruan)
- [Masalah umum](#masalah-umum)
- [Keterbatasan](#keterbatasan)
- [Build dari source](#build-dari-source)
- [Dukungan](#dukungan)
- [Kredit dan lisensi](#kredit-dan-lisensi)

## Tampilan

<p align="center">
  <img src="docs/media/ui-race.webp" alt="Tab RACE" width="49%">
  <img src="docs/media/ui-kamikaze.webp" alt="Tab KAMIKAZE" width="49%">
  <img src="docs/media/ui-drone.webp" alt="Tab DRONE" width="49%">
  <img src="docs/media/ui-fly.webp" alt="Tab FLY" width="49%">
  <img src="docs/media/ui-race-hud.webp" alt="Balapan" width="49%">
  <img src="docs/media/ui-kamikaze-hud.webp" alt="Kamikaze" width="49%">
</p>
<p align="center"><sub>Dirender dari kode UI mod dengan data contoh. Ini bukan tangkapan layar dari dalam game.</sub></p>

## Fitur

- **Betaflight asli di dalam game.** Penerbangan dijalankan oleh firmware Betaflight lewat [libfpv](https://github.com/bwcon/libfpv):
  rates, angle, horizon, air mode, arming, dan turtle mode bekerja seperti di quad sungguhan.
- **Radio USB atau remote DJI.** Radio EdgeTX/OpenTX/RadioMaster dalam mode USB Joystick, dan remote DJI yang tampil sebagai joystick di Windows.
- **Wizard kalibrasi di dalam game** dengan tampilan stik, axis, tombol, dan switch yang hidup. Pilih controller dengan Tab.
- **Tujuh drone,** dari Tinywhoop 65 mm sampai quad freestyle dan racing 5 inci, masing-masing dengan berat, motor, baling-baling, dan baterai sendiri.
- **Preview 3D di menu** yang miring, berputar, dan naik mengikuti stik, jadi setiap channel bisa dicek sebelum terbang.
- **Balapan** di sembilan arena dengan gerbang, putaran, dan rekor waktu yang tersimpan.
- **Mode kamikaze:** drone bermuatan peledak, sasaran yang ditandai, dan ledakan sungguhan dari game.
- **Turtle mode:** jatuh terbalik? **T** membalik drone dan Anda lanjut terbang dari situ.
- **Tampilan bersih:** tekan **H** saat terbang untuk menyembunyikan HUD drone. Minimap dan HUD bawaan game juga bisa disembunyikan.
- **Menu bertab** (mode FLY, RACE, dan KAMIKAZE, lalu DRONE, OPTIONS, dan SETUP). Mode awal **acro**; ada **angle**, **horizon**, dan **radio** (switch Anda yang menentukan).
- **Arm dengan stik** (throttle bawah, yaw kanan, pitch bawah, roll kiri), atau dengan switch.
- **Titik start sendiri:** simpan posisi mana pun, atau pakai waypoint di peta game.
- **Suara motor** dari RPM tiap motor, **HUD** (status, baterai, kecepatan, ketinggian, stik, switch), dan tiga kamera: FPV, chase, line of sight.
- **Ringan:** satu thread untuk radio (sekitar 500 Hz) dan satu untuk simulasi (1 kHz). Rust dengan build rilis LTO, tanpa DLL runtime tambahan.
- Betaflight Configurator bisa tersambung ke `ws://localhost:5761` saat terbang, untuk mengatur PID, rates, dan mode.

## Yang dibutuhkan

| Kebutuhan | Keterangan |
|---|---|
| Windows 10 atau 11 | 64-bit |
| Port GTA VI yang dijalankan lewat runner/launcher | Diuji di **VODKA** (AmericasLauncher), game **build 1.0.2.1** |
| [ViceHook](https://github.com/0x000NULL/vicehook) **v0.27.1** | Host script. FPVI dimuat olehnya |
| Radio atau remote yang tampil sebagai joystick Windows | Opsional. Tanpa radio, drone bisa diterbangkan dengan keyboard (selalu mode angle) |

## Cara pasang

Langkah di bawah memakai folder `mods` milik runner Anda. Di **VODKA** lokasinya di sebelah program `vodka` yang dijalankan launcher:

```
%LOCALAPPDATA%\vodka\mods                                              VODKA dari installer
%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\mods     VODKA yang di-build AmericasLauncher
```

Folder itu sudah ada kalau Anda pernah memasang mod lain (misalnya `worldsmith.dll`). Runner lain: pakai folder `mods`
yang berisi `ViceHook.dll`.

**1. Tutup game.**

**2. Pasang ViceHook** (lewati kalau `ViceHook.dll` sudah ada di folder `mods`).
Unduh `ViceHook-0.27.1-windows-x64.zip` dari [rilis ViceHook](https://github.com/0x000NULL/vicehook/releases/tag/v0.27.1),
lalu salin **hanya `ViceHook.dll`** ke folder `mods`. Jangan salin `ViceMenu.asi` dan `ViceLua.asi`: keduanya menambah menu dan tombol
sendiri yang bisa bentrok dengan mod lain, dan FPVI tidak membutuhkannya.

**3. Pasang FPVI.** Unduh `FPVI-x.y.z.zip` terbaru dari [halaman Releases](https://github.com/abelbrata/fpvi/releases) dan ekstrak.
Salin isi folder `mods` di dalamnya ke folder `mods` runner Anda, sehingga hasilnya:

```
mods\
├── ViceHook.dll
├── FPVI.asi                  <- harus langsung di dalam "mods"
└── FPVI\
    └── libfpv.dll            <- mesin penerbangan (Betaflight)
```

**4. Jalankan game lewat launcher seperti biasa** dan muat save mode cerita.

**5. Cek bahwa FPVI termuat.** Buka `mods\FPVI\fpvi.log`. Barisnya harus memuat `fpvi script running`.
`mods\FPVI\fpvi.ini` dibuat otomatis saat pertama kali jalan. Kalau log tidak ada, lihat [Masalah umum](#masalah-umum).

**Menghapus:** hapus `FPVI.asi` dan folder `FPVI` dari `mods`. Tidak ada yang diubah di berkas game.

## Terbang pertama kali

1. Colok radio, set ke mode **USB Joystick** (EdgeTX: System, Hardware, USB mode), dan nyalakan.
2. Di game, berdiri di tempat lapang lalu tekan **Ctrl+Alt+C**. Ikuti petunjuk wizard di layar (lihat [Radio dan remote DJI](#radio-dan-remote-dji)).
3. Tekan **Ctrl+Alt+D**, lalu klik tombol besar **START FLYING** (atau tekan **Spasi**). **Ctrl+Alt+F** melakukan hal yang sama tanpa menu. Drone muncul 2 m di depan Anda dan kamera pindah ke sudut pandang drone.
4. Arm: nyalakan switch arm, atau lakukan gerakan stik (throttle bawah, yaw kanan, pitch bawah, roll kiri, tahan 1 detik).
5. Naikkan throttle. **Ctrl+Alt+F** lagi untuk mendarat dan kembali ke karakter Anda.

## Radio dan remote DJI

**Cara tercepat:** tekan **Ctrl+Alt+C** (saat tidak terbang). Wizard meminta: stik di tengah dan throttle bawah, lalu roll kanan, pitch ke depan,
throttle atas, yaw kanan, switch arm, dan switch angle. Enter melewati satu langkah, Esc membatalkan tanpa mengubah apa pun.
Hasilnya (axis, arah terbalik, titik tengah) ditulis ke `fpvi.ini` dan langsung dipakai. Di akhir ada **radio check**: gerakkan semuanya,
kotak stik dan switch harus mengikuti.

**Beberapa controller?** Windows menamai hampir semuanya "Microsoft PC-joystick driver", jadi wizard dan menu menampilkan ID USB
(misalnya `[2CA3:1021]` untuk DJI). Tekan **Tab** di wizard untuk berpindah. Pilihan disimpan di `radio.device`; `auto` mendahulukan DJI.

**Manual:**

1. Jalankan `cargo run --release --example rcmon` (atau lihat panel LIVE RADIO di menu), gerakkan satu stik atau switch, dan catat axis yang berubah.
2. Isi `radio.*` di `fpvi.ini`: `radio.roll`, `radio.pitch`, `radio.throttle`, `radio.yaw`, `radio.aux1` (arm), `radio.aux2` (angle), `radio.aux3` sampai `radio.aux6`.
   Nilainya `axis0` sampai `axis5`, `-axisN` (dibalik), `buttonN`, atau `none`.
3. Koreksi per axis bila perlu: `radio.axisN.min`, `.max`, `.center`, `.deadband`.

Catatan:
- Joystick Windows hanya memberi 6 axis dan 32 tombol. Radio dengan lebih banyak channel perlu memakai tombol untuk switch.
- Radio dibaca sekitar 500 kali per detik, hanya selama drone terbang.
- Saat drone di-arm dengan stik, mematikan switch arm selalu men-disarm. Matikan fitur ini dengan `radio.stick_arm = 0`.

## Tombol

| Tombol | Fungsi | Kapan |
|---|---|---|
| **Ctrl+Alt+F** | Luncurkan drone, atau mendarat dan kembali ke pemain | selalu |
| **Ctrl+Alt+D** | Buka atau tutup menu | selalu |
| **Ctrl+Alt+R** | Kembalikan drone ke titik start, diperbaiki. Balapan diulang dari awal | selalu |
| **Ctrl+Alt+S** | Jadikan posisi pemain (atau drone saat terbang) titik start | selalu |
| **Ctrl+Alt+C** | Wizard setup radio | saat tidak terbang |
| **M** | Buka atau tutup menu | saat terbang |
| **L** | Mendarat dan kembali ke pemain | saat terbang |
| **C** | Ganti kamera: FPV, chase, line of sight | saat terbang |
| **Page Up / Page Down** atau **Ctrl + / Ctrl -** | Sudut kamera naik atau turun, 1 derajat tiap tekan, tahan untuk terus. Tersimpan untuk terbang berikutnya | saat terbang |
| **R** | Kembali ke titik start. Saat balapan: ke gerbang terakhir, waktu tetap berjalan | saat terbang |
| **T** | Turtle mode: membalik drone yang jatuh terbalik. Tekan lagi: berhenti | saat terbang |
| **K** | Hentikan balapan atau kamikaze, lalu lanjut terbang bebas | saat terbang |
| **X** | Ledakkan muatan | mode kamikaze |
| **Y** | Pindahkan pemain ke posisi drone dan berhenti terbang | saat terbang |
| **P** | Baling-baling baru | saat terbang |
| **H** | Sembunyikan atau tampilkan HUD drone | saat terbang |

Tombol tanpa Ctrl+Alt hanya aktif saat drone terbang dan menu tertutup. F8 sampai F12 sengaja tidak dipakai (sudah dipakai mod lain).
Semuanya bisa diubah di `fpvi.ini` (`key.*`).

**Tanpa radio** (selalu angle): Enter arm, W/S throttle, A/D yaw, panah pitch dan roll, B beeper.

### Turtle mode

Saat drone terbalik, HUD menampilkan UPSIDE DOWN. Tekan **T**: FPVI melakukan disarm, arm lagi dengan motor berputar terbalik, lalu mendorong drone sampai tegak.
Tahan stik kanan kalau ingin memilih arahnya sendiri. Setelah tegak, turunkan throttle sekali, lalu terbang lagi. Kalau tersangkut, FPVI mencoba sisi lain, lalu menyerah; **R** mengembalikan drone ke titik start.

Bisa juga manual seperti di quad sungguhan: pasang switch di `radio.aux4`, nyalakan, arm, lalu dorong stik.

## Menu

Buka dengan **Ctrl+Alt+D**, di darat maupun saat terbang.

| Tombol | Fungsi |
|---|---|
| Panah atas/bawah | Pilih baris |
| Panah kiri/kanan atau Enter | Ubah nilai |
| **Q** / **E** (atau Page Up/Down) | Tab sebelumnya / berikutnya |
| Esc atau Ctrl+Alt+D | Tutup dan simpan ke `fpvi.ini` |

| Tab | Pengaturan |
|---|---|
| **FLY** | Flight mode (**Acro** bawaan, Angle, Horizon, Radio), Air mode, Start point, Save start here, Start at map waypoint, Forget saved start |
| **RACE** | Arena, jumlah putaran, jenis gerbang, peta lintasan, dan rekor Anda |
| **KAMIKAZE** | Blast, Mark a target, Another target |
| **DRONE** | Drone yang diterbangkan. Arahkan ke namanya untuk melihat preview, Enter memilih |
| **OPTIONS** | Camera, Camera angle, Drone HUD, Analog goggles (Off, Light, Strong: bintik, garis scanline, dan gangguan gambar di kamera FPV), Hide game HUD, Motor sound, Volume |
| **SETUP** | Radio setup, Arm with sticks, Stick display, Performance info, New versions, dan baris versi untuk mengecek atau memasang pembaruan |

Tiga tab pertama adalah mode terbang, tiga lainnya berlaku untuk semua mode.

**Tombol besar** memulai mode yang tab-nya terakhir dibuka: START FLYING, START RACE, atau START KAMIKAZE. Saat mode itu berjalan, tombolnya menjadi LAND, STOP RACE, atau STOP KAMIKAZE. **Spasi** menekannya.
Setelah balapan atau kamikaze dihentikan, Anda tetap terbang bebas. **K** melakukan hal yang sama tanpa membuka menu.

**Mouse:** arahkan untuk memilih, klik untuk mengubah, geser bar volume, klik kanan untuk nilai sebelumnya. Selama menu terbuka, mouse dan
keyboard tidak masuk ke game, kamera diam, dan drone yang sedang terbang di-pause. Dunia gamenya sendiri tetap berjalan.

Di tab FLY, DRONE, dan KAMIKAZE, sisi kanan menampilkan drone yang bergerak mengikuti stik. Di tab lain, panel **Live radio** menampilkan controller yang terbaca,
dua stik, enam switch, dan kisi tombol secara langsung.
Mode **Radio** memberi kendali ke switch AUX2 (angle) dan AUX5 (air mode) di radio Anda. Horizon memakai rentang tengah AUX2,
yang ditambahkan ke Betaflight saat terbang pertama (`aux 6 2 1 1300 1700`).

## Pilihan drone

| Drone | Motor | Baterai | Karakter |
|---|---|---|---|
| Tinywhoop 65 mm | 0702 25000KV | 1S 320 mAh | Mungil dengan pelindung, untuk celah sempit |
| 3 inch | 1407 3600KV | 4S 850 mAh | Kecil, enak di antara gedung |
| 3.5 inch Ultralight | 1404 3800KV | 4S 550 mAh | Sangat ringan dan lincah |
| 4 inch | 1606 3300KV | 4S 850 mAh | Serbaguna dan tangguh |
| **5 inch Freestyle** (bawaan) | 2207 1950KV | 6S 1100 mAh | Bertenaga dan halus |
| 5 inch Racer 6S | 2208 1900KV | 6S 1100 mAh | Cepat dan tajam |
| 5 inch Racer 4S | 2203.5 2800KV | 4S 1300 mAh | Ringkas, respons instan |

Semuanya preset fisik dari libfpv. Pilihan disimpan sebagai `drone.type` di `fpvi.ini`. Memilih drone lain saat terbang menaruhnya di titik start dalam keadaan disarm.

## Balapan

Buka menu, pindah ke **RACE**, pilih arena, lalu tekan **START RACE**. FPVI memuat peta di sana, menaruh gerbang mengikuti permukaan tanah, dan
menempatkan drone di depan gerbang pertama. Arm, lalu terbang menembus gerbang pertama: saat itu waktu mulai berjalan. Gerbang sesudahnya sudah ikut terlihat.

**Gates** menentukan bentuk gerbang:

- **Game** (bawaan): gerbang balap menyala milik game, dengan panah penunjuk arah.
- **Square, Ring, Hexagon, Diamond, Arch**: bingkai dari ring polos milik game. Hanya bukaan yang terlihat yang dihitung.

Semuanya berdiri di dunia game dan diam, juga dengan frame generation (DLSS). Butuh game build 1.0.2.1; di build lain FPVI menggambar bingkai kuning di atas layar, yang sedikit bergetar.

<p align="center"><img src="docs/media/ui-gates.webp" alt="The gate shape shown in the RACE tab" width="80%"></p>

| Arena | Jenis | |
|---|---|---|
| Ocean Beach Slalom | Pantai | Slalom di atas pasir, lalu pulang menyusuri air dengan gas penuh |
| Little Cuba Climb | Kota | Tiap gerbang lebih tinggi dari sebelumnya, lalu menukik panjang ke jalan |
| Downtown Rooftops | Kota | Zigzag dari atap ke atap di antara gedung tinggi |
| Kalaga Crossover | Gunung | Jam pasir melintasi lereng, titik tengahnya dilewati dua kali |
| Buckskin Arrowhead | Rawa | Mata panah besar, rendah di atas rawa, dengan dua tikungan tajam |
| Runway Drag | Kecepatan | Lintasan drag di bandara dengan satu chicane |
| Ocean Beach Trefoil | Pantai | Tiga putaran seperti daun semanggi, dua di atas pasir dan satu di atas laut |
| Moreau Sawmill Maze | Industri | Jarak pendek dan tikungan rapat, untuk drone kecil |
| Around me: figure eight | Di mana saja | Angka delapan di tempat karakter berdiri |

Balapan bisa 1, 2, 3, 5, atau 10 putaran. **R** kembali ke gerbang terakhir, **Ctrl+Alt+R** mengulang dari awal, **K** menghentikan balapan dan Anda lanjut terbang, dan **L** kembali ke karakter.
Rekor tersimpan di `mods\FPVI\best-laps.txt`.

## Kamikaze

Buka tab **KAMIKAZE** dan tekan **START KAMIKAZE**, di darat maupun di udara. **K** menghentikannya. Muatan aman sampai drone sudah arm 1 detik dan berjarak 10 m dari titik start
(HUD berubah dari CHARGE SAFE menjadi CHARGE LIVE). Setelah itu drone meledak saat menabrak, saat **X** ditekan, atau saat switch **AUX3** dinyalakan.
Ledakan terlihat dari luar, lalu drone baru siap di titik start dengan motor mati. Arm lagi untuk terbang: switch dimatikan lalu dinyalakan, atau gerakan stik. R melewati jeda itu.

Dengan **Mark a target**, satu sasaran diberi bingkai merah tebal beserta jenis dan jaraknya, dipilih acak untuk tiap drone: mobil yang berjalan atau parkir, kapal, kereta, dan pesawat, dari 40 sampai 700 m. Pilihannya hanya yang ada di sekitar Anda, jadi untuk kapal mulailah di dekat air. Ledakan dalam 7 m dihitung kena, 12 m untuk kapal dan kereta.
Ledakannya memakai ledakan game sendiri: mobil dan orang di sekitarnya ikut kena, dan polisi bisa mengejar Anda.

## Titik start dan reset

Bawaannya drone mulai 2 m di depan karakter. Untuk memakai titik lain:

- **Di tempat Anda berdiri:** tekan **Ctrl+Alt+S**, atau menu FLY, Save start here. Saat drone terbang, posisi drone yang disimpan.
- **Di peta:** buka peta game, taruh **waypoint**, lalu menu FLY, Start at map waypoint. FPVI memuat peta di sana (sampai 8 detik, Esc membatalkan) dan mencari tanah di bawahnya.
- Pilih **Start point: Saved point** untuk memakainya. **Forget saved start** menghapusnya.

Titik start sekaligus titik reset (Ctrl+Alt+R). Titik tersimpan di `fpvi.ini` (`spawn.*`). Kalau titiknya jauh, peluncuran menunggu petanya dimuat dulu
supaya drone tidak jatuh menembus tanah.

## Performa

Beban terbesar adalah cek tabrakan: libfpv meminta sampai 15 sinar uji per frame, dan tiap sinar dijawab oleh game di thread game.
Di tempat ramai (banyak mobil dan orang) frame rate bisa turun. Aktifkan **SETUP, Performance info** untuk melihat FPS dan biaya cek tabrakan di pojok layar.

**Resolusi tidak bisa diubah dari mod ini.** ViceHook tidak punya perintah untuk itu, dan di VODKA resolusi output hanya dibaca saat game dimulai.
Kalau terasa berat, pakai menu **F10 milik VODKA** (langsung saat bermain): **Upscaler mode** (quality, balanced, performance) mengatur
resolusi render internal, dan di sana juga ada jarak detail objek serta kepadatan pejalan kaki dan lalu lintas. Matikan juga frame generation
(DLSS) saat terbang karena menambah latensi input.

## Pembaruan

Saat game dimulai, FPVI mengecek halaman Releases di repo ini dan memberi tahu kalau ada versi baru.
Buka menu, pindah ke **SETUP**, lalu tekan **Install** di baris terakhir. Versi baru berjalan saat game dimulai berikutnya.
Pengaturan, kalibrasi, dan rekor Anda tetap ada.

**New versions** di tab yang sama (`update.mode` di `fpvi.ini`) mengatur perilakunya:

| Pilihan | |
|---|---|
| Tell me (`ask`) | Bawaan: Anda diberi tahu, tidak ada yang dipasang sebelum Anda menyetujuinya |
| Automatic (`auto`) | Versi baru diunduh dan dipasang sendiri |
| Off (`off`) | FPVI tidak online kecuali Anda menekan **Check** |

Berkas diambil lewat HTTPS dari GitHub dan dicocokkan dengan SHA-256 di rilis. Kalau ada yang salah, versi Anda tidak berubah.
Pengecekan ini hanya permintaan web biasa yang memuat nama dan versi FPVI.

## Masalah umum

| Gejala | Yang dicek |
|---|---|
| Tidak ada `fpvi.log` | `ViceHook.dll` belum termuat, atau `FPVI.asi` tidak langsung di dalam `mods`. Lihat `ViceHook.log` di folder yang sama: harus ada baris `plugin FPVI.asi loaded` |
| Log berisi "libfpv.dll is missing" | `libfpv.dll` harus ada di `mods\FPVI` |
| Radio tidak terbaca | Radio harus mode **USB Joystick** dan muncul di Pengaturan Windows, Game Controllers. Di wizard tekan **Tab** untuk memilih controller lain |
| Drone tidak mau arm | HUD menampilkan alasannya. Biasanya throttle belum di bawah, atau switch arm belum di posisi yang dipetakan |
| Tombol Ctrl+Alt tidak bereaksi saat terbang | Perbarui ke 1.2.0. **M** (menu) dan **L** (mendarat) juga bekerja tanpa Ctrl dan Alt |
| Tombol Ctrl+Alt tidak bereaksi | Pastikan jendela game yang aktif (ViceHook hanya menyampaikan tombol saat game fokus). Log mencatat `key: ctrl+alt+...` setiap kali tombol sampai |
| Kamera miring atau terbalik | Kirim `fpvi.log` dan jelaskan kejadiannya |
| Frame rate turun | Lihat [Performa](#performa) |

Kalau melapor masalah, sertakan `mods\FPVI\fpvi.log` dan `mods\ViceHook.log`.

## Keterbatasan

- Diuji di VODKA, game build 1.0.2.1. Build game lain belum diuji, dan ViceHook mungkin tidak mengenalinya.
- Belum ada model 3D drone di dunia game, baru di menu (kamera chase dan line of sight tidak menampilkan drone), efek lensa fisheye, OSD bergaya Betaflight, atau trik freestyle.
- Lintasan balap ditaruh di atas tanah secara otomatis. Kalau ada gerbang di tempat yang janggal, sebutkan arenanya dan kirim `fpvi.log`.
- Menyembunyikan HUD bawaan game hanya bekerja di game build 1.0.2.1. Di build lain HUD itu tetap tampil.
- Suara motor tidak mengecil menurut jarak di kamera chase dan LOS.
- Mode keyboard dan gamepad cadangan libfpv selalu angle.
- `libfpv.dll` di rilis dibuat dari bwcon/libfpv pada commit `05d11f3` (cabang utama), bukan cabang `sync-1.6.1`.

## Berkas

```
mods\FPVI.asi
mods\FPVI\libfpv.dll      mesin penerbangan (Betaflight)
mods\FPVI\fpvi.ini        pengaturan
mods\FPVI\best-laps.txt   rekor putaran
mods\FPVI\fpvi.log        log (kirim ini kalau ada masalah)
mods\FPVI\fpv-data\       setelan Betaflight dan preset drone
```

## Build dari source

Butuh Rust (stable, target MSVC).

```powershell
cargo test                                                    # 121 test: kalibrasi, arming, tombol, balapan, menu, tata letak
cargo build --release --lib                                   # hasil: target\release\fpvi.dll -> ganti nama jadi FPVI.asi
cargo run --release --example fpvsmoke -- path\ke\libfpv.dll  # uji libfpv tanpa game
cargo run --release --example rcmon                           # pantau axis dan tombol radio
cargo run --release --example presets -- path\ke\libfpv.dll   # terbangkan semua jenis drone tanpa game
cargo run --release --example uishot -- suatu\folder          # gambar menu dan HUD ke SVG

# mainkan mod jadi di dunia tiruan: tombol, balapan, kamikaze, dan turtle mode
cargo build --release --examples
target\release\examples\mockgame.exe target\release\fpvi.dll path\ke\libfpv.dll
```

`libfpv.dll` dibuat dari [bwcon/libfpv](https://github.com/bwcon/libfpv) (submodule di `third_party/libfpv-bwcon`) dengan MSYS2 mingw64
(gcc, cmake, ninja):

```powershell
git clone --recurse-submodules https://github.com/abelbrata/fpvi.git
```

Dua jebakan di Windows: pakai **Git Windows** (bukan Git MSYS2) saat configure agar patch terpasang lengkap
(`core.autocrlf=false` di submodule `SimITL` dan `betaflight`), dan set `TMP`, `TEMP`, `TMPDIR` ke path berformat Windows saat link.
`tools\abi_check.c` mencetak ukuran struct libfpv dan harus cocok dengan test di `src\fpv.rs`.

## Dukungan

FPVI gratis. Kalau Anda menikmatinya, Anda bisa [mentraktir saya kopi di Ko-fi](https://ko-fi.com/abelbrata).

## Kredit dan lisensi

FPVI berlisensi **GPL-3.0-or-later** (lihat [LICENSE](LICENSE)), sama dengan libfpv yang memuat Betaflight.
Kredit lengkap ada di [THIRD_PARTY.md](THIRD_PARTY.md). Ringkasnya:

- [libfpv](https://github.com/hammerill/libfpv) oleh **hammerill**, dan fork [bwcon/libfpv](https://github.com/bwcon/libfpv) oleh **bwcon**.
  Memuat [Betaflight](https://github.com/betaflight/betaflight), SimITL, SDL, libwebsockets, fmt, dan Dear ImGui.
- [ViceHook](https://github.com/0x000NULL/vicehook) oleh **Ethan Aldrich** (MIT): host script dan fungsi yang diikat di `src/hook.rs`.
- Acuan cara kerja (kamera script, fokus streaming peta, probe tabrakan, memuat libfpv): Vice City FPV dan gtave-fpv oleh **bwcon**, dan gtaiv-fpv oleh **hammerill**.
  FPVI adalah penulisan ulang dalam Rust yang mengikuti cara itu. Satu hal yang diambil langsung adalah cara menyembunyikan HUD game (`src/gamehud.rs`), dari Vice City FPV. Lintasan dan gerbang perseginya rancangan FPVI sendiri; kode yang menampilkan gerbang balap milik game (`src/marker.rs`) juga mengikuti Vice City FPV.
- Daftar perintah game (id native) berasal dari ScriptHook VI NativeDB (CC BY 4.0), lewat SDK ViceHook.

FPVI adalah proyek komunitas dan tidak berafiliasi dengan pembuat game, ViceHook, atau libfpv.
