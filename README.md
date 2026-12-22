<p align="center"><b>English</b> · <a href="README.id.md">Bahasa Indonesia</a></p>

<p align="center">
  <img src="docs/media/fpvi-banner.webp" alt="FPVI" width="100%">
</p>

<p align="center">
  <b>An FPV drone simulator for the GTA VI port, flown with a USB radio and real Betaflight firmware.</b><br>
  Written in Rust, loaded through ViceHook.
</p>

<p align="center"><a href="https://abelbrata.github.io/fpvi/"><b>Website</b></a> · <a href="https://github.com/abelbrata/fpvi/releases/latest"><b>Download</b></a> · <a href="CHANGELOG.md"><b>Changelog</b></a> · <a href="https://ko-fi.com/abelbrata"><b>Buy me a coffee</b></a></p>

<p align="center">
  <img alt="version" src="https://img.shields.io/badge/version-1.2.0-2ee6c8">
  <img alt="license" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="game" src="https://img.shields.io/badge/game-build%201.0.2.1-orange">
  <img alt="platform" src="https://img.shields.io/badge/Windows-10%20%7C%2011-lightgrey">
</p>

---

## Contents

- [Preview](#preview)
- [Features](#features)
- [Requirements](#requirements)
- [Installation](#installation)
- [Your first flight](#your-first-flight)
- [Radio and DJI remote](#radio-and-dji-remote)
- [Keys](#keys)
- [Menu](#menu)
- [Drones](#drones)
- [Racing](#racing)
- [Kamikaze](#kamikaze)
- [Start and reset point](#start-and-reset-point)
- [Performance](#performance)
- [Updates](#updates)
- [Troubleshooting](#troubleshooting)
- [Limitations](#limitations)
- [Building from source](#building-from-source)
- [Support](#support)
- [Credits and license](#credits-and-license)

## Preview

<p align="center">
  <img src="docs/media/ui-race.webp" alt="RACE tab" width="49%">
  <img src="docs/media/ui-kamikaze.webp" alt="KAMIKAZE tab" width="49%">
  <img src="docs/media/ui-drone.webp" alt="DRONE tab" width="49%">
  <img src="docs/media/ui-fly.webp" alt="FLY tab" width="49%">
  <img src="docs/media/ui-race-hud.webp" alt="Racing" width="49%">
  <img src="docs/media/ui-kamikaze-hud.webp" alt="Kamikaze" width="49%">
</p>
<p align="center"><sub>Rendered from the mod's own UI code with sample data. These are not in-game screenshots.</sub></p>

## Features

- **Real Betaflight inside the game.** Flight is run by Betaflight firmware through [libfpv](https://github.com/bwcon/libfpv):
  rates, angle, horizon, air mode, arming and turtle mode behave like on a real quad.
- **USB radio or DJI remote.** EdgeTX/OpenTX/RadioMaster radios in USB Joystick mode, and DJI remotes that show up as a joystick in Windows.
- **In-game calibration wizard** with live sticks, axes, buttons and switches. Pick the controller with Tab.
- **Seven drones,** from a 65 mm Tinywhoop to 5 inch freestyle and racing quads, each with its own weight, motors, props and battery.
- **A 3D preview in the menu** that tilts, turns and climbs with your sticks, so you can see that every channel is right before you fly.
- **Racing** in nine arenas with gates, laps and saved best times.
- **Kamikaze mode:** a drone with a charge, a marked target and a real explosion.
- **Turtle mode:** crashed on its back? **T** flips the drone over and you fly on from there.
- **A clean picture:** press **H** in flight to hide the drone HUD. The game's own minimap and HUD can go away too.
- **Tabbed menu** (the modes FLY, RACE and KAMIKAZE, then DRONE, OPTIONS and SETUP). **Acro** is the default mode; **angle**, **horizon** and **radio** (your own switch decides) are available.
- **Arm with sticks** (throttle down, yaw right, pitch down, roll left) or with a switch.
- **Your own start point:** save any position, or use the waypoint you set on the game map.
- **Motor sound** from each motor's RPM, a **HUD** (status, battery, speed, altitude, sticks, switches) and three cameras: FPV, chase and line of sight.
- **Light on the game:** one thread for the radio (about 500 Hz) and one for the simulation (1 kHz). A release build of Rust with LTO and no extra runtime DLLs.
- Betaflight Configurator can connect to `ws://localhost:5761` while you fly, to tune PIDs, rates and modes.

## Requirements

| Requirement | Notes |
|---|---|
| Windows 10 or 11 | 64-bit |
| The GTA VI port, started through a runner/launcher | Tested on **VODKA** (AmericasLauncher), game **build 1.0.2.1** |
| [ViceHook](https://github.com/0x000NULL/vicehook) **v0.27.1** | The script host. FPVI is loaded by it |
| A radio or remote that appears as a Windows joystick | Optional. Without one you can fly with the keyboard (always angle mode) |

## Installation

These steps use your runner's `mods` folder. For **VODKA** it is the one next to the `vodka` program your launcher starts:

```
%LOCALAPPDATA%\vodka\mods                                              VODKA from its installer
%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\mods     VODKA built by AmericasLauncher
```

The folder already exists if you have installed other mods (for example `worldsmith.dll`). For another runner, use the `mods` folder
that contains `ViceHook.dll`.

**1. Close the game.**

**2. Install ViceHook** (skip this if `ViceHook.dll` is already in the `mods` folder).
Download `ViceHook-0.27.1-windows-x64.zip` from the [ViceHook release](https://github.com/0x000NULL/vicehook/releases/tag/v0.27.1)
and copy **only `ViceHook.dll`** into the `mods` folder. Do not copy `ViceMenu.asi` or `ViceLua.asi`: they add their own menu and keys,
which can clash with other mods, and FPVI does not need them.

**3. Install FPVI.** Download the latest `FPVI-x.y.z.zip` from the [Releases page](https://github.com/abelbrata/fpvi/releases) and extract it.
Copy the contents of the `mods` folder inside it into your runner's `mods` folder, so that you end up with:

```
mods\
├── ViceHook.dll
├── FPVI.asi                  <- must sit directly inside "mods"
└── FPVI\
    └── libfpv.dll            <- the flight engine (Betaflight)
```

**4. Start the game through your launcher as usual** and load a story-mode save.

**5. Check that FPVI loaded.** Open `mods\FPVI\fpvi.log`. It should contain `fpvi script running`.
`mods\FPVI\fpvi.ini` is created automatically the first time. If the log is missing, see [Troubleshooting](#troubleshooting).

**Update by hand:** copy the two files from a newer zip over the old ones. From 1.2.0 on FPVI can also [update itself](#updates).

**Uninstall:** delete `FPVI.asi` and the `FPVI` folder from `mods`. Nothing in the game's own files is changed.

## Your first flight

1. Plug in your radio, set it to **USB Joystick** mode (EdgeTX: System, Hardware, USB mode), and turn it on.
2. In the game, stand somewhere open and press **Ctrl+Alt+C**. Follow the wizard on screen (see [Radio and DJI remote](#radio-and-dji-remote)).
3. Press **Ctrl+Alt+D** and click the big **START FLYING** button (or press **Space**). **Ctrl+Alt+F** does the same without the menu. The drone appears 2 m in front of you and the camera switches to the drone's view.
4. Arm: turn on the arm switch, or do the stick gesture (throttle down, yaw right, pitch down, roll left, hold for 1 second).
5. Raise the throttle. Press **Ctrl+Alt+F** again to land and get your character back.

## Radio and DJI remote

**Quickest way:** press **Ctrl+Alt+C** (while not flying). The wizard asks for: sticks centered and throttle down, then roll right, pitch forward,
throttle up, yaw right, the arm switch and the angle switch. Enter skips a step, Esc cancels without changing anything.
The result (axes, inverted directions, centers) is written to `fpvi.ini` and used right away. At the end there is a **radio check**:
move everything and the stick boxes and switches must follow.

**Several controllers?** Windows names almost all of them "Microsoft PC-joystick driver", so the wizard and the menu show the USB ID
(for example `[2CA3:1021]` for a DJI). Press **Tab** in the wizard to switch. The choice is saved as `radio.device`; `auto` prefers a DJI.

**Manually:**

1. Run `cargo run --release --example rcmon` (or watch the LIVE RADIO panel in the menu), move one stick or switch and note which axis changes.
2. Fill in `radio.*` in `fpvi.ini`: `radio.roll`, `radio.pitch`, `radio.throttle`, `radio.yaw`, `radio.aux1` (arm), `radio.aux2` (angle), `radio.aux3` to `radio.aux6`.
   Values are `axis0` to `axis5`, `-axisN` (inverted), `buttonN`, or `none`.
3. Correct single axes if needed: `radio.axisN.min`, `.max`, `.center`, `.deadband`.

Notes:
- A Windows joystick only has 6 axes and 32 buttons. A radio with more channels needs buttons for its switches.
- The radio is read about 500 times per second, and only while the drone is flying.
- When the drone was armed with the sticks, turning the arm switch off always disarms. Turn the gesture off with `radio.stick_arm = 0`.

## Keys

| Key | Action | When |
|---|---|---|
| **Ctrl+Alt+F** | Launch the drone, or land and go back to the player | always |
| **Ctrl+Alt+D** | Open or close the menu | always |
| **Ctrl+Alt+R** | Put the drone back at the start point, repaired. A race starts over | always |
| **Ctrl+Alt+S** | Make the player's position (or the drone's, while flying) the start point | always |
| **Ctrl+Alt+C** | Radio setup wizard | when not flying |
| **M** | Open or close the menu | while flying |
| **L** | Land and go back to the player | while flying |
| **C** | Switch camera: FPV, chase, line of sight | while flying |
| **Page Up / Page Down** or **Ctrl + / Ctrl -** | Camera angle up or down, 1 degree a press, hold for more. Saved for the next flight | while flying |
| **R** | Back to the start point. In a race: back to the last gate, the clock keeps running | while flying |
| **T** | Turtle mode: flip a drone that lies on its back over. Again: stop | while flying |
| **K** | Stop the race or the kamikaze run and fly on freely | while flying |
| **X** | Set off the charge | in kamikaze mode |
| **Y** | Move the player to the drone and stop flying | while flying |
| **P** | New propellers | while flying |
| **H** | Hide or show the drone HUD | while flying |

Keys without Ctrl+Alt only work while the drone is flying and the menu is closed. F8 to F12 are deliberately unused (other mods use them).
Everything can be changed in `fpvi.ini` (`key.*`).

**Without a radio** (always angle): Enter arms, W/S throttle, A/D yaw, arrow keys pitch and roll, B beeper.

### Turtle mode

When the drone lies on its back the HUD says UPSIDE DOWN. Press **T**: FPVI disarms, arms again with the motors running backwards and pushes the drone over.
Hold the right stick to choose the side yourself. When it is upright, pull the throttle down once and fly on. If it is stuck, FPVI tries the other sides, then gives up; **R** puts it back at the start.

You can also do it all by hand, as on a real quad: put a switch on `radio.aux4`, turn it on, arm and push the stick.

## Menu

Open it with **Ctrl+Alt+D**, on foot or while flying.

| Key | Action |
|---|---|
| Up / Down arrows | Select a row |
| Left / Right arrows or Enter | Change the value |
| **Q** / **E** (or Page Up/Down) | Previous / next tab |
| Esc or Ctrl+Alt+D | Close, and save to `fpvi.ini` |

| Tab | Settings |
|---|---|
| **FLY** | Flight mode (**Acro** by default, Angle, Horizon, Radio), Air mode, Start point, Save start here, Start at map waypoint, Forget saved start |
| **RACE** | Arena, Laps, Gates, with a map of the course and your best lap |
| **KAMIKAZE** | Blast size, Mark a target, Another target |
| **DRONE** | The drone to fly. Move over a name to preview it, Enter picks it |
| **OPTIONS** | Camera, Camera angle, Drone HUD, Analog goggles (Off, Light, Strong: grain, scan lines and interference in the FPV view), Hide game HUD, Motor sound, Volume |
| **SETUP** | Radio setup, Arm with sticks, Stick display, Performance info, New versions, and a row with your version to check or install |

The first three tabs are the ways to fly, the other three hold for all of them.

**The big button** starts the mode whose tab you opened last: START FLYING, START RACE or START KAMIKAZE. While it runs, the same button says LAND, STOP RACE or STOP KAMIKAZE. **Space** presses it.
Stopping a race or a kamikaze run leaves you in free flight, and so does **K** without the menu.

**Mouse:** point to select, click to change or pick, drag the volume, right click for the previous value. While the menu is open the mouse and
keyboard stay out of the game, the view on foot stands still and a drone in the air is paused. The game world itself keeps running.

On FLY, DRONE and KAMIKAZE the right side shows the drone moving with your sticks. On the other tabs the **Live radio** panel shows the controller that is read,
both sticks, six switches and the button grid in real time.
**Radio** mode hands control to your radio's AUX2 (angle) and AUX5 (air mode) switches. Horizon uses the middle range of AUX2,
which is added to Betaflight on the first flight (`aux 6 2 1 1300 1700`).

## Drones

| Drone | Motors | Battery | Character |
|---|---|---|---|
| Tinywhoop 65 mm | 0702 25000KV | 1S 320 mAh | Tiny and ducted, for tight gaps |
| 3 inch | 1407 3600KV | 4S 850 mAh | Small, good between buildings |
| 3.5 inch Ultralight | 1404 3800KV | 4S 550 mAh | Very light and agile |
| 4 inch | 1606 3300KV | 4S 850 mAh | Tough all-rounder |
| **5 inch Freestyle** (default) | 2207 1950KV | 6S 1100 mAh | Strong and smooth |
| 5 inch Racer 6S | 2208 1900KV | 6S 1100 mAh | Fast and sharp |
| 5 inch Racer 4S | 2203.5 2800KV | 4S 1300 mAh | Compact, instant response |

These are libfpv's physical presets. The choice is saved as `drone.type` in `fpvi.ini`. Picking another drone while flying puts it at the start point, disarmed.

## Racing

Open the menu, go to **RACE**, choose an arena and press **START RACE**. FPVI loads the map there, places the gates over the ground and puts
your drone in front of the first one. Arm and fly through the first gate: that starts the clock. The one after it is already showing.

**Gates** chooses how they look:

- **Game** (default): the game's own glowing race gate, with an arrow that points the way.
- **Square, Ring, Hexagon, Diamond, Arch**: frames made of the game's own plain rings. Only the opening you see counts.

All of them stand in the world and hold still, also with frame generation (DLSS). They need game build 1.0.2.1; on others FPVI draws yellow frames over the picture, which shake a little.

<p align="center"><img src="docs/media/ui-gates.webp" alt="The gate shape shown in the RACE tab" width="80%"></p>

| Arena | Kind | |
|---|---|---|
| Ocean Beach Slalom | Beach | Left, right, left down the sand, then home along the water with the throttle open. |
| Little Cuba Climb | City | Every gate is higher than the last, up past the roofs. Then one long dive back to the street. |
| Downtown Rooftops | City | Zigzag from roof to roof between the towers. The gates sit on whatever is below them. |
| Kalaga Crossover | Mountain | An hourglass across the slopes. You pass the middle twice, from both sides. |
| Buckskin Arrowhead | Wetland | A huge arrowhead, low over the swamp. Two long straights and two very sharp corners. |
| Runway Drag | Speed | A drag strip at the airport with a chicane to spoil it. Full throttle, then brake. |
| Ocean Beach Trefoil | Coast | Three loops like a clover leaf, two on the sand and one out over the sea. Always turning. |
| Moreau Sawmill Maze | Industrial | Short legs and tight turns at the sawmill. Made for small drones. |
| Around me: figure eight | Anywhere | A figure eight set up where your character stands. Works in any open place. |

Races have 1, 2, 3, 5 or 10 laps. **R** goes back to the last gate, **Ctrl+Alt+R** starts over, **K** stops the race and you fly on, **L** gives you your character back.
Best laps are kept in `mods\FPVI\best-laps.txt`.

## Kamikaze

Open the **KAMIKAZE** tab and press **START KAMIKAZE**, on foot or in the air. **K** stops it. The charge is safe until the drone has been armed for 1 second and is 10 m from the start
(the HUD changes from CHARGE SAFE to CHARGE LIVE). Then it goes off when you hit something, when you press **X**, or when you switch on **AUX3**.
You see the blast from outside, and a new drone waits at the start with its motors off. Arm it again to fly: switch off and on, or the stick gesture. R skips the wait.

With **Mark a target** on, something real gets a thick red frame with its kind and distance, picked at random for every drone: moving or parked cars, boats, trains and aircraft, from 40 to 700 m away. It can only be what the game has around you, so for boats start near the water. An explosion within 7 m counts as a hit, 12 m for boats and trains.
The explosions are the game's own: they damage cars and people around them and can get the police after you.

## Start and reset point

By default the drone starts 2 m in front of your character. To use another point:

- **Where you stand:** press **Ctrl+Alt+S**, or menu FLY, Save start here. While the drone is flying, the drone's position is saved.
- **On the map:** open the game map, place a **waypoint**, then menu FLY, Start at map waypoint. FPVI loads the map there (up to 8 seconds, Esc cancels) and looks for the ground below.
- Choose **Start point: Saved point** to use it. **Forget saved start** removes it.

The start point is also the reset point (Ctrl+Alt+R). It is stored in `fpvi.ini` (`spawn.*`). If the point is far away, the launch waits for the map to load
so the drone does not fall through the ground.

## Performance

The biggest cost is the collision check: libfpv asks for up to 15 test rays per frame, and the game answers each one on the game thread.
In busy places (many cars and people) the frame rate can drop. Turn on **SETUP, Performance info** to see the FPS and the collision cost in the corner.

**The resolution cannot be changed from this mod.** ViceHook has no call for it, and in VODKA the output resolution is only read when the game starts.
If it feels heavy, use **VODKA's own F10 menu** (live, while playing): **Upscaler mode** (quality, balanced, performance) sets the
internal render resolution, and it also has object detail distance and pedestrian and traffic density. Also turn frame generation
(DLSS) off while flying, because it adds input latency.

## Updates

When the game starts, FPVI looks on this repository's Releases page for a newer version and tells you if there is one.
Open the menu, go to **SETUP** and press **Install** on the last row. The new version runs the next time you start the game.
Your settings, calibration and best laps stay.

**New versions** in the same tab (`update.mode` in `fpvi.ini`) sets what happens:

| Setting | |
|---|---|
| Tell me (`ask`) | The default: you get a message, nothing is installed until you say so |
| Automatic (`auto`) | New versions are downloaded and installed by themselves |
| Off (`off`) | FPVI does not go online unless you press **Check** |

Files are fetched over HTTPS from GitHub and compared with the SHA-256 in the release. If anything is wrong, your version stays as it is.
The check sends nothing but a normal web request with the name and version of FPVI.

## Troubleshooting

| Symptom | What to check |
|---|---|
| There is no `fpvi.log` | `ViceHook.dll` did not load, or `FPVI.asi` is not directly inside `mods`. Look at `ViceHook.log` in the same folder: it should have a line `plugin FPVI.asi loaded` |
| The log says "libfpv.dll is missing" | `libfpv.dll` must be in `mods\FPVI` |
| The radio is not read | The radio must be in **USB Joystick** mode and show up in Windows Settings, Game Controllers. In the wizard press **Tab** to choose another controller |
| The drone will not arm | The HUD shows the reason. Usually the throttle is not down yet, or the arm switch is not at the mapped position |
| Ctrl+Alt keys do nothing while flying | Update to 1.2.0. **M** (menu) and **L** (land) also work without Ctrl and Alt |
| Ctrl+Alt keys do nothing | Make sure the game window is the active one (ViceHook only passes keys while the game has focus). The log records `key: ctrl+alt+...` every time a key arrives |
| The camera is tilted or upside down | Send `fpvi.log` and describe what happened |
| The frame rate drops | See [Performance](#performance) |

When reporting a problem, include `mods\FPVI\fpvi.log` and `mods\ViceHook.log`.

## Limitations

- Tested on VODKA with game build 1.0.2.1. Other builds are untested, and ViceHook may not recognise them.
- There is no 3D drone model in the game world yet, only in the menu (the chase and line-of-sight cameras do not show the drone), no fisheye lens effect, no Betaflight-style OSD and no freestyle tricks.
- The race courses are laid over the ground automatically. If a gate ends up in an awkward place, report the arena and send `fpvi.log`.
- Hiding the game's own HUD only works on game build 1.0.2.1. On another build it stays visible.
- Motor sound does not get quieter with distance in the chase and line-of-sight cameras.
- libfpv's keyboard and gamepad fallback is always angle mode.
- The `libfpv.dll` in the release is built from bwcon/libfpv at commit `05d11f3` (the main branch), not the `sync-1.6.1` branch.

## Files

```
mods\FPVI.asi
mods\FPVI\libfpv.dll      the flight engine (Betaflight)
mods\FPVI\fpvi.ini        settings
mods\FPVI\best-laps.txt   best laps
mods\FPVI\fpvi.log        log (send this when something goes wrong)
mods\FPVI\fpv-data\       Betaflight settings and drone presets
```

## Building from source

You need Rust (stable, MSVC target).

```powershell
cargo test                                                    # 121 tests: calibration, arming, keys, races, menu, screen layout
cargo build --release --lib                                   # result: target\release\fpvi.dll -> rename to FPVI.asi
cargo run --release --example fpvsmoke -- path\to\libfpv.dll  # test libfpv without the game
cargo run --release --example rcmon                           # watch the radio's axes and buttons
cargo run --release --example presets -- path\to\libfpv.dll   # fly every drone type without the game
cargo run --release --example uishot -- some\folder           # draw the menu and HUD to SVG

# play the finished mod in a made-up world: shortcuts, a race, a kamikaze run and turtle mode
cargo build --release --examples
target\release\examples\mockgame.exe target\release\fpvi.dll path\to\libfpv.dll

python tools\release.py                                       # pack a release, with update.txt for the updater
```

`libfpv.dll` is built from [bwcon/libfpv](https://github.com/bwcon/libfpv) (a submodule in `third_party/libfpv-bwcon`) with MSYS2 mingw64
(gcc, cmake, ninja):

```powershell
git clone --recurse-submodules https://github.com/abelbrata/fpvi.git
```

Two traps on Windows: use **Windows Git** (not MSYS2 Git) when configuring so the patches apply completely
(`core.autocrlf=false` in the `SimITL` and `betaflight` submodules), and set `TMP`, `TEMP` and `TMPDIR` to Windows-style paths when linking.
`tools\abi_check.c` prints libfpv's struct sizes, which must match the tests in `src\fpv.rs`.

## Support

FPVI is free. If you enjoy flying it, you can [buy me a coffee on Ko-fi](https://ko-fi.com/abelbrata).

## Credits and license

FPVI is licensed **GPL-3.0-or-later** (see [LICENSE](LICENSE)), the same as libfpv, which contains Betaflight.
Full credits are in [THIRD_PARTY.md](THIRD_PARTY.md). In short:

- [libfpv](https://github.com/hammerill/libfpv) by **hammerill**, and its fork [bwcon/libfpv](https://github.com/bwcon/libfpv) by **bwcon**.
  It contains [Betaflight](https://github.com/betaflight/betaflight), SimITL, SDL, libwebsockets, fmt and Dear ImGui.
- [ViceHook](https://github.com/0x000NULL/vicehook) by **Ethan Aldrich** (MIT): the script host and the functions bound in `src/hook.rs`.
- How this mod works (script camera, map streaming focus, collision probes, loading libfpv) was learned from Vice City FPV and gtave-fpv by **bwcon**, and gtaiv-fpv by **hammerill**.
  FPVI is a rewrite in Rust that follows that approach. The one thing taken over is how the game's HUD is hidden (`src/gamehud.rs`), from Vice City FPV. The square gates and the courses are FPVI's own; the code that shows the game's own race gates (`src/marker.rs`) also follows Vice City FPV.
- The game's function ids (natives) come from the ScriptHook VI NativeDB (CC BY 4.0), through the ViceHook SDK.

FPVI is a community project and is not affiliated with the game's makers, ViceHook or libfpv.
