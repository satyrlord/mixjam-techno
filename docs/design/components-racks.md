# Components: Mastering board and FX returns

These racks use the [shared shell and
controls](components-boards.md#shared-shell-and-controls) of the Mixer page.

## Mastering board and Deep Edit

The compact Mastering board docks Input at the left and Output at the right so
it fits the minimum window size of 960 by 720. In Studio, the board sits on a
graphite hardware panel with horizontal mounting rails, bay divider grooves,
and a recessed signal-order strip. Aero and Vintage keep the Indigo board. Its
pedal cards scroll between those units. A card shows its main dials, power
switch, live gain-reduction readout (including 3-band L/M/H bars on
Multiband), and Edit. The signal-order strip scrolls to a card on click and
opens its editor on double-click. The floating Mastering deep edit window uses
the shared shell and gives each pedal access to its full set of controls. Both
Deep Edit windows take the size of their controls, with no resize handles or
scroll bars. On a small screen, they extend past its edge. Its dial grid uses
compact dials, and the Tape speed dial there has the same compact face as its
neighbors. To open Mastering deep edit, click `Edit` on a card, click the
`Booster EQ` 10-band mini-curve, or double-click a signal-order chip. Press
`Alt+Left` or `Alt+Right` to step between pedals. Each bay offers `Reset`, and
a fixed `Master telemetry` column shows live meters. Help (`?`) opens beside the
window. Curves show the current settings: saturation transfer curves and 20 Hz
to 20 kHz EQ magnitude response curves (`Booster EQ`, `Trim EQ`, and `Lift EQ`).
Live scopes show playback: GR history, 3-band GR, and a rotated M/S stereo
vectorscope with phase correlation. In Studio, Mastering deep edit uses a
graphite hardware shell, stripe-free enamel chain ribbon, shaded enamel bays
with shared dial readout strips, frosted keys (amber `Bypass all` when active),
recessed glass scopes, and a unified `Master telemetry` glass display.

Each pedal paints its own procedural hardware motif and scoped knob caps.
[Colors](colors.md#mastering-board-and-fx-rack) lists all 13 pedal motifs and
their knob styles. In Studio, the pedal cards and signal-order chips have
shaded enamel faces and cast shadows. Cards use spun knobs, shared dial
readout strips, frosted keys, and lime and amber LEDs. The Input and Output
units sit in recessed bays and show their meters under glass. Aero keeps
molded plastic and Vintage keeps 3D brushed metal. All three themes use the
same layout and controls.

## FX returns board and Deep Edit

Four compact cards, each 228 points high, fit side by side in a 960-point
window. In Studio, the cards sit between horizontal rails and vertical grooves
on a graphite hardware panel. Populated Studio cards have upper-left light,
cast shadows, spun knobs with their unit cap colors, frosted keys, and recessed
glass displays. Empty slots sink into the panel. Aero and Vintage keep the
Marine board. At the lower panel's default height the cards fit with no
vertical scroll bar. If other panels reduce the room, the row scrolls
horizontally. From top to bottom, each card has these rows:

1. The header places the bus name and In at the left, and S, Lim, and Edit at
   the right. In, S, and Lim are the quiet bus switches, with the same labels,
   lamps, and struck-off state. Edit opens the bus in the floating FX Deep Edit
   window. Its width follows its label, so the full word shows.
2. The effect and preset selectors, at about 34% and 66% of the width. The
   effect shows its short name, such as Delay.
3. Up to four main dials in equal columns, at most 76 points each. Studio puts
   the whole value row under one glass strip. Each value control keeps 4 points
   from its neighbors. If a value does not fit, kilohertz shortens to "k",
   such as "7.80k". If it still overflows, the control drops the space before
   the unit, such as "12.0dB". In Sync mode, the delay's time dial steps
   through the note lengths and the value row includes a note-length selector.
4. The return meters and Clear tail, 26 points high. The meter has lanes with
   8.5-point letters. L and R show peaks from -48 to 0 dBFS, with breaks at
   -24 and -12 dB. D shows the ducker's gain reduction. The D lane shows only
   while the bus's duck amount is above zero. A silent lane still shows its
   track. The right end shows the limiter's gain reduction, or a dot that
   lights while the tail rings. In Studio, near-full peaks and gain reduction
   show in amber. The tail lamp stays under the meter's glass.

The board toolbar also provides Clear all FX tails. Each effect paints its own
procedural motif and scoped knob caps (see
[Colors](colors.md#mastering-board-and-fx-rack)):

- Echoform Delay: dual rounded delay sub-bays with a center bridge, on navy
  and cyan.
- Aetherform Reverb: a cosmic nebula starfield on indigo and violet.
- Emberform Drive: a stepped drive rail on crimson and amber.
- Empty slot: a beveled, recessed empty bay that holds one key for each
  effect, each with the lamp color of its pedal. An empty bus shows no
  dials or meter, and its Input, Solo (`S`), Limiter, and Edit are off.

An inactive or empty unit dims its enclosure. A choice of four options or fewer
uses a strip of keys, with the chosen key lit in the pedal's accent. A longer
list uses a menu.

The `816x544` / `816x624` FX deep edit window uses the fixed shared shell
(graphite hardware panel in Studio) with `FX 1`–`FX 4` tabs (`Alt+1`–`Alt+4`),
a tail indicator (`Tail: Active`, `Tail: Idle`, or `No tail`), a single
`Active` switch, `Solo`, `Limiter`, `Reset`, `Clear tail`, a timed
`"Ctrl+Z to undo"` cue, and `?` help. In Studio, frosted tabs without top
stripes light lime on the open bus, the return meters and tail readout share
one recessed glass display, and dial rows share readout strips. Studio also
uses recessed glass for the scopes, a rule above the Reverb early reflections,
and shadows under raised enamel bays. Aero and Vintage tabs keep color
accents. Dials size by importance across all themes. A collapsible
`Post-Limiter Ducker` bay opens by default when viewport height is at least 760
points. Inactive or bypassed bays show `BYPASSED` or `INACTIVE` tags. Each
effect shows its own scope:

- Emberform Drive: transfer curve,
- Echoform Delay: stereo repeat preview,
- Aetherform Reverb: Decay & Space scope.

The Reverb scope shows the pre-delay and the bass, middle, and treble decay
curves. Its footer gives the plotted time range and the decay times. A separate
plot shows the left-channel early reflections after the pre-delay. The bus
buttons select the controls and meters for that bus. Link L/R pairs Echoform's
left and right delay times in both Free and Sync modes.
