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
  - Step synth: Notes, Effects, undo, redo, Import details, and Step synth
    help.
- **Edge**: the board bodies (B1 to B4.2) and the preset list (P6).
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

- **Opens**: Step synth in the rail. Notes in the top row comes back from
  Effects.
- **Palette**: Olive.
- **Holds**: the settings column with Source, Pattern, Tempo, and Voice, the
  bar strip, the pitch grid, the note lanes, and the play strip. The Source
  mode keys change the Source section. Sample mode shows the source name,
  Palette sound, Source file…, Start, Find start, and Loop source. Synth mode
  shows Saw, Sq, Tri, Octave, Sub, and the pitch readout. Check both modes.
- **Edge**: the top row (B0), the board hint in the status bar (M3), and
  Import details (U6).
- **Code**: `ui/src/step_synth.rs`, `ui/src/step_synth/`.
- **Spec**: [Step synth](../design/components-step-synth.md),
  [grid, tempo, and actions](../design/components-step-synth-controls.md),
  [guide](../user-guide/tools-and-files.md#step-synth).
- **Captures**: `step-synth`, `missing-step-synth`.

### B4.2: Step synth: Effects

- **Opens**: Effects in the top row of the Step synth board.
- **Palette**: Olive.
- **Holds**: the six effect bays (Filter, Modulation, Echo, Robotize, Reverb,
  Distortion / output), the Filter Curve and Drive Curve scopes, and the
  play strip beside Listen.
- **Edge**: the settings column, which stays as in B4.1. The bays are shared
  with Effect Studio (T3), so a change in `ui/src/effects_rack.rs` changes
  both screens.
- **Code**: `ui/src/effects_rack.rs`, `ui/src/step_synth/`.
- **Spec**: [Effect Studio](../design/components-tools.md#effect-studio),
  [guide](../user-guide/tools-and-files.md#step-synth).
- **Captures**: `step-synth-effects`.
