# Components: Visualizer

## Overview

The Visualizer is a secondary OS window (`Visualizer`). The `View` rail group
and `F9` open and close it. It has three modes, which toolbar tabs and the keys
`1`, `2`, and `3` select. It stores its settings and its window place in
`options.json`, but never the fullscreen state. It restores the place only if a
monitor shows it.

The Visualizer toolbar in every mode adopts the active theme (`Studio`,
`Aero`, or `Vintage`). In `Studio`, all three mode toolbars use a graphite
panel with frosted keys and vertical grooves, while the Analyzer plot, advice
panel, and Sample and Party OpenGL stages stay flat screen surfaces.

## Analyzer mode

Analyzer mode has the slim toolbar, the spectrum plot, and the Mix advice
panel. The advice panel is 240 to 296 points wide at the right. When the plot
and panel have less than 760 points of total width, the panel moves below the
plot.

- **Plot**: `20 Hz–20 kHz` log frequency axis, dB grid, filled average, labeled
  `Live` and `Max hold` traces, reference line, and hint markers below the
  legend. Hovering reads the frequency, musical note, and levels.
- **Mix advice panel**: wrapped cards for resonances, spiky peaks, tilt, and
  broad buildups, a maximum of five. They never alter a mix control.

## Sample mode

Sample mode shares the OpenGL stage, 31 presets, Stargate auto-advance, and
toolbar controls of Party mode. It adds only live floating sample labels:

- Left and right slots show a compact white two-letter category chip beside the
  sample name. The `badges` section of `assets/categories/categories.json`
  picks the letters. The name is bare and white, with the case of the library. There
  are no cards and no HUD chrome.
- Labels fade smoothly in when a track outputs sound, stay steady across short
  rhythmic gaps, fade out once silent, and honor Mute and Solo.
- Labels leave the Realm Gate open: they ease above or below it, and dim while
  one picture passes into the next.

## Party mode

Party mode renders audio-reactive GPU visuals through 31 original presets:

- **Gate Travel & Abstract** (`0`–`5`, `10`–`13`): five trail shaders (`Event
  Horizon`, `Mandala Engine`, `Ink Flow`, `Harmonograph`, `Faceted Crystal`)
  plus five Stargate wormhole shaders (`Celestial Vortex`, `Stargate Wormhole`,
  `Astral Conduit`, `Chromatic Slipstream`, `Quantum Aperture`).
- **Winter Realms** (`6`–`9`): `Aurora`, `Old Town`, `New Town`, and
  `Zen Village`.
- **Landscape Realms** (`14`–`30`): `Citadel`, `Emerald Falls`, `Glacier Peak`,
  `Aurora Canyon`, `Starlit Cove`, `Misty Bayou`, `Red Mesa`, `Iron Gorge`,
  `Arctic Fjord`, `Crystal Cavern`, `Volcanic Caldera`, `Moonlit Abbey`,
  `Harbor Keep`, `Sunlit Glade`, `Azure Cliffs`, `Storm Crag`, and
  `Shadow Ruins`.

All 21 landscape presets keep their 4K backgrounds sharp while they animate
skies, water, stars, auroras, portals, lightning, weather, and embers with
the music. Each realm (`6`–`9` Winter, `14`–`30` Landscape) has a measured
**Realm Gate**.

- At rest, the painting fills the stage. The camera keeps the gate in view
  when the window crops the landscape.
- Before auto-advance leaves a realm, its gate shimmers on downbeats, ignites
  with one burst and shock ring, and the camera pushes into it.
- The gate-travel shader shows inside the opening, which grows past the frame.
  It takes the colors of the realms on both sides of it.
- The tunnel contracts into the next realm's glowing gate. The camera pulls
  back to show the full painting, then the gate light fades.

The timing of these steps is in
[the Visualizer architecture](../architecture/visualizer-rendering.md#the-edit).

The optional FPS counter appears in a corner of the stage below the toolbar.
It uses a small monospace label on a dark plate. Fullscreen (`F11` or
double-click) hides the toolbar. `Esc` exits fullscreen or closes the window.

## Export MP4

The toolbar in each mode opens **Export MP4** in the main window. The
dialog uses the shared tool shell and keeps Tab inside while it is on top.
Scene filters affect the export cycle. The dialog shows the active output
path and progress during the export. Choosing an existing destination
requires explicit confirmation before rendering starts.
