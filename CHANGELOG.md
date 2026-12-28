# Changelog

## 2.9.2
- **Fix: the speedometer still needed Hide when engine is off toggled to show in a car.** The engine state is now read where Menyoo's own engine toggle reads it (the engine component, not the lights component), and the HUD only hides for engine off when the engine flag has been seen running in this vehicle, now reads off, and the vehicle is standing still with zero RPM. A flag that never reads running keeps the HUD visible.

## 2.9.1
- **Fix: the speedometer could stay hidden in every vehicle** (since 2.8.0) while the plugin showed as active. **Hide when engine is off** trusted the engine flag alone, which on some game builds isn't set while the engine runs. The engine now only counts as off when the flag says so *and* the gearbox RPM is zero; if the RPM can't be read the HUD stays visible.
- Run diagnostics shows when the engine flag disagrees with the RPM.

## 2.9.0
- **Much lower CPU and memory use** (the HUD looks exactly the same, checked pixel for pixel):
  - Each style's static parts (dial face, rim, ticks, panels, tracks) are drawn once and reused, instead of 30 times a second: about 4x less drawing work on average, about 8x for the default skinned dial.
  - Frames that would look the same as the last one (parked, steady speed) are neither drawn nor sent to Windows.
  - Drawn straight into the overlay window's bitmap (one full-size buffer and a copy per frame fewer); the dial skin is no longer copied every frame and the needle image is trimmed to its visible pixels.
  - Only the characters the HUD uses are loaded from the Windows font: about 1 MB instead of 15-20 MB.
  - The dial skin images are only decoded while the dial style uses them; after 10 s hidden the drawing buffers are freed, and the hidden overlay wakes 10 times a second instead of 30.
  - On foot (with "only in vehicles"), none of the pause / phone / radio / engine checks run; Menyoo lookups are cached, and the engine and radio-wheel checks are throttled.
- The smooth overlay now draws at **30 Hz** (was about 125 Hz), cutting its CPU use to roughly a quarter.
- **50 designer dial skins** (selector now 0-58): Classic Cluster, Retro Muscle, Carbon GT, Neon Grid, Track Day, Rally, Amber Dash, Ice Blue, Brushed Steel, Sunset Drive, then Alpine Night to Studio White. Each has its own face and needle PNG embedded in the DLL; 1024px copies are in `skins/`. Saved skin ids above 8 are restored.
- **Eight new digital road styles** (Road vehicle style 0-11): Ribbon, Half arc, Seven-segment, Hyper LED, PRND minimal, Rev ring, Dot matrix, Dual pane.

## 2.8.0
- **Automatic updates** from this repository's GitHub releases (setting **Auto update**: on by default, ask, or off; plus **Check for updates now**). Downloads are checked against GitHub's size and SHA-256, and a new version that keeps failing to start is rolled back automatically.
- The HUD now hides while **any D-Pad button** is held in a vehicle (was D-Pad Left only), with no tap delay.
- New toggle **Hide when engine is off** (on by default): the HUD disappears while the vehicle's engine is switched off.
- Releases now also include the bare `speedo_menyoo.dll` (used by the updater).

## 2.7.0
- The HUD now hides while the in-car radio wheel is open (new toggle **Hide when radio wheel is open**, on by default). It is detected through the game's UI app check and by holding D-Pad Left or the radio key (new setting **Radio wheel key**, default Q).
- Diagnostics report what triggered the radio hiding.

## 2.6.0
- Three layout variants each for planes (Classic / Glass tapes / HUD), helicopters (Compass / Panel / Bars) and boats (Half dial / Digital / Round dial), with a separate selector per vehicle type.

## 2.5.0
- Heading, pitch and roll read from the vehicle matrix; artificial horizon on plane and helicopter UIs; hovering helicopters show their real heading.
- New menu action **Run diagnostics**.

## 2.4.0
- Dedicated plane, helicopter and boat UIs; knots / km/h / mph for air and sea.

## 2.3.0
- Nine selectable dial skins, remembered between sessions.

## 2.2.0
- Hide in pause menu / phone (toggle, on by default).

## 2.1.0
- White face + red needle default skin embedded in the DLL.

## 2.0.0
- Smooth anti-aliased overlay window; PNG skins.
