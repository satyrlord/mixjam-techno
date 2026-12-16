# Lower-panel boards

## Contents

These boards have their own pages:

- [Mastering board](mastering-board.md#mastering-board): the Mastering module
  of the lower panel.
- [Step synth board](step-synth-board.md#step-synth-board): the Step synth
  board of the lower panel.

## Mixer

`ui/src/mixer.rs`, with its `ui/src/mixer/` modules, owns the compact strip
presentation of the Mixer in the current theme. The module
`mixer/strips/returns.rs` draws the FX return strips.
The functions `gain_keys` and `gain_semantics` in `mixer/gain.rs` give the
Mixer gain rail and the clip fader the same wheel, key, accessibility, and
double-click behavior.
`mixer/material.rs` selects the strip and fader material. Studio uses coated
panels and machined hardware caps. Aero uses molded plastic. Vintage uses
procedural graphite and ivory materials with a ridged fader cap.

Each strip is 108 logical points wide. Master stays outside the occupied-track
bank, which scrolls horizontally. On each track strip, the EQ button starts the
row of Mute and Solo, above polarity. The Bypass of the Master strip is under
its meter, which `master::strip_meter` draws from the same `Metering` sample
and OVER latch as Mastering. The two buttons show the project state.

`ui/src/eq.rs`, with `ui/src/eq/bays.rs` and `ui/src/eq/scopes.rs`, owns the
Channel Strip window. The frontend keeps the track that the window shows. The
window edits copies of the EQ, Drive, compressor, stereo width, automated
filter, and ducker settings. It sends the changes through
`EditCommand::SetTrack`. The scope row plots three views:

- The channel EQ response, which the Inspector also shows.
- The Drive transfer curve.
- Live gain reduction from the session for the compressor and ducker.

The toolbar of the Mixer holds Export tracks, which asks for a folder through
`ask_path`.

## Mixer controls and materials

Each strip change uses `apply_mixer_changes` in `ui/src/view/boards.rs`.
It edits only the `TrackMix` of that track (level, polarity, pan, switches, and
sends), so views never clone a whole `Track` each frame:

- One changed track goes as `EditCommand::SetTrackMix`. It keeps channel
  processing and automation.
- The master level, or more than one track in a frame, goes as one
  `SetMixer`.
- The buses go as `SetEffects`, and the board goes as `SetMaster`.

Backend rules such as `TrackMix::silence` (Muted, No output, or Solo elsewhere)
and `Track::processing_on` own mute, solo, and channel-processing state (EQ,
drive, compressor, width, `mono_below_hz`, `filter_resonance`, `filter_slope`,
and ducker). The render, lane headers, overview, and strips all read those
rules.

Native controls paint live labels, dB values, rail marks, pan, routing,
polarity, focus, and hover. Gain uses a piecewise dB taper, with 72% of the
travel between -24 and +12 dB. The bottom section maps linear amplitude to
exact silence. Unity is at 0 dB on the gain rail. Studio places the Center key
beside pan. Aero and Vintage place it below the pan midpoint. Polarity has a
separate slashed-circle button. Tooltips and Help describe the controls.

Vintage makes its ivory and graphite tiles at runtime from seeded noise in
`ui/src/grain.rs`, which also makes the brushed grain of the pedals. A tile is
256 by 256 texels and repeats without a seam. The renderer aligns each tile to
the physical pixel nearest to the top left of its strip. It draws one texel on
each physical pixel, with no texture resize. The fader cap is vector
geometry of 24 by 32 physical pixels. The empty bank gives one instruction and
keeps Master available.

## FX returns board

`ui/src/fx.rs` owns the FX returns board. `ui/src/fx/` draws four cards with
effect and preset choices, macro dials, a return level, and switches including
monitoring `Solo` (`bus_solo`, `CardAction::ToggleSolo`, and
`Session::toggle_fx_solo`). The Edit button on a card opens FX deep edit, which
holds the full settings, the scope for Delay, Drive, or Reverb, `Solo`, and
Clear tail. Populated cards also offer Clear tail. The board and the editor
send settings through the session as edits. Clear tail calls the session
separately. The Edit button on a Mixer return strip shows the FX returns board
and scrolls to that bus.

## The lower panel

The `BottomModule` enum of the frontend selects the board of the lower panel:
Mixer, Mastering, FX returns, or Step synth. The four Mix buttons of the tool
rail choose it. Each button shows its board. If that board already shows, the
button folds the lower panel.

`ui/src/view/boards.rs` owns the 28-point top row of the panel. The row holds
the name of the shown board as a heading, a separator, and the controls of that
board:

- Mastering: its preset, Bypass all, status, and help.
- Mixer: Export tracks….
- FX returns: Clear all FX tails.
- Step synth: Notes and Effects, its undo and redo keys, Import details, and
  help. Its messages show in the status bar.

Each board renders only its body below that row. A folded lower panel leaves
no strip.

The selection and the shared panel height are frontend session state. A
switch keeps the resized height. When a board opens, it raises a shorter panel
to its minimum. The minimum is 400 points for Mixer, or the whole board for
Mastering, FX returns, and Step synth. If the window is too short to keep a
150-point lane viewport, boards taller than 370 points can shrink to that
height and scroll.

If the Starting module is Sounds, the Editor opens the Sounds panel and folds
the lower panel. It keeps `BottomModule::Mixer` selected until the panel opens.
If Starting module is Mixer, Mastering, or FX returns, the Editor opens the
lower panel on that board.
