# Song-writing methods and earlier songs

## Song-writing methods

The methods accept whole track numbers from 1 to 64 and whole FX bus numbers
from 1 to 4. An invalid destination fails before it changes the song. Loop
ranges must advance in time. An explicit tile size must be finite, positive,
and at least one tick long. Automatic end fades use the energy of both
channels. Channels of opposite polarity do not make an audible ending count
as silence.

`song.save(path)` stages the song and its `.meta.json` before it replaces either
file. If the replacement of the song fails, it restores the earlier metadata.
Use one writer per song path. The writer rejects nonfinite JSON numbers
before it replaces either file.

Use the [song and lane ranges](../../docs/song-format/song-and-lanes.md) for
tempo, gain, pan, and the four sends. Use the
[FX and placement ranges](../../docs/song-format/master-fx-and-placements.md)
for bus returns, clip gain, pitch, and fades. Give `song.clip` whole numbers
of ticks, frames, and cents. A clip must have at least one tick. It must end
within the 4096-bar timeline. Fade lengths must be finite and nonnegative.
The writer rejects invalid values before it changes the lane, the bus, or
the clip list. Set `powered` and `limiter` on an FX bus to `True` or `False`.

A new section name must fit on one line. Do not use a Unicode line separator
or paragraph separator in the name.

Use a positive, finite tempo for each source. The sample rate must be from
1 to 384000 Hz. A failed sample lookup does not add a partial sample to the
song. You can try the lookup again.

`song.automate(track, lane, points)` accepts the lanes `volume`, `filter`,
`pan`, `repeat`, `repeatgate`, `pitch`, `compression`, and `send1` to `send4`.
Each bar is a finite number from 1 to 4097. Each value is a finite number in
its control's range. A rejected batch leaves the earlier points unchanged.

- A `pan` lane is from -1 (left) to 1 (right). While it has points, it replaces
  the pan knob of the lane. Before its first point, it rests at the knob.
- A `repeat` lane takes 0 (off) or 4, 8, 16, 32, or 64 for 1/4 to 1/64 repeats.
  It holds each value until its next point. It is off before its first point.
  `song.automate(3, 'repeat', [(5, 8), (5.25, 16), (5.375, 32), (5.5, 0)])`
  rolls the slice from bar 5.
- A `repeatgate` lane is `[(bar, percent), ...]`. It shortens each Repeat
  retrigger to 5 to 100 percent of its slice. After that, the retrigger fades to
  silence over 3 ms. The lane steps like `repeat` and is at 100 before its first
  point. It acts only while `repeat` is on, so it can end at any value.
- A `pitch` lane is `[(bar, cents), ...]`, from -4800 to 2400 cents. It bends
  the playback speed of the lane. It works like varispeed on a tape. Pitch and
  speed move together. `song.automate(3, 'pitch', [(8.5, 0), (9, -4800), (9.0625,
  0)])` is a tape-stop over the second half of bar 8.

A `pitch` lane is 0 before its first point, so it needs no extra point at 0
there. It moves in straight lines in cents. It adds to the own pitch of each
clip. It runs before the Repeat lane. It must be back at 0 before a later clip
on the lane. A clip keeps its length. If the lane slows a clip, the clip ends at
its end. If the lane increases playback speed, its sound ends where its source
ends. The mechanical gate follows this speed clock. It does so when it checks
the source duration, the silent gaps, and the source window at the end of a
clip. This includes reversal.

A `compression` lane sets the compressor mix from 0 to 100 percent. The
writer adds points at 100 before the first point if needed. The mix changes
in a straight line between points. Return it to 100 by the start of any
later clip. The lane has an effect only when the compressor is on.

`song.automate_return(bus, [(bar, value), ...])` writes the return lane of an
FX bus. Each bar is from 1 to 4097. The value is from 0 to 2 (1 is the full
return, and 2 is about +6 dB).
While the lane has points, it replaces the `returnLevel` of the bus. Use it to
throw a delay or reverb at the end of a phrase.

`song.clip(..., reverse=True)` plays the slice of the clip backwards within the
clip. Fades, pitch, and gain stay in the own time of the clip.

`song.drive(track, amount=12, character=25, mix=50, focus=100, output=0)`
enables the drive of a lane. The drive runs after the EQ of the lane and
before its compressor. It adds harmonics above `focus` Hz and keeps the power
of the lane. Small speakers can therefore play a held bass. Set `focus` to about
twice the lowest note of the lane to keep the fundamental clean. `on=False` at the
default settings removes the drive, as the application saves it.

The ranges of the drive are:

- `amount`: 0 to 24 dB
- `character` and `mix`: 0 to 100 percent
- `focus`: 20 to 2000 Hz
- `output`: -12 to 12 dB

Additional format-29 channel-strip methods and arguments:

- `song.eq(track, ..., cutSlope='12db')`: sets the EQ bands and `cutSlope`
  (`'12db'` or `'24db'`).
- `song.compressor(track, ..., sc_hpf_hz=20.0)`: sets the compressor and its
  sidechain high-pass cutoff (`20` to `250` Hz; `20` disables it).
- `song.width(track, percent, mono_below=None)`: sets stereo width (`0` to `200`)
  and optional `mono_below` crossover (`20` to `300` Hz; `20` disables it).
- `song.filter_settings(track, resonance=0.0, slope='12db')`: sets Filter lane
  resonance (`0` to `100` percent) and slope (`'12db'` or `'24db'`).

The library and the application reject a lane setting outside the range of its
control. The ranges of all lane, clip, and automation controls are in
[Control ranges](../../.github/skills/song-review/REFERENCE-CONTROLS.md#control-ranges).

Use `song.lane_group(name, role, tracks, gain_db=0, muted=False, solo=False,
collapsed=False)` for a shared fader, Mute, and Solo. Each 1-based track must
have a clip or Solo enabled when the song is saved. The
[song format](../../docs/song-format/song-and-lanes.md#song) lists the role keys
and name limits.

## Earlier songs

The song tools accept formats 18 to 30. `render.py` does not pass sample folders
to the application. `measure.py` checks linked paths from its working directory.
For an earlier song or a library-relative WAV, make a working copy in the
[current song format](../../docs/SONG-FORMAT.md).

1. Use the native `convert` command with the necessary `--samples` folders and
   an isolated `MIXJAM_TECHNO_DATA_DIR`.
2. Copy any `.meta.json` beside the new song with the matching name.
3. Check for missing sources and unconfirmed conflicts before you use its
   renders.
4. Do not replace the original song.
5. Keep the files that the converted copy needs in the data folder.
