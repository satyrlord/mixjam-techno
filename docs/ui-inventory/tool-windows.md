# UI inventory: tool windows

These screens belong to the [UI inventory](../UI-INVENTORY.md). The
[field list](../UI-INVENTORY.md#how-to-use-this-page) explains each entry.

## Sound tool windows

These floating windows make a new sample. They use the shared window shell
(S1). Sample editor and Time Stretcher use the Studio hardware style.

### T1: Sample editor

- **Opens**: Edit in the Sound group of the rail.
- **Palette**: Granite.
- **Holds**: the Source sound picker with its search, the Trim range bay
  (duration and sample rate, the waveform trim editor, and the Start time and
  End time fields), the Pitch & speed bay with its slider and speed readout,
  Listen edit, Save edited sound, and the feedback footer.
- **Edge**: Sample editor help (U5.6), Import details (U6), and the native
  save picker.
- **Code**: `ui/src/sample_editor.rs`. Its actions are in `ui/src/tools.rs`.
- **Spec**: [Sample Editor](../design/components-tools.md#sample-editor),
  [guide](../user-guide/tools-and-files.md#sound-tools-and-recording).
- **Captures**: `edit`, `missing-edit`.

### T2: Time Stretcher

- **Opens**: Stretch in the Sound group of the rail.
- **Palette**: Marine.
- **Holds**: the Source sound picker with its search, the Original BPM bay
  with its number field and Use detected, the Target BPM bay with its stepped
  slider, the speed and length readout, the Saved lamp, Listen or Stop
  listening, Save, and the feedback.
- **Edge**: Time Stretcher help (U5.1), Import details (U6), and the native
  save picker.
- **Code**: `ui/src/stretch.rs`. Its actions are in `ui/src/tools.rs`.
- **Spec**: [Time Stretcher](../design/components-tools.md#time-stretcher).
- **Captures**: `stretch`, `missing-stretch`.

### T3: Effect Studio

- **Opens**: Effects in the Sound group of the rail.
- **Palette**: Red.
- **Holds**: the source bar, the Effect preset selector, the tail modes
  Trim, Wrap, and Ring, the six effect bays with their scopes, Listen, Save
  sound, Reset, and the feedback.
- **Edge**: Effect Studio help (U5.2), Import details (U6), and the bays
  that it shares with B4.2.
- **Code**: `ui/src/effects.rs`, `ui/src/effects_rack.rs`.
- **Spec**: [Effect Studio](../design/components-tools.md#effect-studio).
- **Captures**: `effects`, `effects-expanded`, `missing-effects`.

## Mixing windows

These floating windows edit one track, one pedal, or one bus in full.

### T4: Track N EQ

- **Opens**: EQ on a Mixer track strip, or the EQ curve on the Inspector
  track page. The title names the track, for example "Track 1 EQ".
- **Palette**: Utility.
- **Holds**: the header with the track selector, the state lamps, and the
  EQ reset; the scope row (EQ response, Drive transfer curve, compressor and
  ducker gain reduction); the EQ bay with its bands and cut slope; and the
  Drive, Compressor & Stereo, and Filter & Ducker sections.
- **Edge**: the Mixer strip (B1) and the Inspector track page (M11.2).
- **Code**: `ui/src/eq.rs`, `ui/src/eq/`.
- **Spec**: [Channel Strip window](../design/components-boards.md#channel-strip-window),
  [guide](../user-guide/mixer-processing.md).
- **Captures**: `mixer-eq`.

### T5: Mastering deep edit

The window shows one pedal at a time. Each pedal is a separate screen.

- **Opens**: Edit on a pedal card, a click on the Booster EQ mini-curve, or
  a double-click on a chip of the signal-order strip. Alt+Left and Alt+Right
  step between the pedals.
- **Palette**: Indigo. The window has a fixed size, without resize handles or
  scroll bars.
- **Shared frame**: the signal-order ribbon with a key for each pedal, the
  pedal power, move left and move right, Reset, Bypass all, the Master
  telemetry column with Clear OVER, and Help (`?`), which opens U5.4.
- **Edge**: the pedal card on the board (B2).
- **Code**: `ui/src/master/deep_edit.rs`, `ui/src/master/deep_edit/pedals.rs`.
  `PedalKind::knobs` in `src/master/knobs.rs` lists the dials of each pedal.
- **Spec**: [Mastering deep edit](../design/components-racks.md#mastering-board-and-deep-edit),
  [guide](../user-guide/mixing.md#mastering).

| ID | Pedal | Controls | Scope | Captures |
| --- | --- | --- | --- | --- |
| T5.1 | Booster EQ | Ten band sliders, 60 Hz to 12 kHz | EQ magnitude response | `master-deep-edit-eq` |
| T5.2 | Booster compressor | Drive, Speed, Gain, Key | None | None |
| T5.3 | Booster wide | Spread | None | None |
| T5.4 | Soft clip | Amount, Ceiling | Transfer curve | `master-deep-edit` |
| T5.5 | Tube | Drive, Mix | Transfer curve | None |
| T5.6 | Trim EQ | High pass, Mud, Harsh | EQ magnitude response | `master-deep-edit-trim` |
| T5.7 | Bus compressor | Threshold, Ratio, Attack, Release, SC HPF, Mix, Makeup, Key | Gain-reduction history | `master-deep-edit-comp` |
| T5.8 | Maximizer | Boost | Transfer curve | None |
| T5.9 | Lift EQ | Low, Air | EQ magnitude response | `master-deep-edit-lift` |
| T5.10 | Tape | Drive, Tape speed | Transfer curve | `master-deep-edit-tape` |
| T5.11 | Stereo imaging | Width, Mono below | M/S vectorscope and correlation bar | `master-deep-edit-imaging` |
| T5.12 | Multiband | Low, Mid, High, Key | Low, mid, and high gain reduction | `master-deep-edit-multiband` |
| T5.13 | Limiter | Gain, Ceiling, Key, Style (Transparent, Punchy, Modern) | Gain-reduction history | `master-deep-edit-limiter` |

### T6: FX deep edit

The window shows one bus at a time, with the tabs FX 1 to FX 4. The body
depends on the effect of the bus. Each effect is a separate screen.

- **Opens**: Edit on an FX returns card, or Edit on a Mixer return strip.
- **Palette**: Marine. The window has a fixed size, without resize handles or
  scroll bars.
- **Shared frame**: the bus tabs, the effect keys, the power (Active), Solo,
  and limiter switches, Reset, Clear tail, the return meters, the tail
  status, the folding ducker section, and Help (`?`), which opens U5.5.
- **Edge**: the bus card on the board (B3).
- **Code**: `ui/src/fx/deep_edit.rs`, `ui/src/fx/deep_edit/tabs.rs`,
  `ui/src/fx/deep_edit/bays.rs`.
- **Spec**: [FX deep edit](../design/components-racks.md#fx-returns-board-and-deep-edit),
  [guide](../user-guide/fx-returns.md).

| ID | Effect | Body | Captures |
| --- | --- | --- | --- |
| T6.1 | Emberform Drive | Type, Drive, Level match, Asym, Low cut, High cut, Bits and Rate for Bitcrush | `fx-deep-edit` |
| T6.2 | Echoform Delay | Free and Sync times, Link L/R, the Tap & Decay scope, Mode keys, Smear, Resonance | `fx-deep-edit-delay` |
| T6.3 | Aetherform Reverb | Decay, Bass, Treble, the Decay & Space scope, Early, Shimmer | `fx-deep-edit-reverb` |
| T6.4 | Empty bus | A key for each effect | None |
