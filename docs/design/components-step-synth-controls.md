# Step synth: grid, tempo, and actions

The [Step synth board layout](components-step-synth.md#step-synth), bars, and
notes have their own page.

## Pitch grid and scale

The grid shows 25 rows: +12 through -12 semitones around the octave in view.
Row 0 marks the source pitch with a tick at the gutter. It is lime in Studio
and olive in Aero and Vintage. The grid opens on the octave nearest the middle
of the notes. It goes there again after a load or New line. The − and + keys
beside the step ruler show the octave between them. Use these keys or Page Up
and Page Down to move the view one octave at a time, within three octaves up
or down. A note above or below the visible rows marks the top or bottom
edge in coral across its visible steps, including ties. Every note stays valid in
the -48 through +48 range.

Scale and Scale root shade rows outside the scale and mark them with a
circle in the gutter. They cut a notch in the
corner of a note outside the scale. They never block a pitch. The pattern file
saves them. Their lists show all their rows and do not scroll.
The compact Scale field uses short names. The menu and accessible value
keep the full scale name. New line replaces the entire pitched loop in
the scale. With steps selected, choose Replace whole loop or Cancel.
Root A means zero semitones from the source. In Synth, the root list shows
the sounding pitch first and the relative root in parentheses. The gutter and
accessible cell descriptions also give the sounding oscillator pitch.
Pitches below C-1 show the oscillator's lower limit of 8 Hz.

Click a pitch in the gutter to hear that pitch without editing the pattern.
Tab reaches the gutter as one stop. Up and Down move between pitches.
Space or Enter plays the focused pitch. The buttons use the pitch in the
current octave. The action leaves the song transport and pattern undo
history unchanged.

Tab reaches the named controls. It reaches the grid as one stop. In the
grid:

- Arrow keys move a cell cursor.
- Home goes to the first step in view. End goes to the last step in view
  inside the length.
- Ctrl with Left or Right turns the bar page. If no other page exists, it
  does nothing.
- Space or Enter puts or clears the note.

The cursor cell scrolls into view. Every cell stays a named pointer and
assistive target. Show the selected state through accessible names and
states.

## Tempo and voice

BPM is the compact tempo slider over 120, 125, 130, 135, 140, 160, and 180.
Preset stays above Source in all three modes. These dials have value wells:

- Osc 2, 0 to 100 percent of the main oscillator mix,
- Detune, -50 to +50 cents relative to the first oscillator,
- Swing, 50 to 75 percent,
- Gate, 5 to 100 percent,
- Accent, 0 to 12 dB,
- Slide time, 1 to 1000 ms,
- Amp decay, Off or 15 to 2000 ms,
- Filter env, -100 to +100 percent,
- Env decay, 20 to 2000 ms.

Gate sets how much of its last step a note sounds. A note that slides into the
next note ignores the gate. Loop source, in Source, repeats the audio while a
note sounds in Sample mode. Keep the tooltips that explain retriggers,
duration, repetition of the whole file, and slides.

The choice keys Notes and Effects, at the left of the top row, switch between
the grid and the shared six-bay hardware effects rack (`Filter`, `Modulation`,
`Echo`, `Robotize`, `Reverb`, and `Distortion / output`) with `Filter Curve`
and `Drive Curve` scopes. Their accessible names are Notes pane and Effects
pane. The selected key has an accent tint and edge. It reports its toggled
state.

## Presets

The Step synth preset list has 15 choices. The selection sets the source
mode and the effects. It preserves the pitched notes, sample path, tempo,
length, swing, gate, scale, root and probability seed. The list shows
Custom when the sound settings do not match a preset.

- Clean Sample, Dub Chord Stab and Industrial Crush use Sample.
- 303 Acid Saw, 303 Hollow Square, Sub Punch Bass, Detuned Chorus Lead
  and Pluck Percussion use one main oscillator. Dual Acid Squelch and
  Wide Detune Rave also use Osc 2.
- Tin Electro, Thunder Sub Boom, Twin Engine Techno, Ghost Crushed Kit and
  Dusty Perc Groove select a kit and set its bus and effects.

A drum preset adds a starter groove only to a blank grid. Any saved step
edit, fixed voice cycle or kit cutoff change prevents the fill. This
includes hidden steps. A change of kit carries over matching rows and
reports unmapped hits. Applying a preset for the same kit keeps individual
voice settings and sample layers. Undo restores the previous pattern.

## Kit and voice controls

The kit list shows Tin Soldier, Soft Thunder, Twin Engine, Gray Ghost and
Dusty Mosaic. Kit Bus sets the output level and the controls for that kit.
On the two digital kits, Lo-Fi enables the Bits and Rate dials. Turning it
off preserves both values and disables both dials and their value wells.

Selected Voice shows the name, level, pan, tuning, decay, distortion and
cycle. Tin Soldier adds Snap, Soft Thunder adds Punch and Dusty Mosaic adds
Noise. Twin Engine adds Blend, Start and Attack. Voice sample opens a WAV
or PXD for that voice. Find start locates the first hit. Clear sample
restores the built-in layer and resets Start. The pattern keeps the file
path. It does not embed the sample.

## Actions and feedback

In Sample mode, Listen and Save sound need a source. Synth and the built-in
drum kits need no WAV. Disabled actions say why. A pattern save keeps its
validation.
Processing is synchronous. Save sound writes a WAV in Step synth at the BPM of
the draft. It keeps the source selection and saves the pattern next to the WAV
as `Name.pattern.json`. A pattern load adopts the saved source path and keeps
the viewed bar. If that source file is missing, the board uses the palette
sound and shows a warning. If a loaded tempo is not one of the choices, it
moves to the nearest one. The status line says so.

If a pattern peaks over full scale, for example from Accent and filter drive,
the whole pattern plays and saves reduced to full scale. Listen and Save
sound then say by how many dB. The render does not clip.

The status bar reports source guidance, preview, file choice, cancellation,
errors, and save confirmation. At rest, while the board shows, it gives the
board's hint. The hint says how to place notes or how to leave the Effects pane.
In Sample mode, if no source is available or its audio is missing, the hint
says how to choose a source. A change of the palette source removes the
message of the old source from the status bar, even if the board is hidden.
Unrelated application notices stay visible. An explicit file keeps its own
message. The full feedback stays in a tooltip and a polite accessible live
region. Errors include an Error label. Missing palette audio offers Import
details in the board's top row. Help explains the source, grid, bars, tempo,
effects, and file workflow. If the lower panel folds, or another board shows,
the draft and the source selection stay.
