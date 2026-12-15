# Train the MixJam Visualizer director

The native app uses one [weight file](../../assets/visualizer/director.bin).
The file contains 4,971 little-endian 32-bit floats. The Rust build checks
the length and rejects nonfinite weights. Training uses Python 3.12 and
NumPy. Sample-rate augmentation and its unit tests also need SciPy. Keep
recordings, source paths and votes in a private folder.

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
   the evaluation. The trainer uses these labels to learn from the
   spectrum. The app does not need the names.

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
python -B tools/visualizer/train_director.py "$work/training.npz" --roles "$work/roles.json" --preferences "$work/preferences.json" --output "$work/director.bin"
python -B -m unittest discover -s tools/visualizer
~~~

Omit `--corrections`, `--preferences`, or `--field-sources` if unavailable.
Pass corrections to the augmentation tool only once. The trainer also accepts
unaugmented data and direct `--corrections FILE` for a basic fit without the
feedback step.
Without preferences, the scene projection uses only the catalog prior.
The audio encoder learns from spectral levels and variation. It can
confuse a musical texture with a recording of an environmental sound.
The scene projection learns from the comparisons, the
[sound and scene examples](sound-scenes.csv) and the
[instrument examples](music-scenes.csv). It removes the average
preference across the rated moods and the five roles. The travel outputs
use [energy and tempo examples](direction.csv) with smoothness
regularization. They need no listener votes. Gate order follows
`GATE_CYCLE`. If it changes, update the trainer and the order test.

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

## Validate arrivals on separate songs

Set `MIXJAM_DIRECTOR_INPUT` to an absolute project or PCM WAV path.
For WAV files also set `MIXJAM_DIRECTOR_BPM`. For a legacy project,
set `MIXJAM_DIRECTOR_LIBRARY` to its provider folder. For multiple
providers use `product=folder` entries separated by semicolons.
Clear the provider setting before you test a different project.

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
Check the missing source count and the `measured_mix` flag.

Each arrival gives the zero-based start bar, the scoring window end
clipped to the song, the landscape, mood, nature, water and urban
evidence, the five musical role scores and the preceding gate if present.
The test samples playback
every sixteenth of a bar and excludes plans beyond the song.
