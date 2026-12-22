# Third-party work

FPVI is GPL-3.0-or-later (see `LICENSE`). Every license below works with GPL-3.0.

## Loaded or shipped

| Work | By | License | Used for |
|---|---|---|---|
| [libfpv](https://github.com/hammerill/libfpv) | hammerill | GPL-3.0 | The flight engine: Betaflight in the process, radio input, motor sound, camera |
| [libfpv fork](https://github.com/bwcon/libfpv) | bwcon | GPL-3.0 | The fork in use. `libfpv.dll` is built from commit `05d11f365ebd4bf94ddff9f5bbddaf0fdf1323e3`. A submodule at `third_party/libfpv-bwcon` |
| [Betaflight](https://github.com/betaflight/betaflight) | Betaflight contributors | GPL-3.0 | The drone firmware, inside libfpv |
| [SimITL](https://github.com/AJ92/SimITL) | AJ92 | GPL-3.0 | The bridge from Betaflight to a simulator, inside libfpv |
| SDL, libwebsockets, fmt, Dear ImGui | their authors | zlib, MIT | Inside libfpv; the licenses are in the submodule |
| [ViceHook](https://github.com/0x000NULL/vicehook) v0.27.1 | Ethan Aldrich | MIT | The script host. Not shipped in the FPVI release; users download it from its official release |
| Natives list from ScriptHook VI NativeDB | ScriptHook VI contributors | CC BY 4.0 | The game's function ids in `src/natives.rs`, through the ViceHook SDK |

The `libfpv.dll` in the release is an unmodified build of the submodule above. Its source is at that link, and in this repository as a submodule.

## How it works

FPVI is written from scratch in Rust. The way libfpv is loaded, the script camera and its Euler order, the map streaming focus, the collision
probes and the keys were learned from the following GPL-3.0 mods:

| Work | By |
|---|---|
| Vice City FPV | bwcon and its contributors |
| [gtave-fpv](https://github.com/bwcon/gtave-fpv) | bwcon |
| [gtaiv-fpv](https://github.com/hammerill/gtaiv-fpv) | hammerill |

Two parts are taken over from Vice City FPV (GPL-3.0): how the game's own HUD is hidden (`src/gamehud.rs`: the function places, their first bytes
and the two UI contexts), and how the game's own race gates are shown (`src/marker.rs`, after its `marker.cpp`). Where the named places lie on the game map was looked up in its area table; the race courses in `src/race.rs` and the square gates are FPVI's own.

Their own credits (NoclipFPV, Printathan, schuberty, DeraFPV and others) are in the `THIRD_PARTY.md` of the Vice City FPV project.

The drone seen in the chase and line of sight views is the game's own race drone. How to place it (`src/body.rs`) also comes from Vice City FPV.

## Images

The `docs/media/ui-*.webp` pictures are drawn by the mod's own UI code (`examples/uishot.rs`).
The logo and the banner (`images/`, and the copies of them in `docs/media` and `src/logo.bgra`) were made with AI tools for this project.
