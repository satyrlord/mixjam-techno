# Train the MixJam Visualizer director

The native app uses one [weight file](../../assets/visualizer/director.bin).
The file contains 4,531 little-endian 32-bit floats. The Rust build checks
the length and rejects nonfinite weights. Training uses Python 3.12 and
NumPy. Keep recordings, source paths and votes in a private folder.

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

## Fit and verify

Run these commands from the repository root. Set the paths first.

~~~powershell
$work = 'local-data/director'
python -B tools/visualizer/collect_audio.py $library $work --project "A=$project"
python -B tools/visualizer/train_director.py "$work/audio.npz" --output "$work/director.bin"
~~~

The trainer accepts `--corrections FILE` and `--preferences FILE`.
Without preferences, the scene projection uses only the catalog prior.
The audio encoder learns from spectral levels and variation. It can
confuse a musical texture with a recording of an environmental sound.
The scene projection learns from the comparisons and the
[sound and scene examples](sound-scenes.csv). The travel outputs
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
