# Visual identity and color

Part of the [MixJam Techno design system](../DESIGN.md).

## Overview

The design goal is "A clear live-set score."

MixJam Techno is a native desktop studio for Windows, built in Rust
(`eframe`/`egui` at 100% display scaling). The multitrack Arrangement is the
main work area. Docked panels hold the transport, the sound browser, the
inspector, and the lower boards for mixing and mastering. Collapsible floating
windows hold the hardware tools. A theme change updates palette, surface
material, corner shape, and typefaces. All themes keep the same workspace
layout, accessible names, and control behavior. Component pages specify any
differences in placement inside a shared surface.

Each theme gives the studio a distinct material:

- **Studio** (default) uses a flat graphite workspace, graphite hardware, and
  bright lime accents.
- **Aero** paints molded plastic shells in Y2K style over deep cobalt and navy.
  Light comes through water: faint caustics and ribs in the tool chassis,
  gel keys, and a dial scale that glows up to the value.
- **Vintage** pairs dark rack cabinets with brushed olive-sage plates, slotted
  corner screws, amber indicators, and custom 3D stompboxes. The hardware is
  worn: each knob is a little different, displays have smoked glass, lit keys
  glow through rubber, and tool plates have small chips and faint dust.

Code painters draw every chassis, dial, and unit motif, plus the ivory and
graphite Vintage Mixer strips. The brand mark and rail masks use PNGs.

**Studio hardware direction.** The owner approved a hardware look for Studio
on 2026-11-30. The tool windows, boards, Mixer, and transport become graphite
instrument panels:

- one lamp at the upper left, with contact shadows under raised parts,
- spun knobs in three sizes by importance, machined faders, backlit keys,
- recessed displays with a bezel and faint glass for scopes and values,
- neutral printed legends, and color only on lit parts.

The arrangement, the Sounds panel, and the Inspector stay flat.

**Key Characteristics:**

- Dark studio canvases with crisp off-white or warm silk-screen legends in all
  themes.
- One shared layout across Studio, Aero, and Vintage, with material details
  inside the theme registry and shared painters.
- Six fixed tool palettes (Utility, Marine, Granite, Red, Olive, Indigo) and
  custom enclosures for each Mastering and FX unit.
- Product scope and compatibility specifications govern application behavior.

## Colors

Each semantic role changes its RGB values per theme in the theme registry.
Contrast polarity and functional roles stay constant across the workspace,
boards, and floating tools.

### Primary

- **Workspace Accent** (`accent` in Studio, `aero-accent` in Aero,
  `vintage-accent` in Vintage): Marks Play/Pause, primary empty-state actions,
  the playhead, active routing switches, and keyboard focus outlines.
- **Signal Coral** (`coral`): Marks record arm and capture, validation errors,
  missing source states, and selected notes in Step synth.

### Secondary

- **Category Identities** (`orchestra`, `drum`, `bass`, `voice`, `effect`,
  `keys`, `sphere-wave`, `sequence`, `loop`, `other-sample`): Nine category
  colors and a neutral fallback (`assets/categories/categories.json`) identify
  sound families. Sounds rows use a 20% overlay, and Arrangement clips use the
  full fill with dark text.
- **Metering & Reduction Lamps** (`meter-ivory`, `meter-green`, `meter-amber`,
  `meter-red`): Drive the Input VU face and the -14 LUFS target band. They also
  drive gain-reduction meters, the -1 dBTP ceiling line, and the latched `OVER`
  indicator.

### Tertiary

**Tool & Board Palettes** assign one fixed palette to each tool or board:

- Marine cyan: Time Stretcher and the FX returns bay.
- Granite: Sample Editor.
- Red: Effect Studio. In Vintage Red, focus rings use warm cream
  (`modular-cream`) because the Red accent reaches 2.86:1 against its chassis,
  below the 3:1 minimum.
- Olive: Step synth.
- Indigo: the Mastering rack bay.
- Utility: utility windows and blocking dialogs.

**Polarity & Override Highlights**: `mixer-amber` marks inverted polarity on
Mixer strips.

### Neutral

- **Workspace Surfaces & Ink** (`canvas`, `panel`, `raised`, `hover`, `line`,
  `text`, `muted`, `selection`, `warning`, `drag-label`): Separate timeline
  chrome, browser rows, dividers, and pointer drag badges.
- **Hardware Chassis Neutrals** (`modular-ink`, `modular-cream`, `modular-face`,
  `modular-primary`, `modular-danger`): Define dark recessed bays, value wells,
  pale-metal primary buttons, and rust-red destructive triggers (`Confirm
  discard`). `mixer-metal` and `mixer-ink` paint Vintage Mixer strips.
- **Studio Hardware Surfaces & Readouts** (`hardware-panel-top`,
  `hardware-panel-bottom`, `hardware-key-top`, `hardware-key-bottom`,
  `hardware-key-ink`, `hardware-legend`, `hardware-legend-dim`,
  `hardware-value`, `hardware-display`, `hardware-amber`): Paint coated
  graphite panels, unlit key faces, printed legends, recessed display faces
  and values, and hardware warning/reduction amber in Studio.

### Bespoke Pedal & FX Motifs

The 13 Mastering pedals and 4 FX units paint 16 procedural `MotifStyle` decks:

- Mastering decks: `GraphicGrid`, `SteppedFrame`, `WoodCheeks`,
  `DiagonalStripe`, `TubeVents`, `AluminumCurve`, `RackMeterDeck`,
  `RadialSunburst`, `AtmosphericGradient`, `TapeDeckInset`, `PhaseBezel`, and
  `TriBandWells`.
- FX decks: `DualSubBays`, `CosmicNebula`, `DriveRail`, and `EmptyBay`.

Each unit pairs a scoped `KnobStyle` (`Default`, `Anodized`, `DarkPhenolic`,
`BrushedChrome`). Every deck keeps at least 5:1 ink contrast in lit and
bypassed states.

### Color rules

**The Shared Category Rule.** Use the same color for a sound family in the
Sounds browser and the Arrangement. Always pair color with a visible name or
category label.

**The Theme Material Isolation Rule.** Keep the three materials separate.
Studio hardware is coated graphite metal, Aero is molded plastic, and Vintage
is brushed metal. The Studio workspace stays flat. Tool bodies must ask for
theme roles or shared painters instead of a theme enum.

**The Lit Color Rule.** On Studio hardware, printed legends and dials are
neutral. Only a lit part has color: lime for on or active, amber for a warning
or gain reduction, and coral for record and errors. Do not give a section, a
group, or a bay its own color.

**The Five-to-One Enamel Contrast Rule.** Every custom pedal face and FX deck
must keep at least 5:1 text contrast across all silk-screen zones. This rule
applies in active and bypassed states.
