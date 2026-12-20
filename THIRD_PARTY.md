# Karya pihak ketiga

FPVI adalah GPL-3.0-or-later (lihat `LICENSE`). Semua lisensi di bawah ini cocok dengan GPL-3.0.

## Yang dimuat atau disertakan

| Karya | Oleh | Lisensi | Dipakai untuk |
|---|---|---|---|
| [libfpv](https://github.com/hammerill/libfpv) | hammerill | GPL-3.0 | Mesin penerbangan: Betaflight di dalam proses, input radio, suara motor, kamera |
| [libfpv fork](https://github.com/bwcon/libfpv) | bwcon | GPL-3.0 | Fork yang dipakai. `libfpv.dll` dibuat dari commit `05d11f365ebd4bf94ddff9f5bbddaf0fdf1323e3`. Submodule di `third_party/libfpv-bwcon` |
| [Betaflight](https://github.com/betaflight/betaflight) | Betaflight contributors | GPL-3.0 | Firmware drone, di dalam libfpv |
| [SimITL](https://github.com/AJ92/SimITL) | AJ92 | GPL-3.0 | Jembatan Betaflight ke simulator, di dalam libfpv |
| SDL, libwebsockets, fmt, Dear ImGui | masing-masing penulisnya | zlib, MIT | Di dalam libfpv, lisensinya ada di submodule |
| [ViceHook](https://github.com/0x000NULL/vicehook) v0.27.1 | Ethan Aldrich | MIT | Host script, tidak disertakan di rilis FPVI. Pengguna mengunduhnya sendiri |
| Daftar native dari ScriptHook VI NativeDB | ScriptHook VI contributors | CC BY 4.0 | Id fungsi game di `src/natives.rs`, lewat SDK ViceHook |

`libfpv.dll` di rilis adalah build tanpa perubahan kode dari submodule di atas. Kode sumbernya ada di tautan itu, dan di repo ini sebagai submodule.

## Acuan cara kerja (kode tidak disalin)

FPVI ditulis dari awal dalam Rust. Cara memuat libfpv, kamera script dan urutan sudut Euler, fokus streaming peta, probe tabrakan,
dan tombol dipelajari dari mod berikut, yang berlisensi GPL-3.0:

| Karya | Oleh |
|---|---|
| Vice City FPV | bwcon dan para kontributornya |
| [gtave-fpv](https://github.com/bwcon/gtave-fpv) | bwcon |
| [gtaiv-fpv](https://github.com/hammerill/gtaiv-fpv) | hammerill |

Kredit mereka (NoclipFPV, Printathan, schuberty, DeraFPV, dan lainnya) ada di berkas `THIRD_PARTY.md` proyek Vice City FPV.

## Gambar

Banner di `docs/media/banner.webp` dibuat dengan alat AI untuk proyek ini.
