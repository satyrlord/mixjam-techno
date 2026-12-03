# Components: actions, rail, and Sounds panel

## Contents

These parts have their own page,
[Components: command list and status
bar](components-commands-and-status.md):

- [Command list](components-commands-and-status.md#command-list)
- [Status bar](components-commands-and-status.md#status-bar)

## Actions and transport

An active workspace action button uses Accent with On light text. An inactive
one uses Raised with Text. Undo and Redo use transparent PNG arrow icons from
the shared artwork cache. Their tooltips and accessibility labels give the
action names. Help uses its own ringed question-mark PNG, with Help as its
accessibility label. Tooltips name each action with its window or shortcut.
Accessible names stay short.

In Studio, the top bar paints a coated hardware panel at the same 64-point
height, with a vertical groove between the brand and the transport. The
position readout sits in a recessed glass display in the Value font, with bar
and beat beside it when wide. Transport controls and header action buttons
(Undo, Redo, Help) use frosted hardware keys. Play / pause (Space) is lit
lime; Loop lights lime when active; Record shows a coral dot when idle and
lights coral with dark ink while recording.

In Aero and Vintage, an active transport or action control uses Accent or raised
hover fills, and while Record is on it shows a coral circle with a Text ring.
The Export icon in the tool rail has the tooltip "Export the song as a stereo
WAV". Play / pause (Space) stays prominent in the transport. The symbols are
native geometry that the application paints. They have tooltips and accessible
action names.

## Library loading

A library scan shows Legend status text above a recessed dark progress rail.
The Sample libraries tool window holds them. While the application lists the
files, a segment in the selection color moves along the rail. When the total is
known, the fill shows the completed fraction. The Cancel library scan button
sits beside the rail. The rail fits the available space and is 80 to 300
points wide. The text never overlaps the fill.

## Tool rail

The rail at the left uses the Utility hardware chassis finish. In Vintage it
paints an olive-sage anodized panel with machined bevels. The workspace accent
marks active tools and focus: lime in Studio and Aero, modular orange in
Vintage.

The rail has two widths:

- With names (the default), it is 84 points wide. Each tool is a 68 by
  42-point target. The center of its 20-point icon is 14 points below the top.
  A 10.5-point name under the icon ends 4 points above the bottom.
- With icons only, it is 64 points wide, with 48 by 30-point targets.

Every name prints at the same size. If a name is too long for that size, the
rail shows a shorter name: Album Review shows "Review". The tooltip,
accessible name, and window title keep the full name. The tools stack with no
gap between them.

A double-chevron switch at the right of the first heading changes the width.
Without headings (icons only, or compact), the switch has its own row at the
top. The Tools switch in the status bar does the same.

The `rail_keys` role of the theme sets the tool faces. On Vintage, every tool
rests on a dark key face. On Studio and Aero, a tool is bare until hover or
press shows its face. An active tool keeps its face and adds a 2-point accent
bar at the left in every theme. A bare tool has the bar at the edge of the
target. A key has the bar 2 points inside its border. An accent outline means
keyboard focus only. The icon of an active tool also takes the accent. Its
name brightens to Text, as it does under the pointer.

Six groups run from top to bottom:

| Group | Tools |
| --- | --- |
| File | New, Open, Save, Save as, Import, Export |
| Clips | Erase, Delete |
| Mix | Mixer, Mastering, FX returns, Step synth: the boards of the lower panel |
| Sound | Edit, Stretch, Effects: the windows that write a new sample |
| Library | Album Review |
| View | Visualizer |

Edit opens the Sample Editor, Stretch opens the Time Stretcher, and Effects
opens Effect Studio. With names, each group has an uppercase 10-point muted
heading with 0.6-point letter spacing. A heading has 12 points of space above
it (4 above the first heading) and 6 points below it. With icons only,
recessed separators divide the groups. The rail holds only the tools. Recent
files, Options, and All commands start the status bar.

If the window is too short for every tool under its heading, the rail becomes
compact. The names stay. The targets shrink to 68 by 34 points. The icon
center is 11 points below the top, and the name is 1.5 points above the bottom.
Separators replace the headings, each centered in a 10-point gap. This form
fits every tool in a 768-point window. In a shorter window, the rail scrolls
with the mouse wheel, or to keep the tool with keyboard focus visible. An
engraved line marks each edge past which more tools lie. The rail icons paint
one texel per physical pixel. The narrow rail chassis uses the same procedural
panel without corner screws.

The musical tools toggle their open state. Erase toggles its editing mode.
Active toggles expose their selected state to accessibility. A collapsed
window stays active until it closes. The file commands and Delete are one-shot
actions.

## Sounds panel

The Sounds panel lists the library below the score, from the tool rail to the
right edge of the window. A wider window thus shows more sounds at once. From
the top, it holds:

1. One header row: the painted Sounds title, a muted count ("N of total"), the
   search field, the library, category, and sort menus, the sort direction
   arrow, and the fold chevron at the right. The search field takes the width
   that is left, from 100 to 320 points. The library menu shows all its rows
   and does not scroll. Long category names wrap in the category menu.
2. The category chips, in one row.
3. The sound list.

Chips are 22 points high: a 6-point square in the category color before a
12-point name. An unselected chip uses Panel fill, Muted text, and a Hover
border. The chosen chip uses Hover fill, Text, and a Muted border. In a narrow
window, the chip row scrolls sideways.

Drag the top divider to change the height. A centered grip marks the divider.
The panel is 288 points high when first opened, which holds four sounds in each
column. It is never less than 184 points, and a drag leaves the score 255
points. The panel keeps its height for the current session.

The sort menu orders the filtered sounds by library order, name, length, BPM,
or category. The arrow beside it reverses the sort direction and exposes the
current direction as an accessible value. Equal sort keys keep library order
in either direction. Sort order and direction are view state for the current
session.

Each sound is a 200 by 44-point tile with a 20% category tint and 4-point
gaps. The tiles fill each column from the top, and the columns go from left to
right. The panel height sets the number of tiles in a column. The list scrolls
sideways, also with the mouse wheel. The whole tile carries the tint, and
there is no category dot. The tile shows:

- the name, on one line,
- below it, the category and bar count at 90% Text. If space is short, only
  the bar count shows.
- at the right, a 68 by 30-point waveform.

Hover or selection uses the Tile hover fill. Selection adds a one-point border
in the category color. One tooltip groups these facts:

- the full name, product, category, and code,
- sample IDs and source tempo,
- nominal bars and actual audio duration,
- frames, rate, and channels,
- the WAV path, when available.

Nominal bars and audio duration stay separate facts.

The waveform shows the lowest and highest sample of the sound per point, in
its category color. Its scale follows the peak of the sound. It sits over a
center line in the category color at 45% opacity. If the waveform has no data
yet, or the application cannot read the file, the tile shows only the center
line. The list draws only the columns on screen, and only those tiles request
waveforms.

The list is one Tab stop. While it has focus, an Accent outline marks the
current sound. If the list shows no current sound, the outline marks the list
itself. Up and Down move one sound, and Left and Right one column. Page Up and
Page Down move by the sounds in view, and Home and End go to the ends. Enter
places the current sound on the recording track at the playhead. Delete removes
the selected clips, as it does when no control has focus. A click selects a
sound for placement. A double-click previews it. A drag carries the sound to a
lane.

The panel is the only sound list of the library. If the Starting module is
Sounds, the application starts with the panel open and the lower panel folded.
The folded panel is a 28-point bar with a chevron and SOUNDS. A click anywhere
on the bar opens the panel. If a board leaves the score no room for the bar,
the bar hides, and the Sounds switch of the status bar still opens the panel. A
maximised score hides both.
