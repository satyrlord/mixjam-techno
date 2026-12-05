# Components: shared shell and controls

The shell and controls that the boards of
[Mixer, tool windows, and shared controls](components-boards.md) and the
tool windows share.

## Shared shell and controls

All tool windows and utility dialogs use the same shared hardware shell.
`ui/src/dialog.rs` owns the layout, position, resize, and open or collapsed
state of the shell. `ui/src/controls.rs` and `ui/src/controls/` own the shared
header controls, action buttons, rotary dials, sliders, switches, and value
entry. Tool bodies own values, validation, and actions. A tool must not add
another button renderer or a complete skin of its own. The same rules apply to
Help, task confirmations, and musical editors.

Secondary buttons use dark faces and cream text. Primary buttons use pale metal
and dark ink. Destructive actions have explicit names and the rust-red Danger
face. Tertiary buttons are for rare reversible actions, such as Restore all
defaults. They show underlined cream text, and get the dark face only on hover
or press. All roles use the same padding, label alignment, focus, hover,
pressed, and disabled behavior.

A help line under a control uses the 12-point text face in the help color of the
theme. It is quieter than the 13-point label. It is 2 points below its control,
with more space before the next group. Enabled button labels keep a contrast of
4.5:1 or more at rest, on hover, and when pressed. This includes the highlights
and shading of the material. Disabled controls tell why they are not available.
Keep accessible names, numeric values, ranges, selected states, and keyboard
actions.

Dials have up to three sizes by importance: large (40 to 44 points) for the
main values of a bay, medium (28 to 36 points), and small (16 points) for trims
and Mixer sends. The sizes are the same in all themes.

Rotaries share 150 logical points of drag travel for the full range, at every
size.
Accumulate the unrounded movement. Apply the Shift fine adjustment only to new
movement. Stop the change of a value when the pointer stops. Use each wheel
event once. Keep reset, exact entry, arrow keys, Home/End, and accessible
numeric actions. Parameter definitions keep logarithmic mapping and discrete
choices. Display rounding never changes a draft.

Tempo choices use the stepped tempo slider: one notch per supported tempo at
even spacing, and a metal cap. The slider snaps to the nearest notch on
press, drag, wheel, arrow keys, Home/End, and accessible numeric actions.
Arrow keys keep focus. The compact form, in the top bar and Step synth, reads
the value at its right end. The form in Time Stretcher labels every notch.

Keep status inside the shared shell, with error text and recovery actions where
necessary. Long feedback wraps or scrolls. Keep the full tooltip and accessible
status. Help actions stay available after collapse. The main workspace and Mixer
do not use the shell of the tool windows and dialogs.
