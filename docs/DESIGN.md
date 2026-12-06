---
name: MixJam Techno
description: A modern native Windows studio for arranging, mixing, and mastering classic sounds.
colors:
  canvas: "#15171a"
  panel: "#1c1f23"
  raised: "#282c31"
  hover: "#34393f"
  line: "#3c4249"
  text: "#eceff1"
  muted: "#a4aeb6"
  accent: "#bee860"
  coral: "#ff8282"
  warning: "#e8c585"
  selection: "#3e5228"
  drag-label: "#f5dc92"
  aero-canvas: "#144084"
  aero-panel: "#0b2450"
  aero-accent: "#96ec5a"
  vintage-canvas: "#0b0d0c"
  vintage-panel: "#141815"
  vintage-accent: "#f89e3e"
  orchestra: "#989edc"
  drum: "#d99d78"
  bass: "#a2c485"
  voice: "#b99ecb"
  effect: "#d99192"
  keys: "#d69abe"
  sphere-wave: "#7fbeb9"
  sequence: "#89b0d2"
  loop: "#d4c182"
  other-sample: "#bbb39f"
  modular-utility: "#444f46"
  modular-marine: "#263e42"
  modular-granite: "#404844"
  modular-red: "#922c26"
  modular-olive: "#505e52"
  modular-indigo: "#1a1e1c"
  modular-utility-accent: "#f89e3e"
  modular-marine-accent: "#68ced6"
  modular-granite-accent: "#d8e0d6"
  modular-red-accent: "#ec786a"
  modular-olive-accent: "#f69a3a"
  modular-indigo-accent: "#f69a3a"
  modular-ink: "#0c0e0d"
  modular-cream: "#f8f4e8"
  modular-face: "#181c1a"
  modular-primary: "#daded6"
  modular-danger: "#8a3024"
  meter-ivory: "#f4ecd0"
  meter-green: "#6acc74"
  meter-amber: "#f6b640"
  meter-red: "#ec4434"
  mixer-metal: "#c9c2af"
  mixer-ink: "#1c1d1a"
  mixer-face: "#222626"
  mixer-amber: "#dcac52"
  hardware-panel-top: "#393c41"
  hardware-panel-bottom: "#25272b"
  hardware-key-top: "#3f4348"
  hardware-key-bottom: "#282b2f"
  hardware-key-ink: "#12150e"
  hardware-legend: "#ced1d0"
  hardware-legend-dim: "#aaafb2"
  hardware-value: "#d6e2c4"
  hardware-display: "#090b0c"
  hardware-amber: "#f6b240"
typography:
  display:
    fontFamily: "Syncopate"
    fontSize: "20px"
    fontWeight: 700
    lineHeight: 1.041
  headline:
    fontFamily: "IBM Plex Sans"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.041
  section:
    fontFamily: "IBM Plex Sans"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1.041
  title:
    fontFamily: "IBM Plex Sans"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: 1.041
  body:
    fontFamily: "Inter"
    fontSize: "13px"
    fontWeight: 500
    lineHeight: 1.21
  button:
    fontFamily: "Inter"
    fontSize: "13px"
    fontWeight: 500
    lineHeight: 1.21
  clip:
    fontFamily: "Inter"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.21
  small:
    fontFamily: "Inter"
    fontSize: "11px"
    fontWeight: 500
    lineHeight: 1.21
  metadata:
    fontFamily: "Inter"
    fontSize: "10px"
    fontWeight: 500
    lineHeight: 1.21
  print:
    fontFamily: "Inter"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.21
  value:
    fontFamily: "Cascadia Mono"
    fontSize: "11px"
    fontWeight: 400
    lineHeight: 1.21
rounded:
  mixer-strip: "1.5px"
  clip: "2px"
  control: "2.5px"
  transport: "3px"
  window: "4px"
  pedal-metal: "9px"
  pedal-plastic: "10px"
spacing:
  item-vertical: "6px"
  item-horizontal: "8px"
  button-horizontal: "10px"
  panel-horizontal: "18px"
components:
  action-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.canvas}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    height: "30px"
  action-secondary:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    height: "30px"
  category-chip:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.muted}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    height: "22px"
  category-chip-selected:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.text}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    height: "22px"
  sample-row:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    typography: "{typography.clip}"
    rounded: "{rounded.control}"
    height: "44px"
  transport-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.canvas}"
    rounded: "{rounded.transport}"
    width: "42px"
    height: "42px"
  rail-action:
    backgroundColor: "{colors.modular-face}"
    textColor: "{colors.modular-cream}"
    rounded: "{rounded.control}"
    width: "48px"
    height: "30px"
  shell-frame:
    backgroundColor: "{colors.modular-utility}"
    textColor: "{colors.modular-cream}"
    typography: "{typography.section}"
    rounded: "{rounded.window}"
  shell-primary:
    backgroundColor: "{colors.modular-primary}"
    textColor: "{colors.modular-ink}"
    typography: "{typography.button}"
    height: "30px"
  shell-danger:
    backgroundColor: "{colors.modular-danger}"
    textColor: "{colors.modular-cream}"
    typography: "{typography.button}"
    height: "30px"
  mastering-pedal:
    backgroundColor: "{colors.modular-face}"
    textColor: "{colors.modular-cream}"
    rounded: "{rounded.pedal-metal}"
    width: "184px"
    height: "228px"
  fx-card:
    backgroundColor: "{colors.modular-marine}"
    textColor: "{colors.modular-cream}"
    rounded: "{rounded.pedal-metal}"
    width: "198px"
    height: "228px"
  mixer-strip:
    backgroundColor: "{colors.mixer-metal}"
    textColor: "{colors.mixer-ink}"
    rounded: "{rounded.mixer-strip}"
    width: "108px"
---

# Design System: MixJam Techno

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

## Typography

**Display Font:** Syncopate Bold (700) paints only the MIXJAM brand in every
theme.

**Heading Font:** IBM Plex Sans SemiBold (Studio), Michroma at 86% scale
(Aero), or Barlow Condensed SemiBold at 120% scale (Vintage).

**Body Font:** Inter Medium (Studio), Fira Sans Medium (Aero), or Barlow Medium
(Vintage). Inter Medium supplies shared fallback symbols.

**Print Font:** The text face of the current theme for printed hardware legends.

**Value Font:** Cascadia Mono Regular for values and names in graphical displays.
The application bundles it with its SIL Open Font License 1.1.

Heading faces pin every uppercase title row to a uniform 1.041 em line box.
Measured rise offsets (`0.1555 em`, `0.176 em`, `0.2162 em`) center the title
letters in those rows.

### Hierarchy

- **Display** (700, 20px base, 11px or 9px subtitle): `MIXJAM` header mark with
  the muted `TECHNO` sub-mark.
- **Headline** (600, 20px) and **Section** (600, 18px, uppercase): Arrangement
  header and floating window titles.
- **Title** (600, 15px, uppercase) and **Board Heading** (600, 16px): Top-bar
  project name and lower-panel board titles. The project name shrinks to a 9px
  floor below full width.
- **Body & Button** (500, 13px, 1.21 line-height): Form labels, actions, tool
  inputs, and track headers.
- **Clip / Small / Metadata** (500, 12px / 11px / 10px): Arrangement clip
  names, compact resets, and pedal eyebrows (`8.5px`). Clip names shrink to
  10px below 28pt height.
- **Print / Value** (600, 12px / 400, 11px): Studio hardware legends and display
  readouts.

### Typography rules

**The Name Remains Rule.** Keep clip sample names visible at every zoom and
lane height. Use one line below 38pt and up to two lines when taller. Truncate
long names and show full names in tooltips.

**The Latin Uppercase Transliteration Rule.** Transliterate Romanian diacritics
before uppercase display: `Ș/Ş -> S`, `Ț/Ţ -> T`, `Â/Ă -> A`, `Î -> I`. Keep
exact spelling in stored names and paths.

## Layout

The native viewport opens at 1440x1000 logical points and enforces a 960x720
minimum at 100% display scaling. Structural panels dock from outer to inner
priority:

- 64pt top bar, which narrows its 42x42 transport keys to 34x34 below 1240pt
  when the title needs room.
- 30pt status bar.
- 84pt labeled (or 64pt icon-only) left tool rail.
- Optional lower board panel.
- Full-width collapsible Sounds panel below the score, 288pt high by default,
  and 280pt collapsible Inspector (28pt bar or strip when folded).
- Arrangement canvas with a 60pt overview, toolbar, 26pt ruler, and 196pt lane
  headers.

Lower boards claim preferred minimum heights (`Mixer` 400pt, `Mastering` 346pt,
`FX returns` 320pt, `Step synth` 580pt). Taller boards can shrink to 370pt to
leave 150pt for the lanes.

Floating windows use the shared collapsible shell and collapse in place to
their 44pt header bar. Resizable windows open to content-fit sizes (`300x160`
minimum) and show solid scrollbars when content overflows. The Mastering and FX
Deep Edit windows are fixed to their content size with no resize handles or
scrollbars. Scrollable panes draw 4pt floating scrollbars over content, and do
not take layout width.

## Elevation & Depth

Studio relies on tonal separation and hairline 1pt borders with flat borderless
popups. Aero shades raised widgets vertically from +6% at the top to -10% at
the foot. It adds a soft white gloss (alpha 10/255) and rims controls over
translucent tool bays. Vintage places brushed olive-sage plates inside dark
rack cabinets with recessed seams, slotted corner screws, and 3D hardware
bevels. A sheen from the lamp crosses each plate.

### Shadow Vocabulary

- **Window Shadow**: A soft drop shadow (`[0, 5]`, blur 12, black alpha 85/255)
  sits under every open or collapsed floating shell. Blocking modals add a
  black alpha 85/255 backdrop.
- **Mastering Pedal Lift** (`mastering-pedal`): An upper-left key light at 135
  degrees casts `[5, 8]` blur-16 ambient and `[1, 2]` blur-4 contact shadows
  under a 4pt extruded body. Vintage cards add a 6pt lit bevel and 4pt shade
  walls.
- **Aero Card Drop** (`aero-card`): A quiet `[0, 3]` blur-8 shadow (alpha
  100/255) lifts molded-plastic pedal and FX shells above the rack bay.

### Depth rules

**The Code-Only Hardware Rule.** Paint every chassis bevel, screw, rotary dial,
meter, pedal face, and Mixer strip in code. Use `egui` geometry, or textures
that code makes from a seed and keeps. Use prepared artwork only for the brand
mark and rail alpha masks. Apply state changes immediately.

**The One Lamp Rule.** One lamp at the upper left lights all hardware of a
theme. Bevels, highlights, and shadows agree with it. A raised control has a
contact shadow. Parts of one kind can have small seeded differences in gloss,
but never dust, fingerprints, or scratches in Studio.

**The Wear Rule.** Only Vintage shows wear. A tool plate can have one or two
small chips near its corners and faint dust along its lower edge. Wear stays
in the margin of the plate, clear of print and controls. A seed sets the wear,
so it does not change between frames. The contrast tests set the strength of
every material detail in Aero and Vintage.

**The Display Rule.** A scope or a value readout can be a recessed display with
a bezel and faint glass. The glass must not decrease the contrast of the text
below the limits in this document. Several scopes of one tool share one
display, and the values of one row of dials share one readout strip.

**The Print Rule.** Group hardware controls with printed brackets, engraved
grooves, and shared displays, not with a box around each group. Do not add
accent stripes. Do not repeat a word that a group title or a unit already
gives: the dials under MID are HZ, GAIN, and Q, and a value shows its unit
once.

## Shapes

Corner radii come from `Roles::corner(base)`:

- Studio halves radii to a `4pt` maximum (`4pt` on flat cards).
- Aero scales radii by `1.6x` to a `14pt` maximum (`10pt` on plastic cards).
  Clips cap at `8pt` so names clear corners.
- Vintage keeps nominal radii: `9pt` on 3D metal pedals, `7pt` on Vintage
  panels and rack cabinets, and `6pt` on metal bays.

Resting controls use 1pt borders. Selection and keyboard focus use 2pt rings.
Rail tools mark selection with a 2pt left accent bar and keep accent outlines
only for keyboard focus.

Every Mastering pedal and FX return unit keeps a clear nameplate band above its
deck rule. Motif frames, sunbursts, bezels, stripes, and phase waves stay
inside `HEADER + 4.0 .. FOOTER_TOP - 4.0` (Mastering) and `y = +72 .. -48`
(FX). This bound keeps strokes clear of header titles and corner screws.

## Components

### Buttons

Workspace primary (`action-primary`, Accent fill and dark ink) and secondary
(`action-secondary`, Raised fill) buttons are 30pt tall with 2pt focus
outlines. Hardware shell buttons use pale-metal primary (`modular-primary` /
`modular-ink`), dark secondary (`modular-face` / `modular-cream`), and rust-red
destructive triggers (`modular-danger`). Pressed shell buttons move down 1pt.

### Chips

Sounds browser category chips toggle active filters with a swatch and text
label (`22pt` height). Under the Mastering pedalboard, a `30pt` well strip
shows all 13 pedals as color chips in signal order. Studio uses enamel chips.
Aero and Vintage add a family accent bar. An outline marks the cards in view.

### Cards / Containers

**Mastering Pedalboard.** Hardware cards are `228pt` tall (`184pt` minimum
width, `220pt` for 3-knob units). Directional `22pt` patch cables link them
between a `136pt` Input VU + Trim unit and a `180pt` Output LUFS/true-peak +
`OVER` unit. Each card holds:

- a `36pt` nameplate band with an optional `Booster` eyebrow at `y = 11`, a
  `13pt` title, a `38x20` `Edit` button, and a lit active lamp,
- inline `GR` LEDs or a `164pt` 3-band strip,
- dial columns with editable values on a shared strip in Studio or in
  individual wells in Aero and Vintage,
- left and right reorder buttons around the pedal power switch.

To open `Mastering deep edit`, click `Edit` on a card, click the `Booster EQ`
curve, or double-click a signal-order chip. The neutral rack shell pairs
unit-skinned parameter bays with neutral `Master telemetry`. Each bay keeps
light-faced plates, motif art, knob caps, `Reset`, amber `Bypass all`, and
unit-accented scopes with `Booster EQ` response and `?` help. Off and
chain-bypassed faces dim but stay editable.

**FX Returns Rack.** Four `228pt`-tall cards (`198pt+` wide) sit side by side
with `y = +72 .. -48` motif decks. Studio uses a graphite panel and mounting
rails. Aero and Vintage use the Marine bay. Each card exposes `In`, `S`,
`Lim`, `Edit`, effect and preset pickers, up to 4 macro dials, return meters,
and `Clear tail`. Macro values share a glass strip in Studio. Aero and
Vintage use `56x20` wells when wide and compact wells at minimum width.
The `816x544` / `816x624` `FX deep edit` window adds
`FX 1`–`FX 4` color-coded tabs, one `Active` switch, and pinned
`Output`/`Return` dials. It also includes a collapsible `Post-Limiter Ducker`,
module-scoped knob caps and scopes, `Reset`, and contextual `?` help.

**Floating Windows & Channel Strip.** One collapsible shared hardware shell
wraps the floating tools, Help windows, blocking dialogs, and `Track N EQ`.
Most windows resize and scroll, while `Mastering deep edit` and `FX deep edit`
stay fixed to their content size. Tool bodies include:

- Time Stretcher (`Marine`): `Original BPM` and `Target BPM` bays with a live
  speed and length readout.
- Sample Editor (`Granite`): a waveform `Trim range` editor and a
  `Pitch & speed` bay.
- Effect Studio (`Red`): six accented bays (`bat_toggle` switches on five bays,
  two on `Echo`, and a `key_strip` on `Distortion / output`) with shared rotary
  knobs.
- `Track N EQ`: a `736x520` body with instrument scopes and dials.

### Inputs / Fields

Shared hardware dials give 150pt vertical full-range drag, `Shift` fine
precision, scroll-wheel steps, and double-click reset. Recessed dark value
wells accept typed keyboard entry with optional units.

### Navigation

- The top bar pairs transport, BPM, and project status.
- The left rail groups File, Clips, Mix, Sound, and Library actions above
  collapsible icon mode.
- The tool rail switches Mixer, Mastering, FX returns, and Step synth in the
  lower panel.
- `Ctrl+K` opens the searchable 580pt command palette.
- Status bar panel switches persist workspace visibility.

### Arrangement, Mixer & Step Synth

Arrangement lanes support 20pt, 30pt, and 40pt row heights with lane M/S
switches and a small pan knob. The 108pt-wide Mixer board uses piecewise dB
faders, compact `U` (Unity) and `C` (Center) keys, and routing switches. The
512pt-high Step synth board displays 1, 2, or 4 bars of 16 steps by 25 visible
pitch rows.

## Do's and Don'ts

### Do

- **Do** give every surface the current theme's roles and material. Keep
  `Syncopate` for the `MIXJAM` product mark in all themes.
- **Do** keep track numbers stable and give every widget an explicit accessible
  name. Verify changed layouts at `960x720` (`100%` display scaling).
- **Do** bound pedal and FX motif borders below the header divider
  (`HEADER + 4pt`, `y = 72`) without a redundant top stripe.
- **Do** preserve these five owner-accepted compact exceptions:
  - Mixer `U` (Unity) and `C` (Center) keys, and rail controls below 24pt.
    The accessible names and tooltips keep the full words.
  - Step synth `14pt` cells on a `16pt` row pitch.
  - Icon-only collapsible rail mode (names stay in tooltips).
  - Both the category menu and the chip row in Sounds.
  - No web or mobile `Platform` tag for Windows desktop.

### Do not

- **Don't** mix materials across themes. Use no ivory strips in Studio or Aero,
  no metal bevels in Aero, and no plastic gloss in Studio.
- **Don't** resize controls for a single theme. A size by importance (large
  dials for main values, small dials for trims) applies to all three themes.
- **Don't** put hardware materials on the arrangement, the Sounds panel, or the
  Inspector in Studio.
- **Don't** add dust, fingerprints, scratches, or wear to Studio hardware.
- **Don't** branch on a theme inside tool bodies or interaction logic. Add
  semantic roles to the theme registry or extend shared painters instead.
- **Don't** use color as the sole cue for state, selection, or sound category.
- **Don't** put application rules in the visual layer.
- **Don't** cite screenshots as evidence for DSP parity, hardware behavior, or
  screen-reader support.
- **Don't** let decorative frames or corner hardware overlap pedal nameplate
  text or move buttons.

## Detailed design pages

These pages hold the per-panel chapters and state matrices.

### Foundations

- [Overview](design/overview.md#overview): the design goal, the three themes,
  the key characteristics, and the code that paints the interface.
- [Themes](design/themes.md): Studio, Aero, and Vintage, and what each changes.
- [Colors](design/colors.md): primary, secondary, and neutral roles, the tool
  palettes, the Mastering and FX motifs, and Mixer tokens.
- [Typography](design/typography.md): faces, sizes, and text roles.
- [Layout](design/layout.md): window regions, sizes, and spacing.
- [Elevation, depth, and shapes](design/elevation-and-shapes.md): layering and
  corner rules.
- [UI inventory](UI-INVENTORY.md): every screen, tab, dialog, and popup, with
  its edges, code, and captures.

### Component pages

- [Actions, rail, and Sounds panel](design/components-shell.md): transport,
  library loading, tool rail, Sounds panel.
- [Command list and status bar](design/components-commands-and-status.md):
  command list, status bar.
- [Inspector, overview, and top bar](design/components-score.md): Inspector,
  panel room, song overview, top bar.
- [Score toolbar and Maximise](design/components-score-toolbar.md): score
  toolbar and Maximise.
- [Sounds and clips](design/components-clips.md): clip drawing and arrangement
  lanes.
- [Mixer and Channel Strip](design/components-boards.md): the Mixer board and
  the Track EQ window.
- [Shared shell and controls](design/components-shared-controls.md): the window
  shell and the controls that boards and tool windows share.
- [Mastering board and FX returns](design/components-racks.md): the two
  hardware racks of the lower panel and their Deep Edit windows.
- [Sound tools and Album Review](design/components-tools.md): Time Stretcher,
  Effect Studio, Sample Editor, Album Review.
- [Visualizer](design/components-visualizer.md): Analyzer, Sample, and Party
  window layouts and rules.
- [Step synth](design/components-step-synth.md): the Step synth board.
- [Step synth grid, tempo, and actions](design/components-step-synth-controls.md):
  the pitch grid, scale, tempo, voice, and actions.
- [Options, dialogs, and feedback](design/components-dialogs.md): Options,
  utility windows, blocking dialogs, empty states.
