# Agent control

An AI agent, or any script, can operate the window as a person does. Start the
application with `--agent`, or with `.\run.ps1 -Agent`. The application then
accepts requests on port 47800 from programs on the same computer.
`--agent-port PORT` selects another port. Agent control is off unless you start
the application in this mode.

Use the `agent` command of the same executable. In PowerShell, pipe each
reply to `Out-Host` to wait for it before you send the next request.

~~~powershell
$app = '.\target\release\mixjam-techno.exe'
& $app agent ui | Out-Host
& $app agent click target=Edit | Out-Host
& $app agent wait idle=true | Out-Host
& $app agent click target="Effects" | Out-Host
& $app agent click target="Filter" window="Effect Studio" | Out-Host
& $app agent set target="Cutoff" value=900 window="Effect Studio" | Out-Host
& $app agent set target="Project BPM" value=160 | Out-Host
& $app agent place sample="Analog kick" track=1 bar=1 | Out-Host
& $app agent state | Out-Host
& $app agent screenshot path=C:\Temp\window.png | Out-Host
~~~

`agent help` lists all requests. `agent -` reads requests from standard input,
one on each line, and stops at the first failure. Each reply is one JSON
object. The exit code is not zero when a request fails. `agent --port PORT`
selects the port.

The window starts in Player. Use `click target=Load` to choose a song.
For a playlist row, use the full name from `ui`. A single click selects
the row for `click target=Remove`. Use `click target="ROW" double=true`
to play the song from the start. If it is already loaded, playback restarts
without reopening the file. With no selection, Remove leaves the playlist
unchanged.

In Player, `set target="Limiter gain" value=-6` previews -6 dB for the
loaded song. The minimum, -60, mutes the song. Selecting **Edit** applies
the current Gain as one undoable edit if it changed. The Limiter stays on
during Mastering bypass.

Select **Edit** before you change the song, libraries, or reviews, or start
an export. During Editor setup, `state` reports progress in `busy.scan`.
You can edit the current song while it loads. Use `wait idle=true` before
you select a sound from the full library. Use `click target=Player` to
return. If the song has unsaved
changes, answer the **Save your changes?** prompt.

## Contents

These parts have their own page,
[Agent control: Step synth, arrangement, and Track
EQ](agent-control/song-editing.md):

- [Step synth board](agent-control/song-editing.md#step-synth-board)
  - [Pitched notes](agent-control/song-editing.md#pitched-notes)
  - [Drum kits and
    triggers](agent-control/song-editing.md#drum-kits-and-triggers)
  - [Value lanes](agent-control/song-editing.md#value-lanes)
  - [Pattern tools](agent-control/song-editing.md#pattern-tools)
- [Arrangement edits](agent-control/song-editing.md#arrangement-edits)
- [Track EQ window](agent-control/song-editing.md#track-eq-window)

These parts are on [Agent control: libraries, reviews, captures, and
Visualizer](agent-control/libraries-and-visualizer.md):

- [Libraries, reviews, and
  captures](agent-control/libraries-and-visualizer.md#libraries-reviews-and-captures)
- [Visualizer](agent-control/libraries-and-visualizer.md#visualizer)

## Controls and input

`ui` lists each control with its name, role, value, and position. `click` and
`set` take that name. Use `set` for sliders, number fields,
text fields, checkboxes, toggles, and combo boxes. When more than one control
has the same name, use `window=` and `role=` to narrow the list. The first
match has `index=0`. Step numbers in control names start at 1.
The Inspector describes a mixed Reverse selection in the checkbox's
`description`. `set` accepts `true` or `false` and applies it to every
selected clip.

`key`, `type`, `pointer`, and `scroll` send input to the main window.
Use `click` or `set` with `window=Visualizer` for the separate Visualizer
window. Its control positions are relative to that window.
`state` gives the position of the arrangement and of each clip.
`arrangement.rows` lists the rows from `top` in steps of `row_height`.
A row's `kind` is `group`, `track`, or `add`. Its `group` indexes
`song.lane_groups` from 1, or its `track` gives the 1-based track number.
`arrangement.tracks` lists only the track numbers.

`ui` lists only the controls on screen, and a folded panel lists none. To open
a panel, click the `Sounds`, `Inspector`, `Boards`, `Overview`, or `Tools`
switch of the status bar. To restore a maximised score, click
`Maximise the score` in the score toolbar. The data folder keeps the layout in
`layout.json`.

Mixer strips use `Track N mute`, `Track N EQ`, `Track N left output`, and
`Track N right output`, while Lane Group strips use `Group NAME mute`,
`Group NAME solo`, and `Inspect group NAME`. Arrangement headers keep
`Arrangement track N mute`, `Arrangement track N solo`, `Arrangement track N
pan`, `Collapse lane group NAME`, and `Expand lane group NAME`. Inspector
controls start with `Inspector track`, `Inspector group`, or `Inspector clip`.
`key key=K modifiers=["ctrl"]` opens the All commands list. Its search field is
`Find a command`.

A modal blocks the controls behind it, as it does for a person. Each reply
names the open modal and the open tool windows, and has the status line.

In `window="Effect Studio"`, use `Effect preset` and `Tail mode Trim`, `Tail
mode Wrap`, or `Tail mode Ring`. The five switchable bays expose power
switches: `Filter`, `Modulation`, `Echo`, `Robotize`, and `Reverb`. The six
bays expose these mode keys:

- `Filter mode LP12`, `LP24`, `BP12`, and `HP12`.
- `Modulation mode Chorus` and `Phaser`.
- `Echo ping-pong` (toggle).
- `Robotize mode Ring` and `Shift`.
- `Reverb space Room`, `Hall`, and `Plate`.
- `Distortion shape Warm`, `Acid`, `Fuzz`, and `Crush`.

## Keyboard focus

`state` and `ui` have a `focus` field. It identifies the control with keyboard
focus in the main window. It is `null` when no control there has focus. Use
it to check the Tab order: send `key key=Tab`, then read `focus`. A control
without an accessible name is not in `focus`.

`click` without `pointer=true` sends an accessibility action, and no pointer
moves. The driver then takes the focus from the control that had it, as a
pointer click on another control does. The control that you click keeps its
focus. The keys that follow thus go where they go for a person. For example,
Ctrl+Z after `click target="Follow"` undoes the song, and not the Step
synth board.

## Options

To open or focus the Options Utility window, click `Options`, or send Ctrl+,
through `key`. Use the `Audio`, `Workspace`, `Libraries`, `Visualizer`, and
`Updates` selectors to change pages. Use `set` with these labels:

- `Drive playback oversampling`: `2x` or `Off`.
- `Sample playback quality`: `High` or `Low`.
- `Playback buffer target`: `Automatic`, `20 ms`, or `40 ms`.
- `Preview level`: dB.
- `Mute previews`.
- `Lane height`: `20 px`, `30 px`, or `40 px`.
- `Starting module`.
- `Song dialog folder`.

In `window="Options"`, click `Apply`, `Cancel`, `Restore all defaults`, or
`Reload active options`. Apply uses the same validation, stopped-audio
condition, stale-draft check, persistence, and errors as for a person. Inspect
the disabled reasons and `status` after Apply. A direct change to a settings
file does not use the UI path.

With pending changes, Cancel, Escape, or close opens
`window="Discard changes?"`, with `Apply changes`, `Discard changes`, and
`Keep editing`.

To manage folders and providers, select the `Libraries` page inside
`window="Options"`:

- Its actions apply at once. With no pending preference draft edits, the footer
  shows `Close`. Closing Options lets an active scan continue.
- `Advanced scan settings` contains `Tempo for files without one`, used by Add
  library folder and Scan again.
- `Cancel library scan` cancels a scan.
- The provider picker is `Choose provider folder`. Its path choice stays a
  modal.

To check for application updates or manage the 4K Visualizer backdrop pack,
select the `Updates` page inside `window="Options"` (available in both Player
and Editor). Its actions and `Check for updates on startup` apply at once.

`state` lists the active preferences under `options`, separately from `song`,
with `options_revision`, `options_error`, `audio_apply_blocked_reason`, and
`playback_buffer`. The buffer text keeps the requested frames separate from the
observed callback frames and interval. The negotiated capacity is not
available.

## File choices

In agent mode, a file choice opens a **Choose path** modal in the window, instead
of the native dialog. Set its **Path** field and select **Confirm path**. A
person can also type the path. If the path is not valid, the modal stays open.
It shows an error under the field, such as "That file does not exist."
`state.path_prompt.error` has that text. It is `null` when there is no error.
If the song changes while an Open path choice shows collapsed, cancel that
choice and start Open again. The old choice keeps its path draft and cannot
replace the later edits.

## Security

The port accepts connections from this computer only. Each connection must
start with a session key. At each start, the application writes a new key to
`agent-PORT.key` in its data folder, and removes it on exit. The `agent`
command reads the key there. Thus it needs the same `MIXJAM_TECHNO_DATA_DIR` as
the application.

The key file uses the default permissions of the file system. The application
does not set a more restrictive access control list. Any user or program that
can read the key can control the window. It can also save files to a path that
it supplies. A request without the key cannot authenticate.
