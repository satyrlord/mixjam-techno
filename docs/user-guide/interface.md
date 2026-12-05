# Interface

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
