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
  display: {fontFamily: "Syncopate", fontSize: "20px",
    fontWeight: 700, lineHeight: 1.041}
  headline: {fontFamily: "IBM Plex Sans", fontSize: "20px",
    fontWeight: 600, lineHeight: 1.041}
  section: {fontFamily: "IBM Plex Sans", fontSize: "18px",
    fontWeight: 600, lineHeight: 1.041}
  title: {fontFamily: "IBM Plex Sans", fontSize: "15px",
    fontWeight: 600, lineHeight: 1.041}
  body: {fontFamily: "Inter", fontSize: "13px",
    fontWeight: 500, lineHeight: 1.21}
  button: {fontFamily: "Inter", fontSize: "13px",
    fontWeight: 500, lineHeight: 1.21}
  clip: {fontFamily: "Inter", fontSize: "12px",
    fontWeight: 500, lineHeight: 1.21}
  small: {fontFamily: "Inter", fontSize: "11px",
    fontWeight: 500, lineHeight: 1.21}
  metadata: {fontFamily: "Inter", fontSize: "10px",
    fontWeight: 500, lineHeight: 1.21}
  print: {fontFamily: "Inter", fontSize: "12px",
    fontWeight: 500, lineHeight: 1.21}
  value: {fontFamily: "Cascadia Mono", fontSize: "11px",
    fontWeight: 400, lineHeight: 1.21}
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
  action-primary: {backgroundColor: "{colors.accent}", textColor: "{colors.canvas}",
    typography: "{typography.button}", rounded: "{rounded.control}", height: "30px"}
  action-secondary: {backgroundColor: "{colors.raised}", textColor: "{colors.text}",
    typography: "{typography.button}", rounded: "{rounded.control}", height: "30px"}
  category-chip: {backgroundColor: "{colors.panel}", textColor: "{colors.muted}",
    typography: "{typography.button}", rounded: "{rounded.control}", height: "22px"}
  category-chip-selected: {backgroundColor: "{colors.hover}", textColor: "{colors.text}",
    typography: "{typography.button}", rounded: "{rounded.control}", height: "22px"}
  sample-row: {backgroundColor: "{colors.raised}", textColor: "{colors.text}",
    typography: "{typography.clip}", rounded: "{rounded.control}", height: "44px"}
  transport-primary: {backgroundColor: "{colors.accent}", textColor: "{colors.canvas}",
    rounded: "{rounded.transport}", width: "42px", height: "42px"}
  rail-action: {backgroundColor: "{colors.modular-face}", textColor: "{colors.modular-cream}",
    rounded: "{rounded.control}", width: "48px", height: "30px"}
  shell-frame: {backgroundColor: "{colors.modular-utility}", textColor: "{colors.modular-cream}",
    typography: "{typography.section}", rounded: "{rounded.window}"}
  shell-primary: {backgroundColor: "{colors.modular-primary}", textColor: "{colors.modular-ink}",
    typography: "{typography.button}", height: "30px"}
  shell-danger: {backgroundColor: "{colors.modular-danger}", textColor: "{colors.modular-cream}",
    typography: "{typography.button}", height: "30px"}
  mastering-pedal: {backgroundColor: "{colors.modular-face}", textColor: "{colors.modular-cream}",
    rounded: "{rounded.pedal-metal}", width: "184px", height: "228px"}
  fx-card: {backgroundColor: "{colors.modular-marine}", textColor: "{colors.modular-cream}",
    rounded: "{rounded.pedal-metal}", width: "198px", height: "228px"}
  mixer-strip: {backgroundColor: "{colors.mixer-metal}", textColor: "{colors.mixer-ink}",
    rounded: "{rounded.mixer-strip}", width: "108px"}
---

# Design System: MixJam Techno

## Overview

The arrangement is the main work area. All three themes share one layout,
control behavior, and accessible names. The front matter defines the tokens.
Use the following pages for the rules that apply across the application.

- [Visual identity and color](design/system-color.md)
- [Type, layout, and materials](design/system-geometry.md)
- [Controls and design rules](design/system-controls.md)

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
- [Step synth](design/components-step-synth.md) covers the two grids,
  expressive value lanes and the pattern tools above the board.
- [Step synth controls](design/components-step-synth-controls.md) covers
  Sample, the two oscillators, five drum kits, presets and audition.
- [Options, dialogs, and feedback](design/components-dialogs.md): Options,
  utility windows, blocking dialogs, empty states.
