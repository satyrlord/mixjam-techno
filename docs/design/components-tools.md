# Components: sound tools and Album Review

## Contents

[Step synth](components-step-synth.md#step-synth) has its own page.

## Time Stretcher

`src/ui/stretch.rs` supplies the `640x308` two-bay body (`Original BPM` and
`Target BPM`) inside the common shell, with a live `Speed X.XXx | N% longer`
readout and a green `Saved` indicator. In Studio, the shell paints a coated
hardware panel with a vertical groove between the two bays, a stepped tempo
slider, Value font wells, and a recessed lime `Saved` LED. In Aero and Vintage,
the bays use procedural frames, and the readout is a flat recessed strip.

The source picker is in `src/ui/source_picker.rs`, and Sample editor uses the
same picker. It has search, bounded long names, full-name tooltips, and a
virtualized list. Each opening starts with an empty search that has focus.

Original BPM is the detected tempo of the source. It is a number field from
`src/ui/tool_fields.rs` that accepts 30-300, with `+` and `−` steppers. A
step is 1 BPM, or 10 BPM with Shift. The bay shows `Detected N BPM`. When
Original BPM is different from the detected tempo, `Use detected` shows and
restores it. Original BPM does not take the mouse wheel. Target is the labeled
tempo slider over 120, 125, 130, 135, 140, 160, and 180. A double-click on
Target resets it to 140. Both tempo controls are disabled until a source is
selected. Hover alone never changes a value.

Listen and Save need available audio. Processing uses the application worker
and disables duplicate requests. Listen becomes Stop listening while the
preview of this tool plays. Processing and preview indication must not look
like a save indication. If you cancel a save or the save fails, the tool never
reports success. After a save, the tool keeps the selected source and both tempo
drafts. It names the saved file and category in the window, and the
application status keeps the full path.

Feedback shows progress, errors, save confirmation, or the source and tempo
values of the current audition. Draft changes stay separate from the running
preview. Idle guidance notes approximate pitch and prompts the user to listen
before saving when unheard. Equal tempos state that there is no tempo change.
Errors start with Cannot and have an explicit error indication. The full
feedback stays available in a tooltip and a polite
accessible live region. Missing audio offers Import details. Help explains the
ranges, input, reset, processing, preview, and audible limits.

Esc first closes a popup, leaves exact entry, or goes to a higher window. If
none of these applies, Esc closes the topmost tool. Collapse keeps the source,
tempos, and feedback. The body sends actions through `src/ui/tools.rs`. It
does not process audio or write files.

## Effect Studio

`src/ui/effects.rs` supplies the `880x522` tool body, preset selector (`Effect
preset`), tail controls (`Trim`, `Wrap`, `Ring`), and status line inside the
common shell. It shares the six-bay hardware rack, `Filter Curve`, and `Drive
Curve` scopes in `src/ui/effects_rack.rs` with Step synth. In Studio, the shell
paints a coated hardware panel with grooves between the bays, shared Value font
readout strips under spun knobs sized by importance, one scope display with
lime and amber traces, frosted backlit keys, and a flat preset menu.

| Section | Controls |
| --- | --- |
| Filter | Switch, LP12/LP24/BP12/HP12, Cutoff, Resonance, Overdrive, Wet |
| Modulation | Switch, Chorus or Phaser, Rate, Depth, Regen, Wet |
| Echo | Switch, Ping-pong, Beats, Feedback, Tone, Wet |
| Robotize | Switch, Ring or Shift, Color, Wet |
| Reverb | Switch, Room/Hall/Plate, Decay, Damp, Wet |
| Distortion / output | Warm/Acid/Fuzz/Crush, Dirty, Noise, Volume |

Use the same control geometry and interaction as the other windows. Keep dial
marks, values, and labels in separate regions with measured clearance.
The Echo dial marked `Beats` has the accessible name `Delay (beats)`.

An optional section pairs a named switch with a visible state. A disabled
section dims its controls and keeps its settings. Reset restores the default
draft. Cutoff, Modulation rate, and Color use a logarithmic scale. The source
label truncates and keeps its full tooltip and accessible value.

Listen and Save sound need selected, available audio. Missing audio offers
Import details. Processing and preview use synchronous application calls. The
window has no worker and no Stop listening, as Time Stretcher has. Save sound
writes a WAV to Effect at the source BPM and selects it. Local feedback
reports preview, reset, file choice, cancellation, errors, and save
confirmation. Keep the full feedback in a tooltip and a polite accessible live
region, with explicit error text. Help and collapse keep the full draft. The
presentation makes no claim of DSP equivalence.

## Sample Editor

`src/ui/sample_editor.rs` supplies a `640x398` layout inside the common shell:
the shared source picker, a `Trim range` bay, a `Pitch & speed` bay with a
live `Speed X.XXx` readout, actions, and feedback. The trim bay title row shows
the source metadata (`duration · sample rate`). In Studio, the shell paints a
coated hardware panel with a horizontal groove between the two bays, Value
font displays, frosted action and stepper keys, and a hardware pitch slider.

The trim editor is in `src/ui/sample_editor/trim.rs`. It shows the whole
source as a waveform in a scope well. The kept range is lit in the accent, and
the rest is dim. Each end has a sharp handle with tabs that point into the
range. Drag a handle to move that end. Drag in another location to select a
new range. The press position selects the handle or anchors the new range,
even when the first drag movement is fast. A range always keeps at least one
frame. While the peaks load, the well shows `Reading waveform…`.

Start time and End time are number fields in seconds, with the exact frame
under each. Start is the first frame that is kept, counted from zero. End is
the first frame that is left out. A typed time goes to the nearest frame. The
steppers change 1 ms, or 10 ms with Shift. Pitch stays from -24 to +24
semitones. Its buttons change 0.1 semitone, or one semitone with Shift. The
slider and the field share the same draft. Explain exact entry, the limits,
and how pitch changes speed and duration.

While the editor is collapsed, selections in the background do not reset the
trim draft. When the editor expands, a different active source or catalog
revision resets the range, as the reset policy sets. While the editor is open,
a source change resets the range to the actual frames of the source.

Listen edit and Save edited sound use the shared secondary and primary
buttons. The Listen edit key shows `Listen`. If the source is absent or
missing, the trim range is not valid, or the pitch is not valid, these buttons
are disabled. A disabled button gives an explicit reason. Feedback shows the
output duration after pitch, or the reason that editing is not available. Keep
the full status in its tooltip and a polite accessible live region. Missing
audio offers Import details. Esc first leaves exact entry, a popup, or a higher
window. If none of these applies, Esc closes the topmost editor.

The application owns the session trim, resampling, preview, WAV save,
registration in Wave, and source-BPM behavior, and runs them synchronously. A
save does not change the source. Collapse keeps the edits and does no
processing.

## Album Review

Album Review is a Utility window. The grid view starts with the search field,
the sort combo, and the "visible / total albums" count. Artist and genre
filters are Secondary buttons that become Primary while they are active. If a
genre has no album with the current selection, its button is disabled and says
why. The genre row shows the six most-used tags and "+N more". "+N more"
becomes "Show fewer" when the row is open. Active filters show again as chips
with × before Clear filters.

Cards are 150 by 214 points. A card shows the cover or a painted record
placeholder. It also shows the artist in muted capitals, the title in the
Legend color, and the year and track count.

The album page puts the cover column (220 points) next to the title, the
metadata grid, and the links. Below them are:

- the overview,
- a timeline chart with one row per track, in which sections with the same
  name share a color,
- each track, with its energy shown as text next to a colored label, so that
  color is never the only cue.

The empty states are explicit: No reviews folder, No albums available, and No
results with Clear filters. Covers are review content, and the raster asset
rules do not apply to them. The rules apply to the rail icon.
