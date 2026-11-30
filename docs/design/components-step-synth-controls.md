# Step synth: grid, tempo, and actions

The [Step synth board layout](components-step-synth.md#step-synth), bars, and
notes have their own page.

## Pitch grid and scale

The grid shows 25 rows: +12 through -12 semitones around the octave in view.
Row 0 marks the source pitch with a tick at the gutter. It is lime in Studio
and olive in Aero and Vintage. The grid opens on the octave nearest the middle
of the notes. It goes there again after a load or Randomise. The − and + keys
beside the step ruler show the octave between them. Use these keys or Page Up
and Page Down to move the view one octave at a time, within three octaves up
or down. A note outside the rows
marks the top or bottom edge of the grid in coral. Every note stays valid in
the -48 through +48 range.

Scale and Scale root shade the rows outside the scale. They cut a notch in the
corner of a note outside the scale. They never block a pitch. The pattern file
saves them. Their lists show all their rows and do not scroll.
Randomise writes a new line in the scale over the length of the pattern.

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
Voice starts with the Preset list (Step synth preset). Its eight presets set
the voice and the effects, and keep the notes, the length, Swing, and Gate.
These dials have value wells:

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

## Actions and feedback

In Sample mode, Listen and Save sound need a source. In Synth mode, they need
no WAV. Disabled actions say why. A pattern save keeps its validation.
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
