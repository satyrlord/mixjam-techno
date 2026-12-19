# UI inventory: lower panel

These screens belong to the [UI inventory](../UI-INVENTORY.md). The
[field list](../UI-INVENTORY.md#how-to-use-this-page) explains each entry.

## Lower panel

The lower panel shows one board at a time. Each board is a separate screen.
The Mixer, Mastering, FX returns, and Step synth buttons of the rail choose
the board.

### B0: Panel frame and top row

- **Opens**: a board button in the rail, or the Boards switch.
- **Palette**: workspace roles.
- **Holds**: the top divider with its grip, and the 28-point top row. The row
  has the board name, a separator, and the board controls:
  - Mixer: Export tracks….
  - Mastering: the preset selector, Bypass all, the board state, and
    Mastering help.
  - FX returns: Clear all FX tails.
  - Step synth: Notes, Effects, undo, redo, loop range, Extend to N,
    selection, Deselect, Import details and Step synth help.
- **Edge** excludes the board bodies (B1 to B4.4) and the preset list (P6).
- **Code**: `ui/src/view/boards.rs`, `ui/src/view/boards/step_synth_host.rs`,
  `ui/src/room.rs`.
- **Spec**: [Lower panel](../design/layout.md#lower-panel),
  [architecture](../architecture/boards.md#the-lower-panel).
- **Captures**: `mixer`, `master`, `fx-board`, `step-synth`,
  `boards-folded`.

### B1: Mixer

- **Opens**: Mixer in the rail.
- **Palette**: the Mixer tokens (see [Colors](../design/colors.md#mixer)).
- **Holds**: the track strips (header display, gain fader, pan, four sends,
  EQ, Mute, Solo, polarity, L, R, and the status line), the FX return strips
  with Edit, the Master strip (true-peak meter, peak readout, OVER lamp, and
  Bypass), and the horizontal scroll bar.
- **Edge**: Track N EQ (T4), FX deep edit (T6), and Export tracks… in the top
  row (B0).
- **Code**: `ui/src/mixer.rs`, `ui/src/mixer/`.
- **Spec**: [Mixer](../design/components-boards.md#mixer),
  [guide](../user-guide/mixing.md#mixer).
- **Captures**: `mixer`, `mixer-dense`, `mixer-empty`, `mixer-states`.

### B2: Mastering

- **Opens**: Mastering in the rail.
- **Palette**: Indigo.
- **Holds**: the Input unit (Trim and VU meter), the row of pedal cards (13
  pedals, each with its motif, main dials, power, gain-reduction readout, and
  Edit), the Output unit (loudness, true peak, and OVER lamp), the
  signal-order chip strip, and the mark that the Limiter runs last.
- **Edge**: the preset selector and Bypass all (B0), the preset list (P6),
  Mastering deep edit (T5), and Mastering help (U5.4).
- **Code**: `ui/src/master.rs`, `ui/src/master/` except `deep_edit.rs`.
- **Spec**: [Mastering board](../design/components-racks.md#mastering-board-and-deep-edit),
  [motifs](../design/colors.md#mastering-board-and-fx-rack),
  [guide](../user-guide/mixing.md#mastering).
- **Captures**: `master`, `master-active`, `master-reordered`, `master-end`,
  `master-metering`, `master-bypass`.

### B3: FX returns

- **Opens**: FX returns in the rail.
- **Palette**: Marine.
- **Holds**: four bus cards. Each card has a header (bus name, In, S, Lim,
  Edit), the effect and preset selectors, up to four main dials, the return
  meters, and Clear tail. An empty bus shows a key for each effect.
- **Edge**: Clear all FX tails (B0), FX deep edit (T6), the return strips of
  the Mixer (B1), and the return lanes (M10).
- **Code**: `ui/src/fx.rs`, `ui/src/fx/faces.rs`, `ui/src/fx/unit.rs`.
- **Spec**: [FX returns board](../design/components-racks.md#fx-returns-board-and-deep-edit),
  [guide](../user-guide/fx-returns.md).
- **Captures**: `fx-board`.

### B4.1: Step synth: Notes

- **Opens** from Step synth in the rail. Select Notes and Sample. The
  accessible name of the source key is `Source mode Sample`.
- **Palette** is Olive.
- **Holds** the shared settings column, bar strip, step ruler, pitch grid
  and lanes. Sample shows the source name, Palette sound, Source file…,
  Start, Find start and Loop source. The column also holds Pattern, Tempo,
  Voice and the 15 choices in Step synth preset.
  - Preset stays above the scrolling controls. Save pattern and Save sound
    stay in the footer.
  - The bar strip holds Listen, bar keys, Scale, Scale root, New line,
    Tools, Copy to, Fill and Clear bar.
  - Each pitch label plays one note. Check octave changes and ties.
  - Accent and Slide sit above the Value lane list. Check Velocity,
    Probability with Reseed, Micro-timing, Flam, Roll and Filter mod.
    Dots identify edited lanes and mixed selections.
- **Edge** excludes the top row (B0), board hint in the status bar (M3),
  Import details (U6) and pattern tools (P7).
- **Code** is in `ui/src/step_synth.rs` and `ui/src/step_synth/`.
- **Spec** covers the [board](../design/components-step-synth.md) and
  [controls](../design/components-step-synth-controls.md). See the
  [guide](../user-guide/tools-and-files.md#step-synth).
- **Captures** include `step-synth` and `missing-step-synth`.

### B4.2: Step synth: Effects

- **Opens**: Effects in the top row of the Step synth board.
- **Palette**: Olive.
- **Holds**: the six effect bays (Filter, Modulation, Echo, Robotize, Reverb,
  Distortion / output), the Filter Curve and Drive Curve scopes, and the
  play strip beside Listen.
- **Edge** excludes the settings column of the selected source (B4.1,
  B4.3 or B4.4). The bays are shared with Effect Studio (T3), so a change
  in `ui/src/effects_rack.rs` changes both screens.
- **Code**: `ui/src/effects_rack.rs`, `ui/src/step_synth/`.
- **Spec**: [Effect Studio](../design/components-tools.md#effect-studio),
  [guide](../user-guide/tools-and-files.md#step-synth).
- **Captures**: `step-synth-effects`.

### B4.3 Step synth in Synth mode

- **Opens** from Notes with `Source mode Synth`.
- **Palette** is Olive.
- **Holds** the pitched controls of B4.1. The Source section has Saw,
  Sq, Tri, Octave, Sub, the pitch display, Osc 2 and Detune. Check the
  second oscillator with a dual-oscillator preset.
- **Edge** excludes the top row (B0), Effects (B4.2) and pattern tools (P7).
- **Code** is in `ui/src/step_synth/settings.rs`, `notes.rs` and `lanes.rs`.
- **Spec** covers
  [voice controls](../design/components-step-synth-controls.md#tempo-and-voice).
  See the guide to
  [presets](../user-guide/tools-and-files.md#choose-a-source-and-preset).
- **Captures** include `step-synth-osc`, `step-synth-micro`,
  `step-synth-flam` and `step-synth-roll`.

### B4.4 Step synth in Drums mode

- **Opens** from Notes with `Source mode Drums`.
- **Palette** is Olive.
- **Holds** Step synth preset, Drum kit, Kit Bus, Pattern, Selected Voice
  and Tempo. Check each kit, including Twin Engine sample layers and the
  Lo-Fi controls on Gray Ghost and Dusty Mosaic.
  - Each of six to nine rows has a voice key, M, S and a play key. The
    first row uses `Select Kick`, `Kick mute`, `Kick solo` and
    `Audition Kick`. Each hit has a name such as `Kick, step 1`.
  - Check Cycle length, Follow length and dim repeats. Accent and the
    numeric lanes change the selected voice. Filter mod affects the kit.
  - The bar strip has New groove and Tools. Drums hides Scale, Scale
    root, Slide and Gate.
- **Edge** excludes the top row (B0), Effects (B4.2), pattern tools (P7)
  and the Windows file picker.
- **Code** is in `ui/src/step_synth/drum_grid.rs`,
  `ui/src/step_synth/settings/drums.rs` and `ui/src/step_synth/lanes.rs`.
- **Spec** covers the [drum grid](../design/components-step-synth.md#drum-grid)
  and [kit controls][kit].
  See the [voice guide](../user-guide/tools-and-files.md#edit-drum-voices).
- **Captures** include `step-synth-tin`, `step-synth-thunder`,
  `step-synth-twin`, `step-synth-ghost`, `step-synth-dusty`,
  `step-synth-probability` and `step-synth-filter`.

### P7 Step synth pattern tools

- **Opens** from Tools in the bar strip. Its accessible name is
  `Pattern tools`.
- **Palette** uses the workspace roles of the theme.
- **Holds** the target steps, immediate transforms and five generators.
  Check Shift, Reverse, Double time and Half time in both grids. Pitched
  notes also have Invert, Legato and Transpose. Generate offers Euclidean,
  Humanize, Variation, Vary expression and Stretch. Generate has Preview, Apply
  and Cancel. Check Tab, Shift+Tab, Esc and an outside click.
- **Edge** excludes the board below the popup (B4.1, B4.3 or B4.4).
- **Code** is in `ui/src/step_synth/transforms_ui.rs` and
  `ui/src/view/boards/step_synth_playback.rs`.
- **Spec** covers the
  [pattern tools](../design/components-step-synth.md#pattern-tools).
  See the guide to
  [transforms](../user-guide/tools-and-files.md#copy-generate-and-transform).
- **Captures** include `step-synth-tools` and `step-synth-drum-tools`.

[kit]: ../design/components-step-synth-controls.md#kit-and-voice-controls
