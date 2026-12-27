# Interface review

Use the [visual contract](../../../docs/DESIGN.md) and the component page
for the affected view. For interface text, also use [PROSE.md](PROSE.md).

## Purpose of each element

1. Identify the task and the state that the user must recognize.
   Completion criterion: You can name the control, action, or value at risk.
2. Compare the element across the relevant states and themes.
   Trace the displayed value to its source. A single image cannot prove that
   an indicator never changes.
   Completion criterion: You know what the element communicates or which
   state you still need to inspect.
3. Check what the user loses without the element.
   Completion criterion: Each proposed cut preserves the design contract,
   accessible names, keyboard focus, and cues for interaction.

| Candidate | Evidence for a correction | Reason to keep it |
| --- | --- | --- |
| Status lamp or badge | A fixed green dot suggests that an offline device is ready. | A pedal lamp shows the active state. |
| Accent bar or outline | An unrelated stripe looks like the selection mark on every row. | Aero and Vintage use bars on Mastering chips to identify pedal families. |
| Extra panel or label | A second frame repeats the same title and clips a value at minimum width. | A panel groups controls that share a unit or state. |
| Empty view | A welcome message hides the available recovery action. | The text explains why the list is empty and names an available action. |

If color is the only cue, check for a missing label, shape, or symbol.
Do not remove the last cue. Do not invent a command to fill an empty view.

## Verification after a native UI edit

1. Follow the UI verification procedure in
   [Audio and UI verification](../../../docs/development/verification.md).
   Completion criterion: You inspected the affected release captures at each
   required window size.
2. Check the affected controls separately with the keyboard and accessibility
   tree.
   Completion criterion: The controls retain their names, states, and actions.
   Report any interaction that you could not verify.
