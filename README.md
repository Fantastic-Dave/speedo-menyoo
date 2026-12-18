# Speedometer for Menyoo DX12

A speedometer HUD plugin for [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) (GTA VI, offline single-player).
Four styles inspired by *Need for Speed: Most Wanted* and *Forza Horizon*, drawn anti-aliased in a transparent,
click-through overlay window on top of the game.

![Default Most Wanted dial (white face, red needle)](docs/preview-default-dial.png)
![All four styles](docs/preview-styles.png)
![Plane, helicopter and boat UIs](docs/preview-air-sea.png)

> The previews are rendered offline with the same drawing code the plugin uses. Colours and fonts in-game may differ slightly.

## Features
- **Four styles:** Most Wanted dial (default, white face + red needle), Horizon digital, Minimal bar, Sport arc.
- **Dedicated UIs for aircraft and boats**: planes (airspeed dial, heading tape, altitude, vertical speed), helicopters (rotating compass rose, speed + vertical-speed bars, altitude) and boats (half-dial with waves and heading). Speed in knots, km/h or mph.
- Smooth anti-aliased rendering, italic tabular digits, glowing needle / arc, redline zone.
- Shows **only while you are in a vehicle** (toggle to also show on foot).
- **Hides itself in the pause menu, map and phone** (including the phone camera) - toggle, on by default.
- **Hides itself while the in-car radio wheel is open or any D-Pad button is held** in a vehicle, so it never covers the station list or other wheels - toggle, on by default.
- **Hides itself while the engine is off** - toggle, on by default.
- km/h or mph, auto or fixed gauge maximum.
- Fully adjustable layout: size 50-160 %, position presets, X/Y offsets, colour theme (7), background opacity,
  show/hide gear and unit label.
- Optional **PNG skins**: replace the dial face and needle with your own art (7 ready-made themes included).
- Gear and RPM read from the vehicle when possible, with a simulated fallback.
- **Updates itself** from this repository's GitHub releases (on by default; can ask first or be turned off). The download's size and SHA-256 are checked, and a new version that keeps failing to start is rolled back automatically.
- Settings are saved automatically to `speedo.ini`.

## Requirements
| Requirement | Details |
|---|---|
| Game | GTA VI (PC, offline single-player) running **Menyoo DX12** |
| Menyoo | A build with the **native plugin host** (Main Menu -> Plugins -> *Native Plugins*, "supported 1..=N" plugin API). The plugin declares plugin API **v2**, so any host that supports API 2 or newer loads it |
| OS | Windows 10 / 11, 64-bit |
| Display mode | **Borderless Windowed** or Windowed (see [Limitations](#limitations)) |
| Fonts | Segoe UI Bold (included with Windows); falls back to Arial Bold |
| To build from source (optional) | Rust 1.88+ (edition 2024), MSVC or MinGW toolchain, internet access for crates |

No extra runtime (Visual C++ redistributable etc.) is needed; the DLL only links Windows system libraries.

## Installation
1. **Download** `SpeedoMenyoo.zip` from the [latest release](../../releases/latest) and extract it anywhere.
2. Find your Menyoo folder - the one that contains `menyooStuff`.
3. Copy **`speedo_menyoo.dll`** into `menyooStuff\plugins\`
   (create the `plugins` folder if it does not exist).
4. Set the game to **Borderless Windowed** (Settings -> Graphics -> Display Mode) if it isn't already.
5. Start the game with Menyoo. Open the Menyoo menu (default key **F7**), go to **Plugins** and you should see
   **Speedometer**. If the game was already running, use **Native Plugins -> Reload Plugins** instead of restarting.
6. Get in a vehicle - the speedometer appears (bottom right by default).

Folder layout afterwards:
```
<game folder>\menyooStuff\plugins\speedo_menyoo.dll
<game folder>\menyooStuff\plugins\speedo.ini          (created automatically after you change a setting)
<game folder>\menyooStuff\plugins\speedo_face.png     (optional custom skin)
<game folder>\menyooStuff\plugins\speedo_needle.png   (optional custom skin)
```

### Updating
Open Native Plugins -> **Unload All Plugins**, replace the DLL, then **Reload Plugins** (or restart the game).

### Uninstalling
Delete `speedo_menyoo.dll` (and optionally `speedo.ini`, `speedo_face.png`, `speedo_needle.png`) from `menyooStuff\plugins\`.

## Using it
Menyoo menu -> **Plugins -> Speedometer**:

| Option | What it does |
|---|---|
| Smooth overlay window | On = anti-aliased overlay window. Off = the built-in blocky Menyoo overlay (works in exclusive fullscreen) |
| Dial skin (PNG face + needle) | On = PNG dial for the Most Wanted style. Off = vector dial |
| Dial skin 0-8 | 0 default (white face, red needle), 1-7 the colour-theme skins, 8 your own `speedo_face.png` / `speedo_needle.png`. **Remembered between sessions** |
| Show speedometer | Master on/off |
| Hide in pause menu / phone | On (default) = hidden while the pause menu / map / phone / phone camera is open |
| Hide when radio wheel is open / D-Pad held | On (default) = hidden while the radio wheel is open (the game's UI check), while **any D-Pad button** is held in a vehicle (controller), or while the radio key is held (keyboard; a quick tap to skip a station doesn't hide it) |
| Hide when engine is off | On (default) = hidden while the vehicle's engine is switched off. If the engine state can't be read on your game build the HUD stays visible (Run diagnostics shows `engine: unknown`) |
| Radio wheel key (0-8) | Keyboard key you hold for the radio wheel: 0 Q (default), 1 E, 2 R, 3 T, 4 Z, 5 X, 6 C, 7 V, 8 off (controller only). Set it to match your game's key binding |
| Only show in vehicle | On = only while driving (default). Off = also on foot |
| Road vehicle style | 0 Most Wanted dial, 1 Horizon digital, 2 Minimal bar, 3 Sport arc |
| Plane style / Helicopter style / Boat style | 0-2 layout variant per vehicle type (see below). Remembered |
| Custom aircraft & boat UI | On (default) = planes, helicopters and boats use their own gauges. Off = the normal style everywhere |
| Air / sea units | 0 knots (default), 1 km/h, 2 mph - for planes, helicopters and boats. Altitude is shown in feet (knots / mph) or metres (km/h) |
| Use MPH | Road vehicles only: off = km/h |
| Size % | 50-160 |
| Position | 0 bottom right, 1 bottom centre, 2 bottom left |
| Offset X / Y (px) | Nudge the HUD (1080p-equivalent pixels; negative Y = up) |
| Colour theme | 0 Cyan-Magenta, 1 Orange-Red, 2 Green-Yellow, 3 Blue-Cyan, 4 Purple-Pink, 5 Red, 6 White (default) |
| Background opacity % | 0-100 |
| Show gear / Show unit label | On/off |
| Gauge max | 0 = automatic, otherwise 160-400 |
| Auto update (0-2) | 2 on (default) = installs new versions by itself when the game starts, 1 ask = a Yes / No box first, 0 off = never checks |
| Check for updates now | Checks GitHub straight away and installs a newer version, whatever the Auto update setting |
| Run diagnostics | Shows (and logs) what the plugin detected: vehicle type, attitude data, pause/phone probes, overlay window and font. Attach this to bug reports |
| Reset layout | Position, offsets, size, opacity, theme and skin back to defaults |
| Real gear / RPM (experimental) | Read the vehicle's transmission data. Off = simulated gear and RPM |

## Aircraft and boat UIs
The plugin recognises the vehicle type (plane, helicopter/blimp, boat/jet-ski/submarine) and switches layout automatically.
Each type has **its own style selector** in the menu (road vehicles keep theirs), remembered between sessions:

| Type | Menu option | 0 | 1 | 2 |
|---|---|---|---|---|
| Road vehicle | Road vehicle style | Most Wanted dial | Horizon digital | Minimal bar (3 = Sport arc) |
| Plane | Plane style | Classic: airspeed dial, heading tape, altitude, V/S, horizon | Glass tapes: speed + altitude tapes around a big horizon, heading strip | HUD: transparent head-up display with pitch ladder |
| Helicopter | Helicopter style | Compass: rotating compass rose, speed/V-S bars, horizon | Panel: big horizon + digital speed / altitude / V-S, heading tape | Bars: horizontal speed / altitude / V-S bars, horizon, heading tape |
| Boat | Boat style | Half dial with heading pill and waves | Digital: huge speed, segmented bar, heading tape, waves | Round dial with heading pill |

Colour theme, opacity, size, position and offsets apply to all of them; the dial skins only affect the road Most Wanted dial.
Speed is ground speed derived from movement (not true airspeed); altitude is the world height (sea level = 0). Heading, pitch and roll
are read from the vehicle's world matrix, so a hovering helicopter shows where its nose points; if the matrix can't be read the plugin
falls back to the direction of travel (no artificial horizon). The built-in blocky fallback overlay shows only the plain speed for these vehicles.

## Skins
The Most Wanted dial has nine skins, selectable in the menu (**Dial skin 0-8**) and remembered in `speedo.ini`:
`0` default (white face + red needle), `1-7` cyan-magenta, orange-red, green-yellow, blue-cyan, purple-pink, red, white
(all embedded in the DLL - nothing to copy), and `8` **custom**: your own `speedo_face.png` and `speedo_needle.png`
in `menyooStuff\plugins\`. The [`skins/`](skins) folder has full-size 1024px versions you can use as a starting point
(copy and rename them to `speedo_face.png` / `speedo_needle.png`, then pick skin 8).

Make your own (see `skins/TEMPLATE_*_guide.png`):
- **Face:** square PNG (1024x1024 recommended), the dial circle fills the image. The rev sweep starts at the bottom-left
  (135 degrees) and runs 270 degrees clockwise to the bottom-right. Speed, gear and unit are drawn on top.
- **Needle:** square PNG, needle pointing straight **up**, pivot exactly at the image centre. The hub is drawn on top.
- Transparent backgrounds are supported.

## Automatic updates
When the game starts (and the plugin is installed in `menyooStuff\plugins`), the plugin asks GitHub for the latest release of this repository in the background. If there is a newer version it:

1. downloads that release's `speedo_menyoo.dll`, and checks that its size and SHA-256 match what GitHub reports, that it is a 64-bit DLL, and that everything it needs exists on your PC;
2. renames the running DLL to `speedo_menyoo.dll.old` and puts the new one in its place (Menyoo only loads `.dll` files, so the old copy is never loaded);
3. shows a notification. The new version runs from the next game start, or straight away with Menyoo's **Reload Plugins**.

Once the new version has been running for a minute, `speedo_menyoo.dll.old` is deleted. If it is loaded three times without getting that far, the previous version is put back automatically and that release is skipped from then on. The updater keeps its state in `speedo_update.txt` next to the DLL.

Set **Auto update** to `1` to be asked first (a Yes / No box at game start) or `0` to turn it off. The only network requests are to `api.github.com` (the latest-release info) and `github.com` (the release download), with user agent `speedo-menyoo/<version>`. **Run diagnostics** shows the version and the result of the last check.

## Troubleshooting
| Symptom | Fix |
|---|---|
| Native Plugins shows *"unsupported plugin API version N (supported 1..=M)"* | Use the latest release of this plugin (it declares API v2). If you still see it, your Menyoo build is older than the plugin host - update Menyoo |
| Plugin not listed | Check the DLL is directly in `menyooStuff\plugins\`, use **Reload Plugins**, and check the Load Errors list in Native Plugins |
| Nothing appears while driving | Make sure the game is in **Borderless Windowed**; check *Show speedometer* and *Smooth overlay window* are on; try turning *Smooth overlay window* off to use the built-in overlay |
| HUD still shows over the pause menu or phone | Make sure **Hide in pause menu / phone** is on. It relies on Menyoo's engine probes; if they can't be resolved on your game build the plugin logs `pause/phone detection: running_fn=false paused_flag=false` and the HUD stays visible - please open an issue with that log line |
| HUD still shows over the radio wheel | Make sure **Hide when radio wheel is open** is on and **Radio wheel key** matches the key you hold in-game. Run diagnostics after opening the wheel: the `Radio wheel hiding` line shows what triggered it and which game UI apps were seen |
| HUD disappears when alt-tabbing | Intended: the overlay hides while the game is not the active window |
| HUD in the wrong place on an ultrawide / odd resolution | Use *Position* and *Offset X/Y* |
| Speed reads a little high/low | Speed is derived from position change; it is accurate to within a few percent and ignores teleports |
| Gear/RPM look wrong | Turn **Real gear / RPM** off to use simulated values |
| Blocky overlay | You're on the built-in overlay: turn *Smooth overlay window* on |

If something breaks, open an [issue](../../issues) with your Menyoo version, display mode, and the text from the Native Plugins *Load Errors* list.

## Limitations
- The smooth overlay is a separate window. It **cannot be shown above true exclusive fullscreen**; use Borderless Windowed.
  (The built-in overlay fallback works everywhere but is blocky: Menyoo's plugin overlay only draws rectangles and text.)
- Menyoo's plugin API provides no way to capture a custom hotkey, so the menu opens through Menyoo's own menu key.
- Speed comes from position deltas; gear/RPM rely on a vehicle component address supplied by Menyoo and fall back to simulation if it isn't available.
- Developed without access to the game: please report anything that doesn't behave as described.

## Build from source
```
git clone https://github.com/Fantastic-Dave/speedo-menyoo
cd speedo-menyoo
cargo build --release                                  # on Windows
cargo build --release --target x86_64-pc-windows-gnu   # cross-compile from Linux (mingw-w64)
```
Output: `target/release/speedo_menyoo.dll`. The Menyoo plugin SDK is fetched from the menyoo-dx12 repository at a pinned commit.
`examples/` contains offline preview and skin generators (`cargo run --release --example gfxprev`; they read font files from Linux paths, adjust as needed).

## Credits and licence
- Built on the plugin SDK of [menyoo-dx12](https://github.com/joeplenty/menyoo-dx12).
- Rendering: [tiny-skia](https://github.com/RazrFalcon/tiny-skia), [fontdue](https://github.com/mooman219/fontdue). Baked skin numerals use Poppins Bold (SIL OFL).
- Styles are inspired by NFS Most Wanted and Forza Horizon; no assets from those games are used.
- Not affiliated with Menyoo, Rockstar Games or Take-Two. For offline single-player use only.

MIT licensed - see [LICENSE](LICENSE).
