# Interface

## Player

MixJam Techno starts in Player. Select **Load**, press **Ctrl+O**, or drop a
`.mix` or `.mixjam` file on the window. **Recent files** lists up to ten
recent songs. New songs join at the top, and a song that you open keeps its
row. Each row shows the song name and the last two folders of its path; hold
the pointer over a row for the whole path. The list hides missing files.
Click a row once to select it. Double-click a row to load the song and
start playback. The dot marks the loaded song. Double-click that row to
play from 00:00 without reopening the file, even if playback is paused.

- **Add** puts one or more songs on the list without opening them. The list
  keeps the ten most recent entries.
- **Remove** removes the selected song from the list. If no row is selected,
  the list stays as it is. Press **Esc** to clear the selection.
- **Clear** empties the list. Removing or clearing entries leaves the files
  on disk and keeps the current song playing.
- For ten seconds after Remove or Clear, select **Undo** or press **Ctrl+Z**
  to put the songs back.

The display shows the song title. If the file has a different name, the
display also shows the file name when there is space. Hold the pointer over
a shortened file name to see the full name.

Select the lit **Play** key or press **Space** to start or pause. The two
**1 bar** keys move back or forward by one bar. Use the slider below the
title to seek. Hold the pointer over it to see the time and bar at that
point. The outer transport keys select the previous and next song in the
list. Previous restarts the song after its first 3 seconds. Playback ignores
the loop saved in the Editor. At the end of a song, the Player opens and
plays the next song in the list. After the last song, it stops at the start
of that song.

**Gain** controls the Limiter at the end of the mix. It stays on even when
you bypass Mastering. Each song opens at its saved Gain. Drag left to reduce
the level or all the way left to mute. The default is 0 dB and the maximum
is +12 dB. Keep the device volume low when you increase Gain.

Player leaves the file unchanged. Loading another song drops your adjustment.
Select **Edit** to keep it as one change in the Editor. **Undo** restores
the original Gain. Saving or exporting uses the current Gain.

| Key | Action |
| --- | --- |
| Space | Play or pause. |
| Enter | Play the focused playlist row from the start. |
| Left, Right | Move one bar back or forward. |
| Home, End | Go to the start or the end of the song. |
| Up, Down | Change Limiter Gain in steps of 1 dB. |
| Page Up, Page Down | Load the previous or next song. |
| Ctrl+O | Open a song. |
| Ctrl+Z | Undo the last Remove or Clear. |

An error appears in a strip under the transport; select **Dismiss** to hide
it. If samples are missing, the strip says how many. Select **Find samples**
to open the Editor with Libraries.

The two needles show left and right levels. **Spectrum** shows low frequencies
on the left and high frequencies on the right. The bright marks briefly hold
the peaks. Select **Visualizer** on that panel to open or close the full
Visualizer. The Player spectrum stays live in both cases. Enlarge the window
to give the title, seek slider and spectrum more space. The transport keys
keep their size.

Use the theme menu beside **Load** to switch between Studio, Aero, and
Vintage. The setting applies immediately to Player and the Editor and stays
for the next start.

Select **Edit** to open the Editor. The song continues to play while the
libraries load in the background. A paused song keeps its position. You
can edit the arrangement, use the mixer and play the song's samples
immediately. The **Sounds** panel shows the progress. Select **Cancel scan**
to keep the current sounds and edits. To change the library folders, wait
for loading to finish or cancel it first.

In the Editor, use **Gain** on the **Limiter** in **Mastering**. During
playback or after you move the playhead, the saved loop stays off until
you select **Loop**,
stop playback, or reach the end of the song.

The Editor can find missing WAV files during the scan. The current playback
keeps its original audio. Play again or seek to hear the updated sources.
With no song loaded, **Edit** opens an empty mix. If loading finishes
without any sounds, the **Sample libraries** window opens.

Select **Player** on the Editor status bar to return to the compact window.
The current song keeps playing at the same volume. A paused song stays
paused. An active loop plays through its end and continues into the rest of
the song. The saved loop stays in the project. Player stops sample previews
and clears temporary FX solos.

If you have unsaved changes, choose one of these actions.

- **Save changes** saves the song and continues playback in Player.
- **Discard changes** loads the saved file. Playback switches to the saved
  version at the current bar and beat. If that position is past the end,
  playback stops. If the file cannot open, the Editor keeps your changes.
  Discarding a new mix that has no file returns to an empty Player.
- **Cancel** keeps the Editor open with your changes.

Returning to Player clears Undo and Redo and keeps only the song's samples.
Select **Edit** again to load the full libraries.

## Themes

The application has three themes:

- **Studio**, the default: a flat, dark workspace with graphite hardware on
  the transport, Mixer, and some boards and tool windows.
- **Aero**: colorful cobalt and aqua plastic.
- **Vintage**: dark rack cabinets, brushed olive-sage plates, slotted corner
  screws, and ivory mixer strips.

To change the theme, use **Theme** on the **Workspace** page of
[Options](options.md#options). The themes share the workspace layout,
features, and keyboard order. Control placement within a board or tool can
vary. Titles are uppercase in all themes.
[DESIGN.md](../DESIGN.md) is the visual contract.

The title, the window, the taskbar, and the Windows executable use the tribal
mask icon. [The icon assets](../../assets/app/README.md) give its source and
the steps to make it again.

## Top bar and score toolbar

The top bar holds these items:

- The brand.
- The song name. An asterisk shows that the song has unsaved changes. Below a
  short name, the song length shows in bars and minutes.
- The transport, with the recording track beside Record.
- The position readout, in minutes and seconds. To see the bar and the beat,
  put the pointer on the readout. A wide window also shows them beside it.
- The tempo.
- Undo, Redo, and Help.

The full song name always shows. A long name wraps onto two lines or uses
smaller text. In a narrow window, the transport buttons become narrower to
make room.

Help, or **F1**, opens the manual. The first page lists the shortcuts. To
read about a part of the application, select it in the list at the left. In
the list, the up and down arrow keys change the page. Page Up, Page Down,
Home, and End scroll the page. Press **F1** again to close Help. The Help
button of a tool or a board opens only its own page, beside the tool.

The score toolbar above the lanes holds the Automation menu, Follow, Sections,
Zoom, and Maximise. Maximise, or **F**, hides the tool rail,
the Sounds panel, the Inspector, and the lower panel. The score then fills the
window. To show the panels again, press **F** again. You can also select the
**Tools**, **Boards**, **Sounds**, or **Inspector** switch in the status bar.

## Tool rail and lower panel

The tool rail at the left has six groups. Each tool shows its name under its
icon.

| Group | Tools |
| --- | --- |
| File | New, Open, Save, Save as, Import, Export |
| Clips | Erase, Delete |
| Mix | Mixer, Mastering, FX returns, Step synth: the boards of the lower panel |
| Sound | Edit, Stretch, Effects: the windows that make a new sample |
| Library | Review (Album Review) |
| View | Visualizer |

To see the window and the shortcut of a tool, put the pointer on it. In a
shorter window, the rail makes its tools smaller and uses lines, not headings,
between the groups. If the rail does not fit the window, turn the mouse wheel
over it to scroll it.

To shrink the rail to icons, select the double chevron at the top of the rail.
You can also select the **Tools** switch at the right of the status bar. Do the
same step again to show the names.

Mixer, Mastering, FX returns, and Step synth share the lower panel. The name
of the board that shows is at the start of the top row of the panel. To show a
board, select its button in the tool rail. If that board already shows, the
button folds the panel.

The **Boards** switch in the status bar also folds the lower panel. To open the
panel again, select **Boards** again, or select a board in the rail.

## Recent files

To open a recent song, select the clock with an arrow at the
left end of the status bar, or press **Ctrl+Shift+O**. The Recent files list
shows the last ten MIXJAM and MIX songs that you opened or saved, the newest
first.
Each row shows the file name and its folder.

Select a row to open the song. If the song that is open has unsaved changes,
the application asks you to save them first.

A row that shows **File not found** is not available. Its file was moved,
renamed, or deleted, or its drive is not connected. **Clear list** empties the
list. It does not delete files. To close the list, press Esc.

A song goes into the list when you open it, save it, or save it with **Save
As**.

## Command list

To open the command list, press **Ctrl+K**. You can also select the magnifier
beside the Options gear at the left end of the status bar. The list holds all
that the application can do:

- The tools of the rail.
- Recent files, Options, and Help.
- Playback, Undo, Redo, and the other edits.
- Maximise.
- The panel switches of the status bar.
- Each automation lane.

All commands show in their groups before you type. Each command shows a
one-line description, and its shortcut shows at the right. A dot marks a tool,
a panel, or a lane that is on.

To use the list:

1. Type words to make the list shorter.
2. Press Up or Down to move through the list.
3. Press Enter, or click a command, to run it.
4. To close the list, press Esc.
