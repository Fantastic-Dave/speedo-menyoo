# Speedometer for Menyoo DX12

A speedometer HUD plugin for [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) with four styles
(Need for Speed Most Wanted dial, Forza Horizon digital, Minimal bar, Sport arc). The HUD is drawn
anti-aliased in its own transparent click-through window on top of the game.

![default dial](docs/preview-default-dial.png)
![styles](docs/preview-styles.png)

> Previews are rendered offline. The plugin has not been verified in-game by the author's tooling.

## Install
1. Download `SpeedoMenyoo.zip` from Releases (or build it, see below).
2. Copy `speedo_menyoo.dll` into `menyooStuff\plugins\`.
3. Start the game, open Menyoo -> **Plugins -> Speedometer**. (Or use *Reload Plugins* in Native Plugins.)

Requires borderless/windowed mode for the smooth overlay (it cannot sit above true exclusive fullscreen).
Turn **Smooth overlay window** off to use the built-in blocky overlay instead.

## Default look
The Most Wanted dial ships with a **white face and red needle** (embedded in the DLL, nothing to copy).
Default colour theme is White. Toggle **Dial skin (PNG face + needle)** to switch to the vector dial.

## Menu
Show speedometer · Smooth overlay window · Dial skin · Only show in vehicle · Style (0 Most Wanted, 1 Horizon,
2 Minimal, 3 Sport) · MPH · Size % · Position · Offset X/Y · Colour theme · Background opacity · Show gear ·
Show unit · Gauge max · Reset layout · Real gear/RPM (experimental).
Settings persist to `speedo.ini`.

## Skins
`skins/` has face and needle PNGs in 7 colour themes plus guide templates. To use one, copy a pair to
`menyooStuff\plugins\` renamed to `speedo_face.png` and `speedo_needle.png` (they override the embedded
defaults, loaded when the plugin loads).
* Face: square PNG, the dial circle fills the image; the rev sweep runs from bottom-left (135 deg) 270 deg clockwise.
* Needle: square PNG, pointing straight up, pivot at the image centre.

## Build
```
cargo build --release                       # on Windows
cargo build --release --target x86_64-pc-windows-gnu   # cross-compile (mingw)
```
Output: `target/release/speedo_menyoo.dll`. The Menyoo SDK is pulled from the menyoo-dx12 repo at a pinned
commit; the plugin declares plugin ABI 2 so it loads on hosts supporting API 1..=5 and newer.

`examples/` has offline preview/skin generators (they read fonts from Linux paths; adjust as needed).

## Notes
* Speed is derived from player position change per frame.
* Gear/RPM are read from the vehicle transmission component via Menyoo's address table; if unavailable the plugin
  falls back to simulated values.
* Overlay font: Segoe UI Bold from `C:\Windows\Fonts` (fallback Arial Bold). Baked skin numerals use Poppins Bold (OFL).
* Not affiliated with Menyoo, Rockstar Games or Take-Two.

MIT licensed.
