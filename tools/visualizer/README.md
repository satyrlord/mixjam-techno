# Train the MixJam Visualizer director

The native app uses one [weight file](../../assets/visualizer/director.bin).
The file contains 5,354 little-endian 32-bit floats. The Rust build checks
the length and rejects nonfinite weights. Training and tests use Python
3.12, NumPy and SciPy. Keep recordings, source paths and votes in a
private folder.

## Prepare examples

1. Select PCM WAV sources for training and separate projects for evaluation.
   Check the source permissions before you distribute trained weights.
2. Run [collect_audio.py](collect_audio.py) with the library folder, a
   private output folder and one or more `--project LABEL=FILE` arguments.
   The collector recognizes the Nature, Sonniss, Magix and eJay layouts.
   Check its labels if your library has a different layout.
3. Review the counts. The collector groups crops by source and reserves
   project sources. It infers labels from library metadata. These labels
   can be wrong.
4. Optionally supply corrections as a JSON array. Each object has a `wav`
   path and a `label` of `nature`, `water`, `urban` or `music`. Use a source
   with the same label throughout. The trainer rejects sources in the
   existing split. Treat any project that uses a correction as development
   data from then on.
5. Optionally supply scene comparisons as a JSON array. Each item has
   `winner` and `loser` backdrop stems from the current catalog and a
   `mood` pair of normalized energy and brightness. Remove ties, duplicate
   votes, conflicts and replaced artwork. Reserve complete songs for
   evaluation.
6. Prepare a roles JSON object. Map training music PCM hashes from the
   collector to `rhythm`, `bass`, `pad`, `lead`, or `voice`. Include
   examples of all five roles. Use distinct source recordings for
   the evaluation. The trainer fits the five role probabilities together
   with regularized logistic regression. Each role has equal total weight.
   Within a role each source has equal weight. The app needs no names.
7. Prepare a calls JSON array. For each distinct training recording,
   give the WAV path in `wav`, its PCM digest in `key` and its class in
   `label`. Use `nature` for bird and insect recordings. Supply `water`,
   `urban` and isolated `music` controls. Use `bed` for full training
   songs with no known wildlife. These must have the music label in
   the original training split. Exclude all feedback and test sources.
8. Prepare an ambience JSON array with the same fields. Select stereo
   training recordings of sustained outdoor sounds in the nature class.
   Include different locations and conditions. Reserve separate recordings
   and complete songs for evaluation.

## Prepare training mixes

The sound encoder uses a 1,024-point FFT. The sample rate changes which
low frequency bands have no bins. To prevent the encoder from learning
the sample rate of a library, train on each sound at 32, 44.1, 48 and
96 kHz. Keep all versions on the same side of the source split.

Use the [augmentation tool](augment_audio.py). Supply a JSON array
of paths to music-only PCM WAVs from training songs. It adds full
music excerpts and mixes field recordings over music at three levels.
Keep the music sources separate from the evaluation albums and projects.
For each correction, optionally add a `sha256` from the collector's
`source_hash` function. Set `feedback` to `true` for reviewed errors
that should update only the last sound classification layer. Use a
separate recording for each correction.

## Fit and verify

Run these commands from the repository root. Set the paths first.

~~~powershell
$work = 'local-data/director'
python -B tools/visualizer/collect_audio.py $library $work --project "A=$project"
python -B tools/visualizer/augment_audio.py "$work/audio.npz" $library "$work/music.json" "$work/training.npz" --corrections "$work/labels.json"
python -B tools/visualizer/train_director.py "$work/training.npz" --roles "$work/roles.json" --calls "$work/calls.json" --ambience "$work/ambience.json" --preferences "$work/preferences.json" --output "$work/director.bin"
python -B -m unittest discover -s tools/visualizer
~~~

Omit `--corrections`, `--preferences`, or `--field-sources` if unavailable.
Pass corrections to the augmentation tool only once. The trainer also accepts
unaugmented data and direct `--corrections FILE` for a basic fit without the
feedback step.
Without preferences, the scene projection keeps the catalog and example weights.
The audio encoder learns from spectral levels and variation. It can
confuse a musical texture with a recording of an environmental sound.
The scene projection learns from the comparisons, the
[sound and scene examples](sound-scenes.csv), [instrument examples](music-scenes.csv)
and [section examples](section-scenes.csv). The section pairs are authored
examples. The last two projection inputs represent a climax and a quiet outro.
The projection removes the average
preference across the rated moods and the five roles. The travel outputs
use [energy and tempo examples](direction.csv) with smoothness
regularization. They need no listener votes. The first 17 entries in
`GATE_CYCLE` give the trained output order. If that order changes, update
the trainer and the order test. Other passages share trained scores through
the motion families in `sequencer/abstract_tour.rs`.

1. Check the confusion matrix by class and source count. Do not report
   crop accuracy as a measure of scene quality.
2. Copy the candidate to `assets/visualizer/director.bin` for native tests.
   Run the Visualizer tests and the release build. See
   [Development](../../docs/DEVELOPMENT.md).
3. For project replay, set `MIXJAM_DIRECTOR_PROJECT` to a local project.
   Optionally set `MIXJAM_NATURE_BARS` to comma-separated zero-based bars.
   Run the following check. It compares normal and hidden names and
   prints the time to request a scene and to complete clip analysis.

~~~powershell
.\tools\runtime\cargo.ps1 -CargoArguments @('test','-p','mixjam-ui','--lib','replay_director_project','--','--ignored','--nocapture')
~~~

Replay uses project sources and clip layout. It does not measure screen
latency, test an audio device or rate the final picture. Review actual
playback and exports before distribution.

## Add field recordings

Use [wildlife.py](wildlife.py) with the private validation directory
and a new output directory. It reads a frozen `final.npz` and the
source, project, and control manifests. See `reserves` for their paths.
It checks for duplicate audio and keeps numbered takes of a series
together. The collector selects Cymatics LIFE and Sonniss recordings.
It retains test audio separately for replay.

Use its `audio.npz` in the training command. Add the option
`--field-sources PATH` with its `sources.json`. This step updates the
environmental output layer with the added training recordings while
also fitting the previous responses on the original training sources.
No evaluation source enters this update.

## Train on field recordings over music

1. Start with the four-rate dataset from the augmentation and field
   collection steps. Keep the four views of each crop together in order.
   Keep the same JSON list of training music files.
2. Copy the field manifest to a private file. To extend it, add records
   with a WAV path in `source`, a PCM hash in `key`, a recording series in
   `family`, an environmental `label` and a `split` of `train` or `test`.
   Check new sources against reserved songs and recording series.
   Use `offsets` only for dry crops already in the original dataset.
3. Run the [field mix tool](field_mixes.py). Set `$fields` to the field
   collector output directory. Set `$work` to the private training folder.

~~~powershell
python -B tools/visualizer/field_mixes.py "$fields/audio.npz" "$work/music.json" "$work/extended.json" "$work/mixes.npz"
python -B tools/visualizer/train_director.py "$fields/audio.npz" --roles "$work/roles.json" --calls "$work/calls.json" --ambience "$work/ambience.json" --field-sources "$fields/sources.json" --field-mixes "$work/mixes.npz" --preferences "$work/preferences.json" --output "$work/director.bin"
~~~

The tool mixes field sounds at 9, 6 and 3 dB above the music. The
trainer adjusts both audio layers. It penalizes differences in class
scores across rates and large changes to the earlier weights. Compare
the results for isolated instruments, field sounds and mixed recordings.
Check the selected scenes separately from the sound labels.

## Quiet calls in mixed recordings

The [trainer](calls.py) measures changes in four frequency ranges between
1.5 and 10.5 kHz. A four-second excerpt supplies 160 FFT frames. The
features include local peak contrast, motion between adjacent bins,
changes over several frames and the level of the background. The director
learns one additional input to its nature score. The 313 call weights
contain 104 means, scales and coefficients plus
one bias. No recordings or instrument names enter the weight file.

Training mixes calls with music at equal RMS and at 6 and 12 dB below
the music. The 15 dB check uses the same sources and stays out of the
fit. The trainer gives music controls double weight. The runtime limits
the effect of unusual spectra and requires a distinct peak or persistent
line. It limits the extra nature score to three times the original total
environmental probability, then preserves the relative shares of the
other classes. The 0.85 recording onset threshold stays unchanged.

Test on different calls, music and isolated instruments. Compare each
mixture with the same music excerpt alone. Count false alarms on full
four-second instrument clips separately. Short tails retain the original
spectral scores. Check actual arrivals and report any delay from a known
sound entrance. A nature tag alone cannot confirm recognition.

## Sustained stereo ambience

The [ambience trainer](ambience.py) reads complete four-second crops at
44.1 and 48 kHz. It measures the stereo difference, channel coherence
and spectral variation in four bands between 5 and 17.5 kHz. The 24
values before the landscape weights contain 12 medians and their median
absolute deviations. The director compares two consecutive windows with
this profile. It looks for a preceding rise in stereo difference energy
and a drop in coherence. It can then strengthen the nature score at the
start of a fade. It does not need a project or sample names.

Test fades over the same music with and without the outdoor recording.
Include wide pads, voices, reverb, water and machines. Check results with
no reference project before evaluating the separate source verification.

## Validate arrivals on separate songs

Set `MIXJAM_DIRECTOR_INPUT` to an absolute project or PCM WAV path.
For WAV files also set `MIXJAM_DIRECTOR_BPM`. For a legacy project,
set `MIXJAM_DIRECTOR_LIBRARY` to its provider folder. For multiple
providers use `product=folder` entries separated by semicolons.
Clear the provider setting before you test a different project.

To replay an external WAV with a project open, set
`MIXJAM_DIRECTOR_REFERENCE` to an absolute `.mixjam` path and use its BPM.
This includes the project bookmarks and checks the WAV for the actual
sample waveforms. For a control, retain the same bookmarks and mute
all project lanes. Clear the variable for a standalone WAV replay.

~~~powershell
.\tools\runtime\cargo.ps1 -CargoArguments @('test','-p','mixjam-ui','--lib','replay_director_song','--','--ignored','--nocapture')
~~~

Each `DIRECTOR` line contains one JSON result. WAV replay uses the
export analyzer at 30 FPS, environmental sound evidence and Semantic
timing. Project replay uses placed clip audio and layout with section
and Semantic timing. It repeats both runs with names and categories
hidden. Set `MIXJAM_DIRECTOR_RENDER=1` to measure the project mix with
the export analyzer. This renders in memory and keeps the placed clip
evidence. The default uses clip layout and silence for live bands.
To simulate live playback, clear `MIXJAM_DIRECTOR_RENDER` and set
`MIXJAM_DIRECTOR_LIVE_WAV` to an aligned recording of the complete project.
The replay samples current bands at each step. It keeps future audio
levels out of the director's lookahead. Check the missing source count
and the `measured_mix` and `live_bands` flags.

Each arrival gives the zero-based start bar, the scoring window end
clipped to the song, the landscape, mood, nature, water and urban
evidence, the five musical role scores and the preceding gate if present.
The test samples playback
every sixteenth of a bar and excludes plans beyond the song.
