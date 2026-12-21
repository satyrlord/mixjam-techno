# UI inventory: utility windows

These screens belong to the [UI inventory](../UI-INVENTORY.md). The
[field list](../UI-INVENTORY.md#how-to-use-this-page) explains each entry.

## Options and Sample libraries

### U1: Options

Options has five pages. Each page is a separate screen.

- **Opens**: Ctrl+, or the Player button or Editor gear.
- **Palette**: Utility.
- **Shared frame**: the page selector with its change dots, the scrolling
  body, and the footer with Restore all defaults, the status, Apply, and
  Cancel.
- **Edge**: Discard changes? (D3) and Sample libraries (U2).
- **Code**: `ui/src/options.rs`, `ui/src/options/`.
- **Spec**: [Options](../design/components-dialogs.md#options),
  [page spec](../options-spec/pages.md), [guide](../user-guide/options.md).

#### U1.1: Options: Audio

- **Holds**: the Playback quality section (Drive playback oversampling,
  Master playback oversampling, Sample playback quality, and their help
  lines), Playback buffer target with the Device details disclosure and Save
  audio capture, and the Monitoring section (Preview level, Mute previews,
  Meter display rate). The page also shows the transport-must-stop notice.
- **Captures**: `options-audio`, `options-unapplied`.

#### U1.2: Options: Workspace

- **Holds**: Theme, Lane height, Follow playhead on startup, Show section
  bookmarks, Starting module, Show tooltips, and Song dialog folder.
- **Captures**: `options-workspace`.

#### U1.3: Options: Libraries

- **Holds**: the sample folder and provider controls described under U2.
- **Captures**: `options-libraries`.

#### U1.4: Options: Visualizer

- **Holds**: the Picture section (Frame rate, Film grain, Grain opacity,
  Frame blending, FPS counter, FPS counter position), the Party and Sample
  section (Auto-advance, Advance timing, Voyage, and Repeat cooldown), and the
  Analyzer section (Reset on Play).
- **Captures**: `options-visualizer`.

#### U1.5: Options: Updates

- **Holds**: update checks, startup preference, downloads, and backdrop status.
- **Captures**: `options-updates`.
- **Code**: `ui/src/downloads.rs`.

### U2: Sample libraries

- **Opens**: the Libraries selector in Options. It also opens by
  itself at startup when the library is empty.
- **Palette**: Utility.
- **Holds**: the folder list with Remove, Add library folder, Scan again, the
  scan progress and Cancel, Tempo for files without one, the Folder tempos
  and skipped-WAV reports, and the optional product providers. The page
  shows Close when the draft is clean.
- **Edge**: the native folder picker.
- **Code**: `ui/src/libraries.rs`.
- **Spec**: [Libraries and Updates](../design/components-dialogs.md#libraries-and-updates),
  [guide](../user-guide/libraries-and-options.md).
- **Captures**: `libraries`, `library-tempos`, `library-expanded`,
  `library-providers`, `first-run`.

## Album Review

### U3: Album Review

Album Review has two views. Each view is a separate screen.

- **Opens**: Review in the Library group of the rail.
- **Palette**: Utility.
- **Code**: `ui/src/album_review.rs`, `ui/src/album_review/`.
- **Spec**: [Album Review](../design/components-tools.md#album-review),
  [guide](../user-guide/tools-and-files.md#album-review).

#### U3.1: Album Review: grid

- **Holds**: the search, the sort, the "visible / total albums" count, the
  artist and genre filters with "+N more", the active filter chips, Clear
  filters, the album cards (cover or record placeholder, artist, title, year,
  track count), and the empty states.
- **Edge**: the cover images, which are review content.
- **Code**: `ui/src/album_review/grid.rs`.
- **Captures**: `album-review`, `album-review-filtered`,
  `album-review-missing`.

#### U3.2: Album Review: album page

- **Opens**: a card in the grid.
- **Holds**: the cover column, the title, the metadata grid, the listening
  links, the overview, the timeline chart with one row for each track, and
  the track list with energy labels.
- **Code**: `ui/src/album_review/page.rs`, `ui/src/album_review/chart.rs`.
- **Captures**: `album-review-page`.

## Help

### U4: Help

Help has one page for each topic. Each page is a separate screen.

- **Opens**: F1, or Help in the top bar.
- **Palette**: Utility.
- **Shared frame**: the topic list at the left (or above the page in a narrow
  window) and the scrolling page.
- **Code**: `ui/src/help.rs`, `ui/src/help/`, and the window in
  `ui/src/modals.rs`.
- **Spec**: [Empty states and feedback](../design/components-dialogs.md#empty-states-and-feedback),
  [guide](../user-guide/interface.md#top-bar-and-score-toolbar).
- **Captures**: `help` shows U4.1 only.

A page uses facts, numbered steps, terms, and key caps under its headings.
Most pages start with a short text before the first heading.

| ID | Page | Headings |
| --- | --- | --- |
| U4.1 | Shortcuts | Song, Playback, Clips, By keyboard, View. Each line is an action with its key caps in a column |
| U4.2 | Arrange | Place sounds, Edit clips, Playback and loop, Sections, Boards and view |
| U4.3 | Automation | A list of the lanes, then Points, Return lanes |
| U4.4 | Recording | No headings: numbered steps, then facts about the take |
| U4.5 | Mixer | Level and pan, Outputs, Mute, and Solo, Channel window, Sends and export |
| U4.6 | Mastering | Presets, Input and Output, Pedals, Order, Bypass and songs, Knobs, Mastering deep edit |
| U4.7 | FX returns | Emberform Drive, Echoform Delay, Aetherform Reverb, FX deep edit controls |
| U4.8 | Workspace | Inspector, Panels, Files |
| U4.9 | Time Stretcher | Controls |
| U4.10 | Effect Studio | Knobs |
| U4.11 | Step synth | Source, Listen and save, Grid, Notes, Pattern, Undo, Keyboard, Synth mode and envelopes |
| U4.12 | Sample editor | Controls |
| U4.13 | Album Review | Find an album, Album page, Covers and files |
| U4.14 | Visualizer | Modes, Keys, Analyzer, Sample and Party |

### U5: Tool Help

A tool or a board opens only its own Help page, beside it, in its own
palette. Each one is a separate window and a separate screen. Its text is the
same as the matching U4 page.

- **Opens**: the Help button (`?`) of the tool or board.
- **Shared frame**: one page, 480 points wide, placed beside the tool or
  above the lower panel.
- **Code**: `ui/src/help/page.rs`, `ui/src/help/topics.rs` (palette and
  placement), and the windows in `ui/src/modals.rs`.
- **Captures**: None.

| ID | Window | Opened from | Palette | Text |
| --- | --- | --- | --- | --- |
| U5.1 | Time Stretcher help | T2 | Marine | U4.9 |
| U5.2 | Effect Studio help | T3 | Red | U4.10 |
| U5.3 | Step synth help | B0 (Step synth) | Olive | U4.11 |
| U5.4 | Mastering help | B0 (Mastering), T5 | Indigo | U4.6 |
| U5.5 | FX returns help | T6 | Marine | U4.7 |
| U5.6 | Sample editor help | T1 | Granite | U4.12 |

## Notices

### U6: Import details

- **Opens**: Import details in a tool or board with missing audio, or the
  Import details notice in the status bar.
- **Palette**: Utility.
- **Holds**: the compatibility notices, the Saved MixJam source controls and
  Saved settings disclosures, the missing sounds with Resolve manually, and
  the saved source metadata as text that you can select.
- **Edge**: the native file picker of Resolve manually.
- **Code**: `ui/src/tools.rs`.
- **Spec**: [Empty states and feedback](../design/components-dialogs.md#empty-states-and-feedback),
  [guide](../user-guide/importing.md).
- **Captures**: `import-details`, `missing-details`.

### U7: Recorded take

- **Opens**: the end of a recording.
- **Palette**: Utility.
- **Holds**: the take message, Save take, and Discard take. Discard take
  changes the same window to Confirm discard and Keep take. Check both
  states.
- **Edge**: the native save picker.
- **Code**: `ui/src/tools.rs`.
- **Spec**: [Utility windows and blocking dialogs](../design/components-dialogs.md#utility-windows-and-blocking-dialogs),
  [guide](../user-guide/tools-and-files.md#recording).
- **Captures**: `recorded-take`.
