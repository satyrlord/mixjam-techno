# Agent control: libraries, reviews, captures, and Visualizer

These requests belong to [Agent control](../AGENT-CONTROL.md).

## Libraries, reviews, and captures

`libraries` lists the library folders in order, and the reason when a folder
did not load. Its reply also has `max_folders`, `fallback_bpm`, and `scan`.
`set_libraries folders='["D:/drums","D:/loops"]'` replaces the list with 1 to 9
folders and scans them, as the Sample libraries window does. One folder can be
text: `folders=D:\drums`. `fallback_bpm=N` sets the tempo for files without
one, from 1 to 999. If you omit it, the tempo does not change. The sounds
change when the scan ends. Send `wait idle=true` before you use them. `state`
also has the folders under `song.library`. After opening a song, the same
wait covers file loading and preparation of its playback audio.

`reviews`, `review`, and `review_tracks` read the Album Review folder.
`add_review` and `update_review` write it. They do not need the Album Review
window. `reviews tag=Acid energy=peak` lists the albums that have such a track.
`review_tracks` gives each matching track with its role and its timestamped
events. Thus a song-building agent can use the reviews as reference.

Before a save, the application checks the structure of the review and its
implemented validation rules. It reports the validation issues that it finds.
It does not verify factual or listening claims. Give a long review as
`file=PATH`. The [album-analysis skill](../../.github/skills/album-analysis/SKILL.md)
gives the format and the procedure.

`capture [reason=TEXT]` saves the last 30 seconds that playback sent to the
first two device channels, as F12 does. It writes `device.wav`, `source.wav`, and
`state.json` to a new `diagnostics/<local time>` folder in the data folder. The
reply has the `folder` and the `state`. Without audio output, the request fails
and gives the reason.

## Visualizer

- `visualizer [action=open|close] [mode=analyzer|sample|party]
  [fullscreen=true|false] [preset=0..104]`: opens, closes, or configures the
  separate **Visualizer** window. `preset` selects a scene. If a requested
  landscape is missing, the request fails and keeps the previous settings.
  Install the [backdrop pack](../../README.md#windows-downloads) to use it.
- `ui window=Visualizer` lists the controls in that window. Use `click` or
  `set` with `window=Visualizer`. In Party or Sample mode, turn on
  `Auto-advance` to show `Advance timing` and `Voyage`. To select a scene
  outside the visible part of the list, use
  `set window=Visualizer target=Scene value="Shadow Ruins"`.
  Restore a minimized window before you use its controls. Raw keyboard and
  pointer requests and the reported keyboard focus refer to the main window.
- `click window=Visualizer target="Export MP4…"` opens the **Export MP4**
  dialog in the main window. You can also open it from **All commands**
  (`Ctrl+K`). Use `ui window="Export MP4"` to inspect the dialog.
- `export_video path=FILE.mp4 [audio=FILE.wav] [width=2560] [height=1440]
  [fps=N] [preset=0..104] [exclude=[...]]` renders a Party Visualizer MP4.
  Give full paths.
  The export uses the current project mix unless you supply a WAV. It uses
  the Visualizer picture settings and frame rate unless you override the rate
  (1 to 120 FPS). Use `exclude=[8,14]` to skip scenes 8 and 14. The list
  sets the export filter independently of the live Voyage. The export also
  excludes landscapes with missing files. If you include
  any landscapes, keep at least one gate tunnel. To use **Abstract & 3D**,
  exclude all landscapes (6 to 9, 14 to 53, and 76 to 91). Keep at least one
  other scene. Include any explicit starting scene. If you omit `preset`,
  **Semantic** with **Auto-advance** on matches the opening among included
  landscapes and their variants. A mixed Semantic tour supports 32 passages.
  A variant requires its host landscape even for an explicit start. See the
  [effect and host table](../architecture/visualizer-rendering.md#the-edit).
  If the landscapes belong to one theme, only that theme supplies destinations
  and the 19 regular tunnels remain available for travel.
  With only abstract scenes included, the director selects from
  them if the Voyage or timing is **Semantic** and Auto-advance is on.
  Otherwise the export starts with the saved scene or, if
  excluded, the first available scene in the cycle.
  Put `ffmpeg` on PATH. Use `wait idle=true` and check the returned status
  for the export result.
- `analyzer`: returns a JSON snapshot (`run`, `frames_analyzed`, `sample_rate`,
  `frozen`, 1/6-octave `bands`, `max_hold_db`, `fitted_slope_db_per_oct`, and
  spectral `hints`).
- `screenshot path=FILE.png [target=main|visualizer]`: captures either the main
  window (default) or the open **Visualizer** viewport. If the Visualizer is
  closed or minimized, the request fails and gives the reason.
