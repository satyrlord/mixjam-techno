# UI inventory: main window

These screens belong to the [UI inventory](../UI-INVENTORY.md). The
[field list](../UI-INVENTORY.md#how-to-use-this-page) explains each entry.

## Main window

The main window regions are flat in all themes, except the transport. See
[Layout](../design/layout.md) for their order, sizes, and margins.

### M0: Player

- **Opens**: starts by default, or from Player on the Editor status bar.
- **Palette**: workspace roles, with hardware surfaces on the deck and panels.
- **Holds**: the brand title, the Theme selector, Load, Edit, the song readout,
  the stereo VU meters, the seek rail, the playback and Limiter gain controls,
  the optional error or missing-sample notice strip, the Recent files playlist,
  and the live Spectrum panel with its Visualizer button.
- **Edge**: the detached Visualizer window (V1) and the Editor (M1 to M11).
- **Code**: `ui/src/player.rs`, `ui/src/player/deck.rs`,
  `ui/src/player/playlist.rs`, `ui/src/player/spectrum.rs`.
- **Spec**: [Layout](../design/layout.md),
  [guide](../user-guide/interface.md#player).
- **Captures**: `player`.

### M1: Top bar

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the brand mark, the song name with its unsaved mark and length,
  the transport keys, the recording track beside Record, the position
  readout, the tempo, Undo, Redo, and Help.
- **Edge**: the Help window (U4) that Help opens.
- **Code**: `ui/src/view/header.rs`.
- **Spec**: [Top bar](../design/components-score.md#top-bar),
  [Actions and transport](../design/components-shell.md#actions-and-transport),
  [guide](../user-guide/interface.md#top-bar-and-score-toolbar).
- **Captures**: `arrangement`, `transport-focus`.

### M2: Tool rail

- **Opens**: always shows. Maximise (F) hides it.
- **Palette**: workspace roles.
- **Holds**: the six groups File, Clips, Mix, Sound, Library, and View, the
  tool icons and names, the group headings or lines, and the double chevron
  that shrinks the rail to icons.
- **Edge**: the windows and boards that the tools open. The icons are
  prepared PNGs (see [Visual assets](../DEVELOPMENT.md#visual-assets)).
- **Code**: `ui/src/view/rail.rs`, and the `RAIL` groups in
  `ui/src/commands.rs`.
- **Spec**: [Tool rail](../design/components-shell.md#tool-rail),
  [guide](../user-guide/interface.md#tool-rail-and-lower-panel).
- **Captures**: `arrangement`, `rail-icons`.

### M3: Status bar

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: Recent files (the clock with an arrow), Options (the gear), All
  commands (the magnifier), Player, the status text with its clock mark and
  error count, the Sample conflicts and Import details notices, the panel
  switches (Tools, Boards, Sounds, Inspector, Overview), and the version link.
- **Edge**: the message history (P4), Options (U1), the command list (D1),
  Recent files (D7), and Player (M0).
- **Code**: `ui/src/view/status_bar.rs`, `ui/src/view/status_bar/widgets.rs`.
- **Spec**: [Status bar](../design/components-commands-and-status.md#status-bar),
  [layout](../design/layout.md#status-bar).
- **Captures**: all views. Use `arrangement`.

### M4: Sounds panel

- **Opens**: the SOUNDS bar below the score, or the Sounds switch.
- **Palette**: workspace roles.
- **Holds**: the search, the library and category filters, the sort and its
  direction arrow, the category chips, and the columns of sound tiles. Each
  tile has the name, the category, the length, and the waveform. It also holds
  the height divider, the empty states (Open sample libraries, Clear filters),
  the sound tooltip, and the folded 28-point bar.
- **Edge**: the Sample libraries window (U2). A sound that you drag onto the
  score belongs to M9 when it drops.
- **Code**: `ui/src/sounds.rs`, `ui/src/palette.rs`.
- **Spec**: [Sounds panel](../design/components-shell.md#sounds-panel),
  [Library loading](../design/components-shell.md#library-loading),
  [guide](../user-guide/panels.md#sounds-panel).
- **Captures**: `sounds-panel`, `sample-details`, `first-run`.

### M5: Song overview

- **Opens**: shows by default. The Overview switch folds it.
- **Palette**: workspace roles.
- **Holds**: the section bands, one line for each clip in its category
  color, the loop, the playhead, the frame of the visible part, the fold
  button, and the folded SONG OVERVIEW bar.
- **Edge**: the sections are edited on the ruler (M7).
- **Code**: `ui/src/overview.rs`.
- **Spec**: [Song overview](../design/components-score.md#song-overview),
  [guide](../user-guide/panels.md#song-overview).
- **Captures**: `arrangement`, `sections`, `overview-folded`.

### M6: Score toolbar

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the Automation selector, Follow, Sections, Zoom, and Maximise.
- **Edge**: the list of the Automation selector (P3).
- **Code**: `ui/src/view/score_toolbar.rs`.
- **Spec**: [Score toolbar and Maximise](../design/components-score-toolbar.md),
  [guide](../user-guide/interface.md#top-bar-and-score-toolbar).
- **Captures**: `arrangement`, `follow`, `maximised`.

### M7: Ruler and sections

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the 26-point bar ruler, the loop range that you drag on it, and
  the section bookmarks with their names.
- **Edge**: the section menu and the rename field (P2).
- **Code**: `ui/src/view/timeline.rs` (the ruler), `ui/src/view/sections.rs`.
- **Spec**: [Arrangement](../design/layout.md#arrangement),
  [guide](../user-guide/arrange.md#sections).
- **Captures**: `sections`, `arrangement`.

### M8: Lane headers

- **Opens**: always shows.
- **Palette**: workspace roles.
- **Holds**: the add-track row, and for each lane the track number (it arms
  recording), the lane name (it opens the Inspector track page), Mute, Solo,
  the pan knob, and the dimmed state of a silent track.
- **Edge**: the Inspector track page (M11.2).
- **Code**: `ui/src/view/track_headers.rs`, `ui/src/lanes.rs`.
- **Spec**: [Arrangement](../design/layout.md#arrangement),
  [Lane keys](../design/components-clips.md#lane-keys),
  [guide](../user-guide/arrange.md#lane-headers).
- **Captures**: `arrangement`, `sparse`, `track64`.

### M9: Lanes and clips

- **Opens**: always shows.
- **Palette**: workspace roles, and the category colors for the clips.
- **Holds**: the lane rows at 20, 30, or 40 points, the clips with their
  waveforms or Step synth notes, names, and `rev` marks, the fade and trim
  handles, the selection rectangle, the drag and drop marks, the drop hint
  for a new track, clips with missing audio, and the playhead.
- **Edge**: the clip menu (P1), the automation rows (M10), and the Inspector
  clip pages (M11.3, M11.4).
- **Code**: `ui/src/view/timeline.rs`, `ui/src/view/score_lanes.rs`,
  `ui/src/view/clip_paint.rs`, `ui/src/view/clip_edit.rs`, `ui/src/drag.rs`,
  `ui/src/selection.rs`, `ui/src/waveform.rs`.
- **Spec**: [Sounds and clips](../design/components-clips.md),
  [guide](../user-guide/arrange.md#place-and-edit-clips).
- **Captures**: `arrangement`, `sparse`, `track64`, `follow`, `missing`.

### M10: Automation lanes

- **Opens**: a lane in the Automation selector (P3).
- **Palette**: workspace roles.
- **Holds**: one automation row on each track, or the return lane of one FX
  bus, with its points and line.
- **Edge**: the clips above each row (M9).
- **Code**: `ui/src/view/lane_automation.rs`.
- **Spec**: [guide](../user-guide/automation.md).
- **Captures**: `automation`.

## Inspector

The Inspector is the column at the right of the score. Its page follows the
selection. Each page is a separate screen.

- **Opens**: the Inspector switch, the chevron of its folded strip, or a
  click on a lane name.
- **Palette**: workspace roles.
- **Shared frame**: the 280-point column, its chevron, its scroll bar, and
  the folded 28-point strip.
- **Code**: `ui/src/inspector.rs`, `ui/src/inspector/clip/`,
  `ui/src/controls/clip_fields.rs`.
- **Spec**: [Inspector](../design/components-score.md#inspector),
  [guide](../user-guide/panels.md#inspector),
  [clip properties](../user-guide/arrange.md#clip-properties).

| ID | Page | Holds | Captures |
| --- | --- | --- | --- |
| M11.1 | Song | Tempo, length, a clip count for each category, and the sections list | `inspector-song` |
| M11.2 | Track | EQ response curve (it opens T4) and the processing switches | `inspector-track` |
| M11.3 | Clip | Clip picture with fade handles, fades, gain, pitch, Reverse, start, length, trim start, and Locate the sound… for missing audio | `inspector-clip`, `clip-fades` |
| M11.4 | Several clips | Shared fades, gain, pitch, and Reverse, with dashes for mixed values | `inspector-clips` |

The clip fields also show in the clip menu (P1). A change in
`clip_fields.rs` changes both.
