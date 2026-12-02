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

Sample mode shares the OpenGL stage, 10 presets, bar-aligned auto-advance, and
toolbar controls of Party mode. It adds only live floating sample labels:

- Left and right slots show a compact white two-letter category chip beside the
  sample name. The name is bare and white, with the case of the library. There
  are no cards and no HUD chrome.
- Labels fade smoothly in when a track outputs sound, stay steady across short
  rhythmic gaps, fade out once silent, and honor Mute and Solo.

## Party mode

Party mode renders audio-reactive GPU visuals through 10 original presets
(`Event Horizon`, `Mandala Engine`, `Ink Flow`, `Pulse Corridor`,
`Harmonograph`, `Faceted Crystal`, `Aurora`, `Old Town`, `New Town`, and
`Zen Village`). The first six are abstract trails on a pitch-black background,
with `Faceted Crystal` centering the MixJam Techno tribal mask; the last four
are winter night scenes with still landscapes and music-reactive lighting,
snow, water, fireworks, and drones. The kick moves the picture, and nothing
lights the whole screen at once. Preset changes and bar-aligned auto-advance
(`8`/`16`/`32` bars) use a slow, gradual optical morph between scenes. The
optional FPS counter sits in a corner of the stage, below the toolbar, as a
small monospace label on a dark plate. Fullscreen (`F11` or double-click) hides
the toolbar so visuals fill the screen; `Esc` exits fullscreen or closes the
window.
