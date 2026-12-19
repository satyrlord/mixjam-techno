# Step synth board

`ui/src/step_synth.rs` and the files in `ui/src/step_synth/` own the Step synth
board, an Olive board in the lower panel. The board holds the source, the bars,
the grid, the effects, and the actions. The settings are in a fixed column at
the left. The grid column fills the remainder of the panel. It shows one, two,
or four bars of sixteen steps. It shows as many bars as keep each step at least
28 points wide. The grid has twenty-five pitch rows around the octave in view.
The octave moves from -3 to +3. Drums replaces those rows with the kit
voices. The Accent lane and one numeric lane show below either grid.
The Slide lane appears only for pitched notes.

The board is an accessible tab panel named Step synth, and agents scope to it.
Its pane switch, undo keys, loop and selection controls, and Import
details are in a named Step synth
toolbar in the top row of the panel. The agent scopes this toolbar with the
board. The board is 512 points high, and the panel gives it its whole height
when the window has the space. Text, grid cells, switches, and input stay
live. The pitch grid, the settings column, and the replacement effects form
have bounded scrolling. The source, the step labels, the actions, and the
feedback stay available. The board uses the same six effect bays and controls
as Effect Studio. Their settings are part of the pattern.

`StepSynthBoard` in `ui/src/view/boards.rs`, which `MixJamApp` holds, owns
these items:

- The draft, the source path, and the viewed bar.
- The effects-view selection.
- The grid view in `step_synth::Editor`, including the octave, selected
  steps, drum voice, numeric lane and pattern tool settings.
- The local feedback.

The pattern saves the scale and root. It omits the grid view.
`ui/src/view/boards/step_synth_host.rs` routes panel actions to `Session`.

The board only draws and reads input. Pattern synthesis, presets, edits, and
board undo history are in `src/synth.rs`, `src/synth/osc.rs`,
`src/synth/render.rs`, `src/synth/presets.rs`, `src/synth/edit.rs`,
`src/synth/transforms.rs` and `src/synth/history.rs`. The board calls them
through `application::pattern`.
Thus a change of look stays in the board files, and `src/synth/edit_tests.rs`
and `src/synth/tests.rs` test pattern edits and synthesis without a window. The
board files are these:

- `step_synth.rs`: the source, actions, and the board's frame.
- `editor.rs`: the grid view, and its link to the undo history.
- `layout.rs`: the board's measures, and the steps that are in view.
- `keys.rs` and `parts.rs`: the keys, dials, wells, and lettering.
- `settings.rs` and `settings/drums.rs` draw the settings column.
- `grid.rs`, `notes.rs` and `drum_grid.rs` share the ruler and step cursor.
- `lanes.rs` uses `src/synth/edit/lanes.rs` for selections and cycle
  mapping. A drag retains the starting levels through temporary clipping.
- `toolbar.rs`, `bar_strip.rs` and `transforms_ui.rs` present the actions.

The UI tests are in `ui/src/tests/step_synth_tests.rs` (shared fixtures),
`ui/src/tests/step_synth_files_tests.rs` and `ui/src/tests/step_synth_tests/`.

In `SourceMode::Sample`, an explicit WAV or PXD path has priority over the
palette or clip selection, missing palette audio included. The board reads a
new source to find its first hit and duration. The board reads an explicit path
that is not a WAV as a stand-alone packed sample file. It decodes this file as
the library decodes its stand-alone packed files. The predictor starts from the
header word. The audio ends at the last complete opcode, also if the header
declares a longer duration.

When the user selects Listen or Save sound, `Session::step_synth_pcm` renders
synchronously. In `SourceMode::Sample`, it reads the chosen source and calls
`synth::render_measured`. Synth and Drums call
`synth::render_standalone_measured` at 44,100 Hz. The frontend
then requests the PCM preview or the WAV save workflow. Save registers the
result in Step synth at the draft BPM and keeps the source selection.
`Session::save_sequence` stages the WAV and the draft at
`synth::pattern_beside` as one batch, with rollback if a replacement fails.
Registration runs after a successful publication. The save choice, the
cancellation, a failure, and a success update the main status line.
`MixJamApp::step_synth_say` also stores the message and its palette source in
`StepSynthFeedback`. A change of palette source clears that message, also if
the board is hidden. An unrelated application notice stays visible, and an
explicit file keeps its own feedback. For missing palette audio, the board
offers Import details.

`synth::render_measured` and `synth::render_standalone_measured` return the
stereo render and the gain reduction in dB. `effects::process_synth_voiced`
runs the pattern effects with per-frame cutoff octaves (`FilterMod`) and
resonance boost from the two-pass filter and accent envelope with wrap preroll.
If the peak is over full scale, it scales the render to full scale. Robotize
fits whole carrier cycles into the loop below 45% of the sample rate. Listen
and Save sound name the dB in their message.

`MixJamApp::step_synth_adopt_source` runs only in Sample. It watches the
source key, which identifies the file path or palette sound. The board
keeps the first source after the start or a load as it is. A later change sets
Start to the first hit of the new source and disables Loop source, as one undo
step. It also gives the source length, which limits the Start dial.

Pattern save and load use `Session::save_pattern` and
`Session::load_pattern_snapped`, which also gives the BPM of the file. A load
moves that BPM to the nearest supported tempo, and the message says so. A
load replaces the four-bar draft and its source path. In Sample mode a
missing file falls back to the palette sound with a message. The other
modes keep the dormant sample path. A switch back to Sample mode applies
the same fallback, in the same undo step as the mode change. Load keeps the
viewed bar, clears the selection and maps the selected drum voice by name.
Undo can restore the
old pattern before the next frame. Clear bar affects only the viewed bar.

`pattern::PatternHistory`, which `step_synth::Editor` holds, keeps the board's
undo history. Each gesture, bar action, New line or New groove that changes the
notes or the length is one step. Each step has a name for the status line, such
as "Undid Clear bar.". The undo and redo keys of the toolbar return
`step_synth::Action::Undo` and `Action::Redo`. A load and New line change the
notes from outside the grid. After such a change, the next frame moves the grid
to the octave nearest the middle of the notes and scrolls to it.
For edits that automatically center the grid, history also exchanges
transient view data on Undo and Redo. Only the UI interprets this data
as an octave and a vertical scroll offset. Scrolling alone adds no edit.
`ui/src/input.rs` sends Ctrl+Z and Ctrl+Y to the board history if the pointer
or the focus is in the board or its toolbar. Elsewhere it sends them to the
song history. Input ownership uses the visible interaction area and the layer,
so a window above the board keeps its own input. The L key runs
`Command::StepSynthListen` while the board shows. While Pattern tools is
open, the popup keeps the keyboard: only Ctrl+Z and Ctrl+Y pass, and they
close the popup before they undo or redo. The 25 visible pitch rows do
not limit the serialized note range of -48 through +48.

`src/synth/schedule.rs` supplies the notes for rendering and display.
`Sample` mode keeps the source channel count before effects. It uses
48-tap Kaiser-sinc resampling through `crate::audio::resample` (`read` and
`read_looped`), with a unity shortcut for integer steps. `Synth` mode renders
`8x` PolyBLEP and PolyBLAMP `Saw`, `Square`, or `Triangle` plus a `-1` octave
`Sub` through `FirDecimator8x`. Osc 2 uses the same waveform and oversampled
path. It has its own phase and a tuning offset of up to 50 cents in either
direction. Both oscillators reset together at the start of each phrase.
At zero mix, the renderer skips the second oscillator.

A pitch audition renders one 350 ms note with the voice and effects.
It ignores the pattern steps. A 3 ms fade at each end follows the effects.
The output mixer has a separate audition voice that uses the preview gain.
A new audition replaces only that voice. Song playback retains its cursor,
loop and processors.

Each note continues through its ties and sounds for the gate fraction of
its last step. Unless a note slides, it ends with a 3 ms fade. A slide
glides pitch and level smoothly. `amp_decay_ms` applies exponential
decay to the phrase. New `.pattern.json` fields have additive defaults.
Accent headroom enters sequence effects before the final clamp. The public
PCM boundaries still need normalized samples.

Swing delays each second sixteenth. The audition marker uses that timing and
the preview revision, so another preview cannot keep an old marker. A pattern
repeats until its length aligns with the bar. Thus a twelve-step pattern renders
48 steps.

The saved `pattern_seed` and the step index give each group of attacks one
repeatable probability decision. The default is 100 percent. A skipped
target breaks a slide. Micro-timing moves the onset by -50 to +50 percent of
a straight sixteenth after swing. The renderer rounds the offset and grid
position separately to whole frames. An onset stays inside the loop.
The gate of a tied note stays on the final tie's grid step.
When notes overlap, the next attack ends the earlier note with its fade.
If two notes start on the same frame, the later grid step wins.

Flam adds up to three softer attacks at 16 ms intervals before a hit. Near
the start it places them after the hit and shortens the interval if needed.
Roll adds up to seven quieter repeats at equal intervals within the step.
For a late roll, the intervals shrink to fit before the next grid line.
The final attack carries ties and any slide. The filter lane follows the
swung grid, including rests and ties. It adds up to three octaves in either
direction to the cutoff envelope. An 8 ms linear ramp starts from the
preceding value, including at the loop boundary. The lane also works with
the envelope at zero. With an active cutoff lane, the filter uses the
lowest cutoff and highest resonance to calculate loop preroll.
The file omits default expression and seed values.

The transform engine works on an inclusive step selection or the active
loop. Reverse moves each note and its ties together. Shift wraps the onset
and clips a hold at the boundary. Double time and Half time keep the loop
length. Stretch changes the length of a whole loop. Inside a selection it
keeps the result within the selected steps. If onsets coincide after a
transform, the lowest note wins. Each new onset ends the previous hold.
A displaced note leaves no ties on a different note beyond the selection.
Filter automation stays on the grid. In Drums the tool targets a single
voice. The generator and Apply use the same pattern seed, selection and
voice. Preview sends a copy through the Listen renderer. It leaves local
history and the original draft intact. Closing the tools stops only a
tool preview that still owns the current transport revision.

## Preset application

`src/synth/presets.rs` holds the 15 presets. Three target Sample, seven
target Synth and five target Drums. The name is derived from the sound
settings. Patterns save those settings and remain editable without a
reference to a preset. Matching a drum preset compares its kit, bus and
effects. Changes to individual voices and hits are independent.

A drum preset checks all 64 stored steps per voice, the kit cutoff lane
and fixed cycles before mapping voices. This prevents a swap from adding
new hits if all the existing triggers lack a destination. On a blank grid
`src/synth/presets/grooves.rs` repeats the starter bar up to Length.
Each preset change is one board history entry.

## Drum rendering

`src/synth/drums/` owns the five kit profiles, the trigger grids, the
voices and the stereo buses. The optional `drums` field has one row of
64 steps per voice, its settings and an optional cycle of 1 to 64 steps.
The pitched steps and their source stay in the pattern. Changing source
keeps both grids. A kit change transfers the steps and cycle of each
matching voice. Hat and Closed hat match. The new kit supplies its sound
settings. Unmapped trigger counts include steps outside the loop.

The renderer finds the least common multiple of 16, Length and each voice
cycle. If this exceeds 256 steps, it uses the shortest whole number of
bar-aligned pattern periods that includes the longest voice. If the
pattern period alone exceeds 256 steps, it rounds the longest cycle,
including Length, up to a whole bar. Each voice plays a full cycle at least
once. For Length 16, a 17-step voice therefore plays in a 32-step WAV.
For example, Length 16 and cycles of 7 and 11 render 16 steps. Length 12
and cycles of 4 and 5 render 240 steps. Mute and Solo keep that period.
Each row advances independently until the WAV loops.

The renderer schedules probability per voice and cycle position. Each
trigger starts its own voice again and releases its choke partners over
4 ms, or 5 ms in Soft Thunder. Muted voices can still trigger a choke.
The renderer runs a full loop to prepare the ringing voices and bus.
Kits with one-shots get one more pass to settle retriggers near the seam.
The renderer records the next loop. The stereo output goes through the six
pattern effects with loop wrap. The drum cutoff lane follows Length.
The Soft Thunder and Gray Ghost compressors apply makeup gain gradually
in a narrow band around the threshold. This avoids a gain step on tails.

Twin Engine combines synthesis and a generated one-shot or user sample
with equal-power gains. Its WAV and PXD layers use the same decoder as
Sample mode. They keep the source channel separation and use the 48-tap
Kaiser-sinc reader for pitch and rate conversion. A missing sample does
not block a voice with Blend at zero. Gray Ghost and Dusty Mosaic keep
the Bits and Rate settings when Lo-Fi is off.

## Pattern compatibility

Patterns saved with Active bar switches and the 1/16 cut still load. The
Active bars come first and set the length, and the other bars follow. Without
the cut, the empty steps after a note become ties. A pattern of that form with
no Active bar is invalid. Because of the end fade, a loaded pattern of that
form does not render the same samples that it rendered when saved. The board
adds no worker.
