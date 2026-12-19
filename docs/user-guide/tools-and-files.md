# Sound tools, Album Review, and saving

## Sound tools and recording

- To add a WAV file to the Wave category, select **Import** and enter its
  source tempo. If the file belongs to another category, its entry there stays
  available.
- **Edit** opens Sample editor. Use it to trim a sound and to change its pitch.
  Pick the sound in the list at the top. On the waveform, drag a handle to
  move the start or the end, or drag in another location to select a new
  range. **Start time** and **End time** show the range in seconds, with the
  exact frame under each. The buttons beside a value change it by 1 ms or 0.1
  semitone. Hold Shift for 10 ms or one semitone. To type an exact value,
  click the value. **Listen** plays the draft. **Save edited sound** writes a
  new WAV file in the Wave category.
- **Stretch** opens Time Stretcher, which fits a sound to a tempo. **Original
  BPM** is the detected tempo. Change it only if the detection is wrong;
  **Use detected** restores it. **Effects**
  opens Effect Studio, which applies six effect bays across eight presets and
  three tail modes (**Trim**, **Wrap**, and **Ring**) to save a new WAV.

### Step synth

Select **Step synth** in the tool rail to open the lower board. Use it to
make a loop of pitched notes or drum hits. One step is a sixteenth note.
Each grid holds four bars of 16 steps. The board keeps both grids when you
switch sources or fold the panel.

#### Make your first beat

1. Select **Drums** under **Source**. Choose **Tin Soldier** under **Kit**.
2. Set **Length** to 16. Click the **Kick** row at steps 1, 5, 9 and 13.
3. Add a **Closed hat** at steps 3, 7, 11 and 15. Shift-click the first
   kick to accent it.
4. Select **Listen** beside the bar buttons or press L. Select **Stop** or
   press L again to stop playback.
5. Select **Save sound** and choose a WAV path. Use the new sound in the
   **Step synth** category to place a clip in the arrangement.

To start with a drum groove, open **Preset** above **Source** on a blank
drum grid. Select **Tin Electro** and press L.

#### Choose a source and preset

- In **Sample**, select a sound in the Sounds panel or a clip in the
  arrangement. Then select **Palette sound**. To use a WAV or PXD file,
  select **Source file…**. A new source sets **Start** to the first hit
  and turns **Loop source** off. Use **Find start** to locate that hit
  again. **Loop source** repeats the audio while a note sounds.
- **Synth** needs no audio file. Choose **Saw**, **Sq** (square) or **Tri**
  (triangle). Set **Octave** from -2 to +2. **Sub** adds a square wave one
  octave lower. Raise **Osc 2** to mix in a second oscillator. **Detune**
  shifts its pitch by up to 50 cents in either direction.
- **Drums** plays a built-in kit. Each row has its own sound and rhythm.

**Preset** groups 15 choices by source. Use the scroll bar beside the
dials to move through settings. The wheel over a dial changes its value.
All presets keep your pitched notes. A pitched preset
sets the source mode, voice and effects. To hear two oscillators, try
**Dual Acid Squelch** or **Wide Detune Rave**.

A drum preset sets the kit, **Kit Bus** and effects. If the kit stays the
same, each voice keeps its settings and sample. The preset adds a groove
only if every voice follows **Length** and the drum grid is blank. A hit,
an edited step value or **Filter mod** anywhere in the 64 steps prevents
this, even outside the loop.

When you change kits with **Kit** or **Preset**, matching voices keep their
steps and cycles. **Hat** matches **Closed hat**. The new kit replaces the
voice settings and sample layers. The status bar counts hits without a
match, including hidden hits. Press Ctrl+Z over the board to restore the
previous kit and its hits.

#### Edit drum voices

Select a voice name to see its **Selected Voice** controls and lanes.
Use **M** to mute and **S** to solo. The play key beside the voice auditions
one hit. Audition leaves the pattern and song playback unchanged.

Click a cell to add or remove a hit. Drag from an empty cell to paint hits
or from a hit to erase them. Right-click a hit to clear it. A taller mark
means higher velocity. A bright upper edge marks an accent.

Set **Level**, **Pan**, **Tune**, **Decay** and **Distortion** per voice.
**Kit Bus** sets the level and sound of the entire kit.

| Kit | Preset | Voice controls | Kit Bus |
| --- | --- | --- | --- |
| Tin Soldier | Tin Electro | Snap | Tone and Drive |
| Soft Thunder | Thunder Sub Boom | Punch | Tone and Compression |
| Twin Engine | Twin Engine Techno | Blend, Start and Attack | Filter |
| Gray Ghost | Ghost Crushed Kit | Standard controls | Compression and Lo-Fi |
| Dusty Mosaic | Dusty Perc Groove | Noise | Filter and Lo-Fi |

In **Twin Engine**, **Blend** goes from synth at 0% to sample at 100%.
Select **Voice sample…** to use a WAV or PXD file. **Start** is a percentage
of the file length. **Find start** sets it to the first hit. **Attack**
fades in both layers. **Clear sample** restores the built-in layer and
resets **Start**. On the two digital kits, **Lo-Fi** enables **Bits** and
**Rate**. Turning it off keeps both values.

Some hits cut off another sound even if you mute the row. The open and
closed hats cut each other off. So do **Kick** and **Sub kick** in Soft
Thunder, and **Conga** and **Bongo** in Dusty Mosaic.

#### Set the loop and voice cycles

Set **Length** from 1 to 64 steps or drag the end marker on the ruler.
**÷2** halves the length. The steps past the end keep their contents.
**×2** doubles the length up to 64 steps. It repeats the loop into empty
new steps. Voices with fixed cycles keep their own length.

**Outside loop** means the step follows **Length** and is past the end.
For example, with 16 steps, select bar 2 and **Extend to 32** to include
the second bar. This keeps the notes you entered and copies nothing.

For a drum rhythm that repeats independently, select a voice and set
**Cycle** from 1 to 64 steps. A dim repeat refers to the original step.
Editing either one changes both. Select **Follow length** to make the
voice follow **Length** again.

**Listen** and **Save sound** use the same loop. Pitched patterns repeat
until the pattern ends on a bar boundary. For example, 12 steps repeat four
times to make 48 steps. A drum loop lasts at most 16 bars (256 steps).
Mute and Solo keep the same loop length.

1. The drum loop ends at the first bar boundary where **Length** and all
   voice cycles finish together.
2. If that takes more than 16 bars, the loop uses the fewest complete
   repeats of **Length** that end on a bar boundary and include at least
   one full cycle of each voice.
3. If **Length** alone takes more than 16 bars to align, the loop uses
   the longest of **Length** and the voice cycles, rounded up to a whole bar.

At **Length** 16, cycles of 3 and 4 give 48 steps. Cycles of 7 and 11 give
16 steps. A 17-step cycle gives 32 steps. All voices restart when the WAV
loops.

#### Play and edit pitched notes

**Sample** and **Synth** share the pitch grid. Click a pitch label to
audition one note. The grid opens near your notes. Row **0** marks the
source pitch. Use **−** and **+** beside the ruler to change the octave in
view. **Scale** and its root shade rows outside the scale. The root list
uses A for the source pitch. In Synth, **C2 (A)** means the sounding pitch
is C2 and the relative root is A. The grid also shows the sounding pitch
on the left. A circle marks a row outside the scale. All pitches stay available.
Coral marks at the top and bottom show notes outside the visible rows.

Click a cell to place a note. Click the note to remove it. Drag the last
step sideways to change its duration. A longer note replaces the notes it
covers. Shift-click a note to accent it. Alt-click to slide to the next
pitch. **Accent** sets the boost in dB. **Slide time** sets the glide in ms.

**Swing** delays every second sixteenth from 50% (straight) to 75%. **Gate**
sets how much of the last step sounds. With swing, notes on the beat can
sound longer than notes off the beat. A note that slides ignores **Gate**.
**Amp decay** fades each phrase. **Filter env** sweeps the active **Filter**
cutoff up or down. Accents increase the sweep. **Env decay** sets its duration.

#### Edit step values

Click or drag on **Accent** or **Slide** under the grid. Drums hides
**Slide**. Open the **Velocity** list to choose a numeric lane. A dot
marks each lane with edits. In Drums, the lanes edit the selected voice
except for **Filter mod**.

- **Velocity** sets the level from 1% to 100%.
- **Probability** sets the chance that an attack and its repeats play,
  from 0% to 100%. The saved pattern repeats the same choices. Select
  **Reseed** to try new choices with the same percentages.
- **Micro-timing** moves the attack after swing by up to half a straight
  step. Negative values play earlier. Positive values play later.
- **Flam** adds one to three softer attacks, shown as F1 to F3.
- **Roll** plays two to eight hits in a step, shown as R2 to R8. The count
  includes the first hit. You can combine **Flam** and **Roll**.
- **Filter mod** moves the **Filter** effect cutoff by up to three octaves
  either way. Turn on **Filter** in **Effects** to hear it. This lane works
  on rests and ties. It affects the whole kit and follows **Length**.
  Removing a note or hit keeps its cutoff value.

Drag across the ruler to select steps. A coral dot means the selected
values differ. Drag in the lane to change them by the same amount.
Shift-drag to set them to one value. Click the ruler to clear the selection.
The selection stays active when you change bars. Select the range in the
toolbar to return to its first step or **Deselect** to clear the range.

#### Copy, generate and transform

The bar buttons select the bar to edit. **Copy to 2** copies bar 1 to bar 2.
Use **Copy to 3** or **Copy to 4** for the next bars. **Fill** copies the
chosen bar to all others. **Clear bar** empties the chosen bar. These
commands skip repeats and hidden steps in fixed voice cycles. **Clear**
under Pattern empties all 64 steps of the active grid, including **Filter
mod**. It keeps the settings.

**New line** replaces the pitched loop in the selected scale. **New groove**
replaces the active cycle of every drum voice. If you have a selection,
confirm **Replace whole loop** or **Replace all voices** to continue.
**Cancel** keeps your selection. With no selection, generation starts
immediately. Ctrl+Z restores the pattern and the previous pitch view.

In **Tools**, check the target at
the top. With no selection, a tool edits the pitched loop or the selected
drum voice over its cycle. The cutoff values stay on their original steps.

Under **Apply now**, **Shift** moves the pattern one step and wraps at
the end. **Reverse** keeps ties with their notes. **Double time** and
**Half time** keep the loop length. Half time drops hits past the end.
Pitched notes also have **Invert**, **Legato** and **Transpose** by one or
twelve semitones. These commands apply immediately.

Under **Generate**, choose a tool and adjust its values.

- **Euclidean** spaces **Pulses** across **Steps**. **Rotation** delays them.
- **Humanize** varies timing and velocity within the steps.
- **Variation** changes rhythm and expression. It can change notes within
  the scale. Raise **Similarity** to keep more of the original.
- **Vary expression** uses **Strength**. The hits stay in their
  cells and the pitches stay the same.
- **Stretch** fits events to a new loop or voice length. For a selection,
  the result stays within the selected steps.

Select **Preview** to hear a temporary copy. A change to a generator
setting stops the preview. Select **Preview** again to hear the change.
Select **Apply** to commit the result as one edit. **Cancel**, Esc or a
click outside the popup stops the preview and leaves the draft unchanged.

#### Effects, saving and reopening

**Effects** shows **Filter**, **Modulation**, **Echo**, **Robotize**,
**Reverb** and **Distortion / output**. The strip beside **Listen** lights
the playing step. Echo and filter tails wrap to the start of the loop.
**Beats** sets the echo delay from 1/16 to 2 beats. Shorter delays in older
files open at 1/16 beat. **Cutoff** and **Color** show Hz. Select **Notes**
to return to the grid.

If the peak exceeds full scale, **Listen** and **Save sound** reduce the
level of the whole pattern. The status bar shows the reduction in dB.

- **Save sound** adds the WAV to Step synth at the pattern tempo. It writes
  `Name.pattern.json` beside the WAV. The arrangement reads this file to
  show notes or drum hits on a clip. If the pattern save fails, the
  application reports the error and keeps the existing files.
- **Save pattern** writes only the editable JSON file. It keeps both
  grids, settings, effects and source paths. Keep the source files with your
  work. The pattern does not contain the audio.
- **Load** opens a pattern and keeps the bar in view. If a Sample source
  is missing, the board uses the palette sound and reports the change. It
  does the same when you switch back to Sample after the file went missing. For
  a missing Twin Engine layer, select **Voice sample…** to replace it or
  **Clear sample** to restore the built-in layer. **Blend** at 0% uses only
  the synth.
- On load, the board uses the nearest available tempo and reports any
  change. The choices are 120, 125, 130, 135, 140, 160 and 180 BPM.

#### Keyboard and undo

| Action | Keys |
| --- | --- |
| Move between controls, including those in Tools | Tab or Shift+Tab |
| Move in either grid | Arrow keys |
| Place or clear a note or hit | Space or Enter |
| Choose a pitch on the pitch labels | Up or Down |
| Audition a pitch or a drum play key | Space or Enter |
| Go to the first or last active step in view | Home or End |
| Change the bar page in the grid | Ctrl+Left or Ctrl+Right |
| Change the octave in the pitch grid | Page Up or Page Down |
| Move the step cursor on the ruler or a lane | Left or Right |
| Select a step on the ruler | Space or Enter |
| Extend a selection on the ruler | Shift+Left or Shift+Right |
| Toggle Accent or Slide on its lane | Space or Enter |
| Set or clear Accent or Slide, or adjust a value | Up or Down |
| Start or stop Listen | L |

With the pointer or focus on the board or its toolbar, Ctrl+Z undoes a
pattern edit, including a load. Ctrl+Y or Ctrl+Shift+Z redoes it. The undo
and redo keys after **Notes** and **Effects** do the same. The status bar
names the edit. Elsewhere these shortcuts act on the song.

### Recording

1. Select a recording track.
2. Press Record. The recording starts after an eight-beat count-in.
3. Stop the recording.
4. Save the take as a WAV file.

If the recording buffer fills, recording stops. You can save the audio recorded
before it stopped.

## Album Review

Album Review is a library of deep-listening analyses of albums. Each album has
its metadata and an overview. Each track has its energy, its tags, its part in
the album, and a timeline of events with timestamps. Reviews of your own albums
and songs use the same form. Thus you can compare your work with the reference
albums. To open Album Review, select **Review**, the record and tonearm in the
tool rail.

### The grid of albums

The grid shows one card for each album.

- The search finds titles, artists, and genre tags, and it ignores accents:
  "oxygene" finds "Oxygène".
- The artist filters show the albums of each selected artist.
- The genre filters show the albums that have all the selected tags. The
  application disables a tag that leaves no album. The genre row shows the six
  most used tags. "+N more" shows the other tags.
- Active filters show as chips. **Clear filters** removes them and the search.
- You can sort by year, artist, title, or track count. The count shows
  "visible / total albums".

### The page of an album

To open the page of an album, select its card. The page shows the metadata,
the overview, and the listening links. It also shows a timeline chart with one
row for each track, and the events of each track. To go to a track, select its
timeline row. When you open an album or return to the grid, the view starts at
the top.

### Cover art and the reviews folder

- Review files contain links to cover art. **Display cover art** downloads the
  cover of the album from its source. The application keeps the cover in the
  cover cache of the data folder, up to 256 MB. When the cache is full, the
  covers that you viewed least recently go first. If the application
  cannot download a cover, the placeholder stays and shows the reason.
- **Clear cover cache** removes the downloaded covers after all covers
  load.
- **Reload reviews** reads the folder again after its files change. It also
  finds a missing folder after you restore it.
- **Credits and rights** names the sources.

The reviews are JSON files in `assets/album-review/` beside the application.
Without that folder, the window shows **No reviews folder**. Agents add and
change reviews through [agent control](../AGENT-CONTROL.md). The
[writing guide](../ALBUM-REVIEW-WRITING.md) gives the content rules. The
[research shortlist](../ALBUM-REVIEW-RESEARCH.md) lists the albums to review
next.

## Save and export

Save songs as `.mixjam` files. Export writes stereo PCM16 WAV at 44.1 kHz.

A song can use native samples of one product that are on different volumes.
Then the save keeps copies of these WAV files together in the data folder of
the application. The song keeps its native sample identities. These copies
are the source audio of the saved song. Later saves use the copies again if
they did not change.

A `.mixjam` song is a JSON document that links to WAV files.
[SONG-FORMAT.md](../SONG-FORMAT.md) gives the current format version and
describes how earlier versions open.

A song finds a WAV file again by the end of its path: the file name and the
folders just above it. This works when the file moved in a library folder or to
a different library folder. If you move a library folder, add its new location
before you open the song.

To open a song without **Open**, drag its file from Explorer onto the window.
The song opens as if you chose it with **Open**. If the song has unsaved
changes, the application asks to save it first. If you drop two or more files,
the first song among them opens.
