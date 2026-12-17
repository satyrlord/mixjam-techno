# Components: Visualizer

## Overview

The Visualizer is a secondary OS window (`Visualizer`). The `View` rail group
and `F9` open and close it. It has three modes, which toolbar tabs and the keys
`1`, `2`, and `3` select. It stores its settings and its window place in
`options.json`, but never the fullscreen state. It restores the place only if a
monitor shows it.

A **scene** is one picture of Sample and Party: a landscape, a tunnel, or an
abstract picture. A **Voyage** is a group of landscapes. No text in the window
uses another word for these two.

## Toolbar

The toolbar has the material of the active theme in every mode. `Studio` has a
graphite panel with frosted keys and grooves. `Aero` has the gloss rail with
gel keys. `Vintage` has the brass rail with metal keys. The Analyzer plot, the
advice panel, and the stages of Sample and Party stay flat screen surfaces.

- **One key**: each control is 26 points high, and the controls of a row share
  one center line. The arrows are chevrons that the toolbar draws.
- **Groups**: the toolbar shows the modes, the settings of the mode, and then
  Play, Full, and Export. A group never breaks. If it does not fit, it moves
  to the next row as a whole. At 1120 points, each mode uses one row.
- **States**: a mode or a running song lights the full key. A setting that is
  on has accent text and a bar at its foot. A held picture or a running export
  lights the key in the warning color.
- **Lists**: a list opens with its current row in view. The headings of the
  scene list are smaller and dimmer than its rows.

## Analyzer mode

Analyzer mode has the slim toolbar, the spectrum plot, and the Mix advice
panel. The advice panel is 240 to 296 points wide at the right. When the plot
and panel have less than 760 points of total width, the panel moves below the
plot.

- **Plot**: `20 Hz–20 kHz` log frequency axis, dB grid, filled average, labeled
  `Live` and `Max hold` traces, and reference line. Hovering reads the
  frequency, musical note, and levels.
- **Traces**: the roles `trace_live` and `trace_hold` and the accent (Average)
  are three separate hues in each theme. `Live` never goes above `Max hold`.
- **Dashed lines**: the reference line and the hint markers. The labels of the
  markers stay below the legend and do not cover each other.
- **Mix advice panel**: cards as wide as the panel for resonances, spiky peaks,
  tilt, and broad buildups, a maximum of five. They never alter a mix control.
  Without a card, the panel says what to do next: play, wait, or unfreeze.

## Sample mode

Sample mode shares the OpenGL stage, 105 scenes, Stargate auto-advance, and
toolbar controls of Party mode. It adds only live floating sample labels:

- Left and right slots show a compact white two-letter category chip beside the
  sample name. The `badges` section of `assets/categories/categories.json`
  picks the letters. The name is white, with the case of the library and a thin
  dark outline that keeps it legible on a bright sky. There are no cards and
  no HUD chrome.
- Labels fade smoothly in when a track outputs sound, stay steady across short
  rhythmic gaps, fade out once silent, and honor Mute and Solo.
- Labels leave the Realm Gate open: they ease above or below it, and dim while
  one picture passes into the next.

## Party mode

Party mode renders 105 audio-reactive scenes on the GPU. The scene list, the
arrow keys, and `[` and `]` use the order of these groups:

- **Tunnels & Abstract** (`0`–`5`, `10`–`13`, `54`–`75`, `92`–`104`):
  five trail shaders
  (`Event Horizon`, `Mandala Engine`, `Ink Flow`, `Harmonograph`,
  `Faceted Crystal`), five 2D Stargate wormhole shaders (`Celestial Vortex`,
  `Stargate Wormhole`, `Astral Conduit`, `Chromatic Slipstream`,
  `Quantum Aperture`), and 22 3D and volumetric presets (`Starlight Rush`,
  `Tesseract`, `Kaleidoscope`, `Singularity`, `Ball Lightning`, `Night Rift`,
  `Cymatic Seal`, `Pulsar`, `Chronoshatter`, `Flux Gyroscope`,
  `Mercurial Knot`, `Reverberation`, `Solar Eclipse`, `Starbirth Nebula`,
  `Kilonova`, `Fire Prism`, `Vital Helix`, `Volumetric Thunderclouds`,
  `Chladni Plate`, `Crossed Volumetric Lasers`, `Mercury Singularity`, and
  `Supernova Light Echo`). The final 13 entries are `Tidal Silk`,
  `Orbital Dial`, `Blue Shoal`, `Violet Smoke`, `Iris Reflex`, `Solar Arc`,
  `Afterglow`, `Countercurrent`, `Ember Passage`, `Rose Window`,
  `Water Dragon`, `Sun Flock`, and `Jade Cyclone`. In ordered tours, `Water Dragon`
  and `Jade Cyclone` serve as passages between landscapes. The Semantic
  Voyage also uses [adaptations](../architecture/visualizer-rendering.md#the-edit)
  of the other effects.
- **Wild Earth**: `Emerald Falls`, `Canyon Falls`, `Mossy Creek`,
  `Pine Passage`, `Golden Bend`, `Prairie Wind`, `Rainbow Basin`, `Salt Mirror`,
  `Azure Cliffs`, `Basalt Surf`, `Corona Arch`, `Red Mesa`, `Storm Crag`,
  `Sunset Drive`, and `Starlit Cove`.
- **Ancient Realms**: `Zen Village`, `Maple Bridge`, `Mist Terraces`,
  `Cloud Citadel`, `Stone Cloister`, `Stone Aqueduct`, `Harbor Keep`,
  `Highland Fountain`, `Citadel`, `Moonlit Abbey`, `Twilight Spires`,
  `Lantern Court`, `Sunstone Arch`, `Shadow Ruins`, and `Winter Crown`.
- **Arctic**: `Glacier Peak`, `Alpine Switchbacks`, `Snow Pines`, `Amber Basin`,
  `Crescent Fjord`, `Old Town`, `Arctic Fjord`, `Drift Ice`, `Polar Dawn`,
  `Glacial Vault`, `Aurora Canyon`, `Frost Viaduct`, `Polar Outpost`,
  `Aurora Inlet`, and `Aurora`.
- **Neon Future**: `New Town`, `Neon Grove`, `Pearl River Lights`, `Metro Viaduct`,
  `Prism Bridge`, `Hyperway`, `Night Port`, `Floodgates`, `Cyber Canyon`,
  `Spire Horizon`, `Glass Atrium`, `Amber Loop`, `Metro Escalator`,
  `Silver Current`, and `Dawn Skyline`.

All 60 landscapes keep their 4K backgrounds sharp while they animate
skies, water, stars, auroras, portals, lightning, weather, and embers with
the music. Each landscape has a measured **Realm Gate** with a 3D parallax
constellation throat. The **Voyage** control beside Auto-advance selects all
scenes, **Semantic** matching, **Abstract & 3D** (all 45 pure-shader scenes
without photographs), or one landscape group.
The separate **Advance timing** list includes **Semantic**. This option
lets the director choose the cadence for any Voyage. In **Abstract & 3D**,
it also selects the next shader. The other timing
choices keep the selected section or bar schedule.

- At rest, the painting fills the stage. The camera keeps the gate in view
  when the window crops the landscape.
- The camera and Sample labels use the rotated bounds of tilted gates in
  Prism Bridge and Glass Atrium.
- Before auto-advance leaves a landscape, its gate shimmers on downbeats,
  ignites with one burst and shock ring, and the camera pushes into it.
- The tunnel shows inside the opening, which grows past the frame. It takes
  the colors of the landscapes on both sides of it.
- The tunnel contracts into the next landscape's glowing gate. The camera pulls
  back to show the full painting, then the gate light fades.

The timing of these steps is in
[the Visualizer architecture](../architecture/visualizer-rendering.md#the-edit).

The optional FPS counter appears in a corner of the stage below the toolbar.
It uses a small monospace label on a dark plate.

## Fullscreen

`F11`, `Full`, or a double-click fills the screen and hides the toolbar in
every mode. A note at the top, **Esc leaves full screen**, stays for about
three seconds. `Esc` exits fullscreen. In a window, it closes the Visualizer.

## Export MP4

The toolbar in each mode opens **Export MP4** in the main window, which
comes to the front. The tooltip of the key says so. In
**All commands** (`Ctrl+K`), the **View** group also opens this dialog, even
when the Visualizer is closed. The dialog uses the shared tool shell and
keeps Tab inside while it is on top.
Scene filters affect the export cycle. The dialog uses the current Voyage as
the default filter when Auto-advance is on, and turns on **Semantic matching**
for `Semantic` or for `Abstract & 3D` with `Semantic` timing. Its own scene
edits stay in the dialog.
**Semantic matching** stays independent of the Voyage buttons so exports
can match sections inside any checked subset of landscapes. When landscapes
from multiple themes are checked and matching is on, **Landscape variants**
lists 13 effects and **Tunnels** lists 32 passages. Excluding the host
disables its variant. Ordered tours and single themes have 19 tunnels. With
**Abstract & 3D**, matching selects from the included shaders. If all
gate tunnels were excluded, restoring landscapes also restores the first
tunnel. A Voyage button is selected when the checked landscapes match it.
The dialog shows the active output path and progress during the export.
Choosing an existing destination requires explicit confirmation before
rendering starts.
