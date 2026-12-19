# Agent control: Step synth, arrangement, and Track EQ

## Step synth board

In the Editor, use `click target="Step synth"` to open the lower board.
While it shows, `state.windows` includes `Step synth`. Use
`window="Step synth"` for `ui`, `click`, and `set`, including the toolbar
and Pattern tools. Select `Notes pane` to show the grid. Use
`ui all=true window="Step synth"` to check names and disabled controls.

Read `state.step_synth` before an edit. Steps, bars, and voices count from 1.

- `shown`, `effects_shown`, and `tools_open` give the state of the board,
  Effects pane, and Pattern tools.
- `source_mode` is always `sample`, `synth`, or `drums`. To switch, click
  `Source mode Sample`, `Source mode Synth`, or `Source mode Drums`.
- `preset` gives the matching preset name or `null` for Custom. Set
  `Step synth preset` by name, for example `Dual Acid Squelch` or
  `Ghost Crushed Kit`. A drum preset can add a starter rhythm to an empty
  drum grid when all voices follow the pattern length. Setting the current
  name again has no effect. To reapply it after Clear, click the list and
  then click the preset name in the menu.
- `pattern` gives the full draft in the saved format. It keeps both grids
  across source changes. The file omits some defaults, including Sample mode.
- `view_bar` gives the selected bar. `selection` gives the first and last
  selected steps, inclusive, or `null`. Drag on the `Step ruler` to select
  steps. Click the ruler with `pointer=true` to clear the selection.

Set `Length` from 1 to 64 steps and `Swing` from 50 to 75 percent.
Click `Extend to 32`, for example, to include bar 2 without copying notes.
Use `Go to selected steps` to return to the start of a selection and
`Clear step selection` to deselect without changing the pattern.
`Step synth BPM` accepts 120, 125, 130, 135, 140, 160, or 180.
Use `View bar 1` through `View bar 4` to reach other steps.

### Pitched notes

In Sample and Synth, `notes` lists the stored notes. Each entry gives
`step`, duration in `steps`, `pitch` in semitones, `note` name, `velocity`,
`accent`, and `slide`. The names go from A at the source pitch to G#.
`root_name` gives the relative scale root. In Synth, the `Scale root` menu
shows the sounding pitch and relative root together, for example `C2 (A)`.
Read the description of a cell such as
`Step 16, -12 semitones` with `ui all=true contains="Step 16"` to check
the relative note and scale membership. Synth also gives the sounding pitch.

`Octave down` and `Octave up` move the grid. At `octave` from -3 to +3,
the 25 rows span 12 semitones on each side of `12 * octave`. In Synth,
`Synth octave down` and `Synth octave up` shift the sound from -2 to +2
octaves. Click `Oscillator Saw`, `Oscillator Square`, or `Oscillator Triangle`.
Set `Sub` and `Osc 2` from 0 to 100 percent and `Detune` from -50 to +50
cents. In Sample, `Start` takes 0 to 2000 ms, limited by the source length.

Both pitched modes have the following controls.

| Control | Range |
| --- | --- |
| Gate | 5 to 100 percent |
| Accent | 0 to 12 dB |
| Slide time | 1 to 1000 ms |
| Amp decay | 0 for Off or 15 to 2000 ms |
| Filter env | -100 to +100 percent |
| Env decay | 20 to 2000 ms |

### Drum kits and triggers

In Drums, `notes` is empty. The `drums` object gives the `kit`, selected
`voice` number, and `voice_name`. In Sample and Synth, `drums` is `null`.

`drums.rows` follows the order of `pattern.drums.voices`. Each row gives
its `name`, effective `cycle_length`, and `triggers`. These positions include
all stored hits from step 1 to 64, even on muted rows or at zero probability.
Positions past the cycle stay in storage. Repeats do not add entries.
For example, step 8 of a fixed seven-step cycle edits step 1. If
`pattern.drums.voices` omits a voice's `cycle_length`, it follows `Length`.

Set `Drum kit` to `Tin Soldier`, `Soft Thunder`, `Twin Engine`, `Gray Ghost`,
or `Dusty Mosaic`. A kit change keeps the hits and cycles of matching
voices. Check the status for unmapped hits. Use `Undo pattern edit` to
restore the old kit.

Click `Select Snare` to edit the snare. Set `Snare mute`, `Snare solo`, or
`Snare, step 1` to `true` or `false`. A click on a cell toggles the hit
and selects its voice. Use the row name in place of `Snare` for other
voices. Set `Cycle length` from 1 to 64 steps or turn on `Follow length`.
Set `Tune` from -24 to +24 semitones and `Pan` from -100 to +100.
`Decay` takes 10 to 2000 ms for Tin Soldier or 10 to 3000 ms for other kits.
`Voice level`, `Distortion`, and `Kit level` take 0 to 100 percent.
The pattern stores decay in seconds and levels from 0 to 1.

The other dials depend on the kit. Each takes 0 to 100 percent.

| Kit | Voice controls | Kit controls |
| --- | --- | --- |
| Tin Soldier | Snap | Tone, Drive |
| Soft Thunder | Punch | Tone, Compression |
| Twin Engine | Blend, Start, Attack | Filter |
| Gray Ghost | None | Compression, Bits, Rate |
| Dusty Mosaic | Noise | Filter, Bits, Rate |

Turn on `Lo-Fi` to edit `Bits` and `Rate`. In Twin Engine, use
`Voice sample…` to choose a WAV or PXD file, `Find start` to locate the
first hit, and `Clear sample` to restore the built-in layer.

### Value lanes

Set `Value lane` by name. Read `value_lane` to check the choice. Set a cell
by its lane and step, for example `Micro-timing, step 1`. Add a note or
hit first, except for `Filter mod`. In Drums, that lane follows the pattern
length and affects the entire kit. The other lanes edit the selected voice.

| Value lane | Range | Meaning |
| --- | --- | --- |
| Velocity | 1 to 100 | Level in percent |
| Probability | 0 to 100 | Chance in percent for the group of hits |
| Micro-timing | -50 to +50 | Percent of a straight sixteenth after swing |
| Flam | 0 to 3 | Extra hits close to the main hit |
| Roll | 0 to 7 | Extra hits, so 1 gives two hits |
| Filter mod | -100 to +100 | Cutoff change from -3 to +3 octaves |

With Probability selected, click `Reseed` to change which hits play.
Set `Accent, step 1` and, for pitched notes, `Slide, step 1` as checkboxes.
`mixed_lanes` lists all lanes with different values in the selection,
including hidden lanes. The description of a visible mixed lane starts
with `Mixed`. A numeric edit shifts the selected values together.

### Pattern tools

The bar strip actions `New line` and `New groove` replace the whole pitched
loop or every drum voice's active cycle. With a selection, click
`Replace whole loop` or `Replace all voices` to confirm. Use `Cancel` to
keep the draft and selection.

Click `Pattern tools` to edit the selection or the active loop. In Drums,
the tools affect the selected voice. `Shift left`, `Shift right`, `Reverse`,
`Double time`, and `Half time` apply immediately. Pitched notes also have
`Invert`, `Legato`, and `Transpose` with -12, -1, +1, or +12 in the name.

Select a generator and set its controls. Use `Apply pattern` for one edit
or `Cancel pattern tools` to keep the draft. Use `Undo pattern edit` and
`Redo pattern edit` for the board history.

| Generator | Control | Range |
| --- | --- | --- |
| Euclidean | `Euclidean steps` | 1 to the target length |
| Euclidean | `Euclidean pulses` | 0 to Steps |
| Euclidean | `Euclidean rotation` | 0 to Steps minus 1 |
| Humanize | `Humanize timing`, `Humanize velocity` | 0 to 100 percent |
| Variation | `Variation similarity` | 0 to 100 percent |
| Vary expression | `Expression strength` | 0 to 100 percent |
| Stretch pattern | `Stretch length` | 1 to 64 steps within the target |

With a selection, Stretch cannot exceed its span. Without a selection,
it can change the loop length or the selected voice cycle.

The following input for `agent -` edits a fresh draft on the first bar.
It moves the snare hit early and closes the tools without applying a
generator. It plays no audio. `Preview pattern`, `Listen`, and audition
buttons such as `Audition Snare` and `Audition +1 semitone` play sound.

~~~text
click target="Source mode Drums" window="Step synth"
set target="Drum kit" value="Dusty Mosaic" window="Step synth"
click target="Snare, step 1" window="Step synth"
set target="Value lane" value="Micro-timing" window="Step synth"
set target="Micro-timing, step 1" value=-11 window="Step synth"
click target="Pattern tools" window="Step synth"
click target="Vary expression" window="Step synth"
click target="Cancel pattern tools" window="Step synth"
state
~~~

## Arrangement edits

The arrangement lanes are one painted surface. These requests edit them
without positions: `place`, `move_clips`, `delete_clips`, `select`, `seek`,
`set_loop`, `set_sections`, `set_lane_groups`, `auto_group_lanes`, `automate`,
and `clip`. These edits use the same history as manual edits.

`set_sections` replaces the named sections of the song. Each section has its
first `bar` (or `tick`) and its `name`. `state` lists them under
`song.sections`.

`set_lane_groups` replaces the song's role-based lane groups (`name`, `role`,
1-based `tracks`, and optional `gain` or `gain_db`, `muted`, `solo`, and
`collapsed`). Each replacement is one undo step. `auto_group_lanes` groups
ungrouped tracks that share a sample role. `state` exposes them under
`song.lane_groups` and each track's `group`.

`clip` sets the gain, trim, length, fades, pitch, and `reverse=true|false` of
one clip. `state` gives the `reverse` of each clip.

### Track automation

`automate track=N lane=LANE points=[[BAR,VALUE],...]` replaces one automation
lane. `points=[]` clears it. The lanes are these:

- `volume`: -60 (silence) to 6 dB over the fader.
- `send1` to `send4`: 0 to 1. The lane replaces the send knob.
- `filter`: -1 low-pass to 1 high-pass, open at 0.
- `pan`: -1 hard left to 1 hard right, 0 center.
- `repeat`: 0 off, or 4, 8, 16, 32, or 64 for 1/4 to 1/64 repeats.
- `repeatgate`: 5 to 100, the percent of each repeat that sounds.
- `pitch`: -4800 to 2400 cents of playback speed.
- `compression`: 0 to 100, the percent of the track's compressor in the mix.

The repeat lane steps. It is off before its first point, and holds each value
until the next point. Thus `points=[[5,8],[5.25,16],[5.375,32],[5.5,0]]` rolls
from 1/8 through 1/32 on the slice that starts at bar 5.

The repeat gate also steps, and is 100 before its first point. Each repeat
takes the value at its start. Thus
`automate track=2 lane=repeatgate points=[[5,25],[5.5,100]]` makes the repeats
from bar 5 short plucks.

The pitch lane works as varispeed on a tape. Pitch and speed move together,
and add to the pitch of each clip. The lane is 0 before its first point and
moves in straight lines. Thus
`automate track=3 lane=pitch points=[[8.5,0],[9,-4800],[9.0625,0]]` is a tape
stop over the second half of bar 8.

The compression lane holds its first and last values outside its points and
moves in straight lines between points. An empty lane gives full compression.
Its values apply while the track compressor is on.

`state` lists the lanes of each track that have points under its `automation`.
The gate shows as `repeatGate`. A send or pan lane there replaces the knob in
`sends` or `pan`.

### Bus automation

`automate bus=N lane=return points=[[BAR,VALUE],...]` replaces the return lane
of FX bus N. The values go from 0 to 2: 1 is the full return, and 2 is
approximately +6 dB. While the lane has points, it replaces the Return knob of
the bus. `points=[]` clears it. `state` lists the four buses under
`song.fx_buses`, each with `bus`, `effect`, `powered`, `return_level`, and
`return_automation`.

## Track EQ window

The channel EQ, drive, compressor, stereo, filter, and ducker controls are in
the track's channel strip. To open it, click `Track N EQ` in the Mixer, or
`Inspector track EQ` for the selected track. The `Track N EQ previous track` and
`Track N EQ next track` buttons change the track shown.
Set an editable value by name:

1. `set target="Track 1 drive power" value=true`.
2. `set target="Track 1 drive amount" value=18`.
3. Set `drive character`, `drive mix`, `drive focus` (Hz), and `drive output`
   (dB) in the same way.

Use `click` for slope choices such as `Track 1 EQ cut slope 24 dB` and
`Track 1 filter 24 dB`. Use `set` for `Track 1 compressor sidechain HPF`,
`Track 1 mono below`, and `Track 1 filter resonance`. The two gain-reduction
meters have the names `Track N compressor gain reduction` and
`Track N ducker gain reduction`.

`state` lists `eq_on`, `eq_cut_slope`, `drive`, `compressor_on`,
`compressor_sc_hpf_hz`, `width`, `mono_below_hz`, `filter_resonance`, and
`filter_slope` for each track.
