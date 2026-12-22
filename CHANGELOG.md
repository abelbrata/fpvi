# Changelog

## Unreleased

- Dalton Trefoil is now Ocean Beach Trefoil: the island had the start in the sea or among trees, the beach is open.
- Kalaga Crossover, Buckskin Arrowhead and Runway Drag look for a clear place first: the ground, trees, walls and water around are measured, and the course moves up to 150 m and turns until its way is free. Without open ground the drone starts in the air, on an unseen platform.
- Every circuit now starts at a gate with dry, open ground before it, and where there is none the drone waits above the waves.
- Kamikaze targets are picked at random: moving and parked cars, boats, trains and aircraft, from 40 to 700 m away.
- The target marker is thicker and bigger, has a dark edge, and says what the target is and how far.
- Boats and trains count as hit within 12 m, everything else within 7 m as before.
- FLY, RACE and KAMIKAZE lost their start row: the big button starts and stops each mode.
- Ctrl, Alt or Shift held in another window no longer blocks the mod's keys.

## 1.2.0

- Fixed: Ctrl+Alt shortcuts did nothing while flying. Windows does not always report Ctrl and Alt to a mod during a flight, so FPVI now also follows the key events itself. New single keys work in flight too: M opens the menu, L lands.
- Racing: nine arenas of its own on the beach, up over the city, across rooftops, in the mountains, over the swamp, at the airport, on an island, at a sawmill and wherever you stand. Square gates, laps, lap times and saved best laps. R goes back to the last gate, Ctrl+Alt+R starts over.
- Kamikaze mode: the drone carries a charge that goes off on impact, with X or with AUX3. It marks a vehicle as the target, shows the blast from outside and gives you a new drone, which waits with its motors off until you arm it. Three blast sizes.
- Chase and line of sight show the drone: the game's own race drone flies along. Far away, a tag says where it is.
- Six gate shapes: the game's ring with an arrow, or square, ring, hexagon, diamond and arch. All are made of the game's own rings.
- Analog goggles: grain, scan lines and interference over the FPV picture, light or strong (OPTIONS).
- Turtle mode: T flips a drone that lies on its back over, and you fly on from there.
- K stops a race or a kamikaze run and leaves you in free flight.
- The FPVI logo in the menu.
- A big button in the menu for each way to fly: START FLYING, START RACE or START KAMIKAZE. While it runs, the same button stops it. Click it or press Space.
- The motors go quiet when the drone blows up, and while the menu holds it in the air.
- Camera angle from 0 to 70 degrees: Page Up / Page Down or Ctrl + / Ctrl - in flight, or OPTIONS, Camera angle.
- Race gates stand in the game world, so they no longer shake with frame generation.
- Updates: FPVI tells you when a new version is out and installs it from the menu, or by itself if you choose Automatic.
- The menu starts with the ways to fly, FLY, RACE and KAMIKAZE. DRONE, OPTIONS and SETUP follow. RADIO is now SETUP. View and sound settings are together on OPTIONS.
- After a crash far from the start, the ground there loads before the drone is put back.

## 1.1.1

- The mouse works in the menu: point, click, drag the volume, wheel to move, right click to go back a value. It no longer moves the game while the menu or the radio wizard is open.
- With the menu open the view on foot stands still, and a drone in the air is paused.
- Fixed: the drone preview could show strips of an older picture.

## 1.1.0

- Seven drones to choose from: Tinywhoop, 3, 3.5 and 4 inch, 5 inch freestyle and two 5 inch racers.
- A new DRONE tab with a 3D preview that moves with your sticks.
- A redesigned menu, wizard and HUD.
- H hides the drone HUD in flight. The game's own minimap and HUD are hidden while flying (can be turned off).
- Take off and land from the menu.
- Safer switching between the drone and the game: after a far flight you are held until the ground under you has loaded, double key presses are ignored, a drone that stops responding gives you the game back, and an error can no longer leave you frozen.
- The mod now shuts down cleanly when ViceHook reloads its plugins.

## 1.0.0

First release.

- Flight on real Betaflight through libfpv, loaded through ViceHook.
- USB radios and DJI remotes that appear as a Windows joystick. An in-game calibration wizard with controller selection.
- A tabbed menu (FLY, VIEW, AUDIO, RADIO) with a live radio panel. Acro (default), angle, horizon and radio modes.
- Arming with a switch or a stick gesture.
- Start point: in front of the player, a saved position, or a map waypoint.
- HUD, motor sound, FPV, chase and line-of-sight cameras, and a performance readout.
