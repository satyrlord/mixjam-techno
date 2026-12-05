# Overview

This page is part of [DESIGN.md](../DESIGN.md). In this page, "this document"
means DESIGN.md and the pages that it links.

Design goal: **"A clear live-set score"**

The arrangement is the main work area. Graphite surfaces separate clip names,
track numbers, and playback controls. Lime marks primary actions (amber in
Vintage). Category colors identify the same sounds in the Sounds panel and the
arrangement.

The application has three complete themes that the owner selected: Studio
(the default), Aero, and Vintage. Each theme covers every surface: the
arrangement, Sounds panel, Mixer, boards, tools, menus, tooltips,
confirmations, and feedback. See [Themes](themes.md#themes). The rest
of this document describes the shared layout and behavior, which no theme
changes. Shared painters draw the panels, chassis, buttons, dials, pedals, and
Mixer strips in all three themes.

In Vintage, every window and board sits on black rack rails with these details:

- olive-sage anodized plates and slotted corner screws,
- cream silk-screen legends and orange-amber indicators,
- rotary dials with fluted dark skirts and silver caps.

Studio paints graphite panels with vivid stompbox colors, and Aero paints
molded plastic shells.

Every theme keeps the tool palette identities, in its own shades:

- Marine cyan for Time Stretcher and the FX returns board.
- Granite gray for Sample Editor.
- Synth red for Effect Studio.
- Olive for Step synth.
- Indigo for the Mastering board and its help.

Utility dialogs use the neutral body of the theme: graphite in Studio, cobalt
in Aero, and neutral metal in Vintage, with an optional orange-yellow accent.
The orange-yellow accent does not replace the tool identities. One shell and
control family covers musical tools and utility tasks. Vintage keeps the warm
graphite workspace and the graphite and ivory Mixer strips. Studio and Aero
paint the workspace and strips in their own materials. Native operating-system
windows and file pickers keep their OS presentation.

If `local-data/research/PRODUCT.md` and `local-data/research/COMPATIBILITY.md`
exist, they control product behavior.

**Key Characteristics:**

- Dark surfaces with off-white text and restrained borders, in the material
  of each theme.
- Syncopate for the product name, uppercase titles in the heading face of the
  theme, and the text face of the theme for all other text.
- A wide arrangement. The transport is above it. The tool rail is at the left
  and the Inspector is at the right. The Sounds panel and the boards are
  below.
- Lime primary actions (amber in Vintage), category-colored clips, and coral
  recording signals.

The implementation is native Windows Rust with eframe/egui:

- The modules of `ui/src/view/` paint the workspace: the top bar, rail, status
  bar, score, clips, and the boards of the lower panel.
- `ui/src/theme.rs` holds the theme roles.
- `ui/src/mixer/` paints the Mixer.
- `ui/src/sounds.rs`, `ui/src/inspector.rs`, `ui/src/overview.rs`, and
  `ui/src/commands.rs` hold the Sounds panel, Inspector, song overview, and
  command list. `ui/src/room.rs` decides which panels fit.
- `ui/src/dialog.rs` owns every floating shell and its lifecycle.
- `ui/src/controls/` owns the rendering and interaction of reusable controls.
- `ui/src/stretch.rs`, `ui/src/effects.rs`, and `ui/src/sample_editor.rs`
  hold the tool window bodies. `ui/src/step_synth.rs` holds the Step synth
  board. `ui/src/tools.rs` holds the task adapters.
- `src/application.rs` holds the application state and behavior.

Front matter and typography tokens in `DESIGN.md` use portable `px` labels for
egui logical points. Prose in `DESIGN.md` and these pages uses `pt` or
`points`. The front matter records native component metadata. It does not
define browser components or application behavior.
