# UI inventory: dialogs, popups, and Visualizer

These screens belong to the [UI inventory](../UI-INVENTORY.md). The
[field list](../UI-INVENTORY.md#how-to-use-this-page) explains each entry.

## Blocking dialogs

A blocking dialog stops input to the window behind it. D2 to D7 use the
shared shell (S1). D1 has its own frame.

### D1: Command list

- **Opens**: Ctrl+K, or the magnifier in the status bar.
- **Palette**: workspace roles, over a dimmed window.
- **Holds**: the search field with its hint, the grouped rows (on dot, name,
  description, shortcut), the current-row bar, and the "Nothing matches"
  message.
- **Code**: `ui/src/commands.rs`.
- **Spec**: [Command list](../design/components-commands-and-status.md#command-list),
  [guide](../user-guide/interface.md#command-list).
- **Captures**: `command-list`.

### D2: Save your changes?

- **Opens**: New, Open, a recent song, a dropped song file, or a close of the
  application while the song has unsaved changes.
- **Palette**: Utility.
- **Holds**: the message, Save changes, Discard changes, and Cancel.
- **Code**: `ui/src/modals.rs`, `ui/src/actions.rs`.
- **Spec**: [Utility windows and blocking dialogs](../design/components-dialogs.md#utility-windows-and-blocking-dialogs).
- **Captures**: `unsaved`.

### D3: Discard changes?

- **Opens**: Escape, close, or Cancel in Options while changes wait.
- **Palette**: Utility.
- **Holds**: Apply changes (disabled with its reason when a value blocks
  Apply), the Danger button Discard changes, and Keep editing.
- **Code**: `ui/src/options.rs`.
- **Spec**: [Options](../design/components-dialogs.md#options).
- **Captures**: `options-discard`.

### D4: Sample conflicts

- **Opens**: by itself when an opened song has unconfirmed duplicate sample
  matches, or Sample conflicts in the status bar.
- **Palette**: Utility.
- **Holds**: each conflict with its candidate paths, the play and choose
  buttons, Keep choices, and the error line.
- **Code**: `ui/src/modals.rs`.
- **Spec**: [guide](../user-guide/importing.md#sample-conflicts).
- **Captures**: `sample-conflicts`.

### D5: Import sound

- **Opens**: Import in the rail, after you choose a WAV file.
- **Palette**: Utility.
- **Holds**: the file name, Source BPM with its help line, Import into Wave,
  and Cancel.
- **Code**: `ui/src/tools.rs`.
- **Spec**: [guide](../user-guide/tools-and-files.md#sound-tools-and-recording).
- **Captures**: `import`.

### D6: Choose path

- **Opens**: a file request while an agent drives the application. It takes
  the place of the native file picker.
- **Palette**: Utility.
- **Holds**: the request title, the instructions, the suggested name, the
  path field, Confirm path, and Cancel.
- **Code**: `ui/src/paths.rs`.
- **Spec**: [Agent control](../AGENT-CONTROL.md).
- **Captures**: None.

### D7: Recent files

- **Opens**: the clock with an arrow in the status bar, Ctrl+Shift+O, or the
  command list.
- **Palette**: Utility.
- **Holds**: one row for each of the last ten songs (file name over folder),
  the disabled "File not found" row, the empty message, Clear list, and
  Cancel.
- **Code**: `ui/src/recent_files.rs`.
- **Spec**: [Recent files list](../design/components-commands-and-status.md#recent-files-list),
  [guide](../user-guide/interface.md#recent-files).
- **Captures**: None.

## Popups and menus

A popup belongs to the screen that opens it, but it has its own content.
Give it a separate pass. The lists of plain combo boxes stay with their
parent screen: the Sounds sort and filters (M4), the source selector (T2),
the effect preset (T3), the effect and preset selectors (B3), the track
selector (T4), the album sort (U3.1), and the Visualizer scenes (V1).

### P1: Clip menu

- **Opens**: a right-click on a clip, or Shift+F10.
- **Holds**: Resolve manually (missing audio only), Preview, Duplicate,
  Delete, and the clip property fields.
- **Code**: `ui/src/view/score_lanes.rs`, `ui/src/controls/clip_fields.rs`.
- **Captures**: None.

### P2: Section menu and rename field

- **Opens**: a right-click on the ruler.
- **Holds**: Rename section, Delete section, or Add section here, and the
  inline field that renames a section.
- **Code**: `ui/src/view/sections.rs`.
- **Captures**: None.

### P3: Automation menu

- **Opens**: the Automation selector in the score toolbar.
- **Holds**: the grouped list of the track automation lanes and the FX
  return lanes, with muted uppercase group headings.
- **Code**: `ui/src/view/score_toolbar.rs`.
- **Captures**: `automation-menu`.

### P4: Message history

- **Opens**: a click on the status text, or Enter when it has focus.
- **Holds**: the full current message, and up to eight messages with their
  age.
- **Code**: `ui/src/view/status_bar.rs`, `ui/src/view/status_bar/widgets.rs`.
- **Captures**: None.

### P5: Fade curve menu

- **Opens**: a fade curve button in the Inspector clip page or the clip menu.
- **Holds**: the fade curve choices.
- **Code**: `ui/src/controls/clip_fields.rs`.
- **Captures**: None.

### P6: Mastering preset list

- **Opens**: the preset selector in the Mastering top row.
- **Holds**: Subtle, Revive, and Loud, a rule, then the genre presets. It
  shows 560 points of rows and scrolls.
- **Code**: `ui/src/master/board.rs`.
- **Captures**: None.

## Visualizer

### V1: Visualizer

The Visualizer is a separate operating-system window. It has three modes,
which toolbar tabs and the keys 1, 2, and 3 select. Each mode is a separate
screen.

- **Opens**: F9, or Visualizer in the View group of the rail.
- **Palette**: the active theme. Each mode's toolbar has the panel and the
  keys of the theme.
- **Shared frame**: the toolbar with the mode tabs, Play, Full, and Export
  MP4, and fullscreen (F11 or a double-click), which hides the toolbar and
  shows a short note about Esc.
- **Code**: `ui/src/visualizer.rs`, `ui/src/visualizer/`.
- **Spec**: [Visualizer](../design/components-visualizer.md),
  [guide](../user-guide/visualizer.md),
  [architecture](../architecture/visualizer.md).
- **Captures**: None. `tools/verify-ui.ps1` captures only the main window.

#### V1.1: Analyzer

- **Holds**: the slim toolbar (smoothing, tilt, Mid or Side, Reset, Freeze,
  and Reset on Play), the plot (20 Hz to 20 kHz, dB grid, Live, Average, Max
  hold, Ref, and hover readout), and the MIX ADVICE panel with up to five
  hint cards. The panel moves below the plot in a narrow window.
- **Code**: `ui/src/visualizer/analyzer.rs`.

#### V1.2: Sample

- **Holds**: the Party stage and toolbar, plus floating sound labels with a
  two-letter category chip. The labels fade in and out with each track.
- **Code**: `ui/src/visualizer/sample.rs`, `ui/src/visualizer/party.rs`.

#### V1.3: Party

- **Holds**: the 105 scenes (tunnels, abstract/3D scenes, and the four 15-scene
  Voyages), the grouped scene selector, Auto-advance (Semantic, each section,
  or every 8, 16, or 32 bars), and the optional FPS counter.
- **Code**: `ui/src/visualizer/party.rs`, `ui/src/visualizer/shaders.rs`,
  `ui/src/visualizer/gate_shaders.rs`, `ui/src/visualizer/winter_shaders.rs`,
  `ui/src/visualizer/realm_shaders.rs`,
  `ui/src/visualizer/expansion_shaders.rs`,
  `ui/src/visualizer/three_d_shaders.rs`, `ui/src/visualizer/drivers.rs`,
  `ui/src/visualizer/fps.rs`.
