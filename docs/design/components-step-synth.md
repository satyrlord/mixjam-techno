# Step synth

Step synth is a board in the lower panel. In Studio, it paints the coated
hardware panel with a vertical groove between settings and grid, spun dials
with Value wells, frosted backlit lime keys, and a recessed black screen around
the flat pitch grid and play strip. In Aero it paints molded plastic, and in
Vintage the outer frame uses a dark rack cabinet around the anodized Olive
settings plate. Its tool rail button chooses the board. If the board already
shows, the button folds the lower panel. `ui/src/step_synth.rs` supplies the
board and the top row of the panel. The board has no status line of its own.
Its messages and its idle hint show in the status bar.

## Board layout

A settings column 232 points wide holds the source, pattern, tempo and
voice controls. Preset stays above the scroll area. Its menu groups the
choices by Sample, Synth and Drums. The settings scroll independently
between Preset and the save keys. Use the 14-point scroll bar to move
past dials without changing their values. A focused dial or list scrolls
into view.

Source starts with three equal keys. Their accessible names are Source
mode Sample, Source mode Synth and Source mode Drums. Switching modes
keeps both grids. In Sample mode, Source holds the source name, the keys
Palette sound and Source file…, the Start dial, Find start, and Loop source. In
Synth mode, Source holds:

- the waveform keys Saw, Sq, and Tri (Oscillator Saw, Oscillator Square, and
  Oscillator Triangle),
- Octave, with Synth octave down and Synth octave up, from -2 to +2,
- the Sub dial, 0 to 100 percent,
- the pitch readout,
- the Osc 2 and Detune dials with their value wells.

In Drums, the kit selector and the kit bus replace the pitched source
controls. The selected voice and its cycle follow the Pattern section.
The [preset list](components-step-synth-controls.md#presets) is available
in all three modes.

Pattern holds:

- the Length row with ×2 and ÷2,
- Load, with the Open rail icon, and Clear.

The fixed footer keeps Save pattern and Save sound visible in both panes.
Save pattern uses the Save rail icon. Save sound is the primary action.

Tempo and Voice put their dials in pairs. Each knob has its name and value well
at its right. Use one noun for each thing. The pattern is the
editable notes, and the sound is the rendered WAV.

The grid column fills the remaining width and keeps the height of the panel.
From the top, it holds the bar strip, the step ruler, the pitch or drum
grid and the value lanes. It shows four bars when each step gets at
least 28 points, or else two bars, or else one. The focused grid cell scrolls
into view.

The bar strip has four groups, with a hairline in each gap:

- Listen,
- the bar buttons,
- Scale, Scale root, New line and Tools,
- at the right end, Copy to N, Fill, and Clear bar.

At 952 points or more, the gaps are 16 points and the keys are full size.
A narrower strip has 12-point gaps. For pitched notes it shows a shorter
Scale list and only the die icon for New line. Drums keeps the full
New groove key and omits the scale controls.

Listen is the board's play key, first in the bar strip. It shows a play
triangle and the word Listen, and becomes a stop square with Stop while the
pattern plays. Its accessible name is Listen or Stop listening. If the strip
is narrower than 620 points, the key shows only its icon. The L key does the
same while the board shows. In the effects pane, Listen sits above the shared
effects rack. A strip of one cell per step beside it lights the step that
plays.

Source names truncate, with full tooltips and accessible values. The choice keys
Palette sound and Source file… pick the source. Their names are their visible
text. Source file… selects a WAV or PXD path. Palette sound returns to the
selected sound or clip. Find start sets Start to the first hit of the source. An
explicit file has priority over missing palette audio. The board reads a new
source to find its first hit and duration. A change to another source sets Start
to the first hit and disables Loop source. This is one undo step, and the
status line says so. A loaded pattern keeps its own Start. The Start dial stops
1 ms before the end of the source.

## Bars and length

The toolbar shows the loop range. For a fixed drum voice, it shows the
cycle and global length. Outside loop marks a cursor beyond the end of
the pitched loop or a drum row that follows Length. Extend to N
sets Length to the end of that bar without copying steps. Fixed drum
cycles stay unchanged. The selection key returns to the first selected
step, including from Effects. Deselect clears only the selection.

The bar buttons choose the viewed bar and bring its page of bars into view:

- The other bars in view keep a faint lime outline (olive in Aero and
  Vintage).
- A bar in the loop keeps a lime mark under its button (olive in Aero and
  Vintage).
- A lime LED (coral dot in Aero and Vintage) marks the bar that Listen plays.

Copy to N copies the viewed bar onto bar N, the next bar. On the last bar, the
key reads Copy bar and is disabled. Fill copies the viewed bar onto the other
three bars. Clear bar clears only the viewed bar. It is disabled if the bar is
already empty. In Drums, the bar commands edit the original steps within
each fixed cycle. They skip repeats and preserve the hidden steps outside
the cycle. Clear resets all 64 steps in each voice and the kit filter lane.

Length, under Pattern, sets the number of steps that the pattern repeats over,
from 1 to 64. To change it, use one of these actions:

- Drag or scroll its well.
- Use ×2 and ÷2.
- Drag the coral end marker on the step ruler.

×2 repeats the loop into the new steps when they are empty. If ×2 or ÷2 cannot
change the length, the key is disabled and its tooltip says why. The steps
after the end keep their contents and show dimmed.

The board keeps its own undo. The undo and redo keys come after Notes and
Effects (Undo pattern edit and Redo pattern edit). If there is nothing to
restore, the key is disabled. Ctrl+Z undoes the last edit of the board. It
works if the pointer is over the board, or the focus is in the board or its
toolbar. An edit is a note, a setting, an effect, the scale, the source, or a
load. Ctrl+Y or Ctrl+Shift+Z redoes it. The status line names the edit, for
example "Undid Clear bar.". If there is nothing to undo, the board says so
and does not undo the song.

## Drum grid

Drums uses the same recessed screen as pitched notes. The grid has six
to nine voice rows. Each row is at least 24 points high. The grid scrolls
vertically when space is short. The gutter has a voice key, M for mute,
S for solo and a play key that auditions one hit. Select the name to bring
the voice controls into view. The preview leaves the pattern unchanged.

- Click a cell to place or remove a hit. Drag to paint across steps.
- Right-click to clear a hit. Shift-click to toggle an accent.
- Use the arrow keys to select a cell. Press Space or Enter to toggle it.
- The fill height shows velocity. A bright upper edge shows an accent.
- A fixed cycle marks its end and dims repeats. An edit of a repeated
  cell also changes the original. Follow length restores the global cycle.

The lanes edit the selected voice, except for Filter mod, which affects
the whole kit. Drums hides the pitch, scale, Slide and Gate controls.
New groove replaces the active cycle of every voice. With steps selected,
choose Replace all voices to confirm or Cancel to keep the selection.
When the kit changes, matching voices keep their hits and cycles. The
status bar reports the number of unmapped hits. Undo restores the kit.

## Notes and lanes

Each bar has sixteen sixteenth steps. A step is a rest, a note, or a tie that
holds the note before it. A note has an accent, a slide, and a velocity. A
note draws as one coral bar across its ties. An accented note has a bright top
edge. A note that slides has a line into the next note.

- Click a cell to put a note there. The new note replaces the note of the
  step.
- Click a note to clear it with its ties.
- Drag the last step of a note sideways to add ties or to make it shorter. The
  ties replace the notes that they cover.
- Shift-click a note to accent it. Alt-click it to make it slide.

The Accent and Slide lanes toggle on click and paint on drag. The Value
lane list below them shows one numeric lane at a time. A dot in the list
marks a lane with values that differ from the defaults. This includes
values outside the loop and the current voice cycle.

- Velocity starts at 100%. The minimum is 1%.
- Probability sets the chance that the attack and its repeats play, from
  0 to 100%. Reseed changes the pattern seed and keeps all percentages.
- Micro-timing moves the attack by up to half a straight step after swing.
  Stems below the line mean earlier. Stems above the line mean later.
- Flam adds one to three short attacks. The display shows F1 through F3.
- Roll sets one to seven extra hits. The display shows the total number
  of hits, R2 through R8. Flam and Roll can both be active.
- Filter mod changes the Filter effect cutoff by up to three octaves.
  Stems show -100 to +100%. It also works on rests and ties. Clearing
  a note preserves this lane. Clear bar and Clear erase it.

Drag along the step ruler to select steps. Drag in a numeric lane to
change the selected values by the same amount. Hold Shift to set them to
one value. A coral dot beside the lane shows a mixed selection. Editing
a repeat changes its source step only once per selection.

The ruler and each value lane are keyboard stops. They share one step cursor.
The ruler reports its current step and selection to assistive technology.
Selected numbers use the theme's legend on its selection fill. The cursor
outline stays visible over selections, notes, ties and the playhead.

- Left and Right move the cursor. Home goes to the first step in view. End
  goes to the last step in view inside the length.
- On the ruler, Shift with Left or Right selects a range. Space or Enter
  selects the current step.
- On Accent and Slide, Space or Enter toggles the flag. Up sets it and Down
  clears it.
- On the numeric lane, Up or Down changes the value by one.

These lane edits also apply to the selected notes.

## Pattern tools

Tools opens a flat popup above the bar strip. It shows the target steps
and keeps the grid visible during a preview.
With no selection, a tool edits the active loop or the selected drum
voice over its cycle. The bar buttons preserve the current selection.

Under Apply now, Shift, Reverse, Double time and Half time apply immediately.
Pitched notes also have Invert, Legato and Transpose by one or twelve semitones
in either direction. Filter modulation stays on the grid.

Under Generate, select a generator and adjust its values.

- Euclidean distributes Pulses across Steps. Rotation delays the cycle.
- Humanize varies timing and velocity without moving notes between cells.
- Variation uses Similarity to control changes to rhythm and expression.
  For notes it also varies pitch in the scale.
- Vary expression uses Strength and preserves the pitches and hit positions.
- Stretch moves events to fit a new length. It stays inside a selection.

Preview plays a temporary copy. Apply commits one named edit if the
result differs. Cancel, Escape or an outside click dismisses the popup.
Tab and Shift+Tab move between its controls. While the popup is open,
other shortcuts wait. Only Ctrl+Z and Ctrl+Y close it and undo or redo. An
edit to the underlying
pattern or a different selection dismisses the tools. A change to a
generator setting stops its preview. Preview plays the new settings.

## Pitch grid and scale

See [pitch grid and scale](components-step-synth-controls.md#pitch-grid-and-scale).

## Tempo and voice

See [tempo and voice](components-step-synth-controls.md#tempo-and-voice).

## Actions and feedback

See [actions and feedback](components-step-synth-controls.md#actions-and-feedback).
