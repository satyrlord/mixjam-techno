# Components: Mixer, tool windows, and FX returns

## Mixer

In Vintage, Mixer uses compact ivory strips in a graphite surround. Studio and
Aero paint strips in their theme surfaces. Track identity and gain are first in
the hierarchy. Strips show only for occupied tracks. Track and Master strips are
108 points wide. Master stays outside the horizontal track scroller, and the
scroller keeps its scroll bar visible. Track numbers, sound summaries, dB gain
values, pan descriptions, and output state stay grouped in each strip. A track
with several different sounds shows the first sound to play, then "+N" for the
others. Hover lists all names. Narrow strips keep the visible tracks without
larger controls.

L/R routing uses small named toggle buttons with live enabled indicators. Two
rows of buttons are at the foot of a track strip:

- The upper row: a 26 by 24-point EQ button, Mute, and Solo. The EQ button
  fills amber while the EQ, drive, compressor, or ducker is on. It also fills
  amber when width, bass mono, or filter settings differ from defaults.
- The lower row: polarity, L, and R.

The status line under pan tells why a track is silent. The order is Muted, then
No output (both L and R off), then Solo elsewhere.

Gain runs from negative infinity (silence) to +12 dB, with 0 dB at unity.
Negative dB attenuates the signal. The label and initial entry text show one
decimal place. A typed value can specify more precision. Focus without an
edit preserves the saved amplitude and the audio. Relative increases must leave
silence and raise very quiet positive gains. A saved gain below -96 dB must
not become silent when it increases.

Master uses the same dB presentation and stays outside the scroller. Its name
uses the heading face at the 15-point section size, so it ranks above the
13-point track names. Its summary line gives the pedalboard state: Bypassed, No
pedals on, or the count of pedals that are on. In place of pan and routing,
Master shows the master meter:

- the Mastering true-peak bar (-24 to 0 dBTP, with peak hold and the -1 dBTP
  line),
- the highest true peak of the playback in dBTP,
- the OVER lamp.

The lamp shares its latch with Mastering. A click on either clears it. Under
the meter sits an 80 by 24-point Bypass button, aligned with the return-strip
Edit buttons. Like M, S, L, and R, it shows a lamp bar over its label. The lamp
lights and the face fills amber while the master pedalboard is on bypass. A
Mastering board on bypass draws at 45% opacity and stays usable.

### Channel Strip window

The `Track N EQ` window uses the Utility palette and the shared instrument
painters. Its header selects the track, shows the processing states, and
resets the EQ. The next row shows the 20 Hz to 20 kHz EQ response and the
static Drive transfer curve. It also shows separate gain-reduction histories
for the compressor and ducker. The Inspector uses the same EQ response painter.

The EQ bay groups its dials by band in signal order and has a cut slope
selector. Under it, Drive, Compressor & Stereo, and Filter & Ducker group
the other dials. The stereo and filter controls have no power switch. The
ducker key steps over the track that the window shows. Powered sections
disable their dials while off.

The body is 736 by 500 points. It fits by default at 960 by 720 points.
Scroll bars keep the controls reachable when the user makes the window smaller.

### Sends and returns

Four send knobs sit below the gain rail of each track. After the tracks, four
return strips hold the FX bus return levels, input switches, limiter switches,
and Edit buttons. Edit opens the selected bus on the FX returns board.

While an automation lane sets a send or a pan, a thin ring marks its knob or
slider. The lane pan knob uses the same mark.

### Gain taper

The rail uses a piecewise dB taper. From bottom to top, its normalized knots
are:

| Position | Level |
| --- | --- |
| 0 | silence |
| 0.08 | -60 dB |
| 0.16 | -36 dB |
| 0.28 | -24 dB |
| 0.46 | -12 dB |
| 0.70 | 0 dB (unity) |
| 1 | +12 dB |

The bottom segment maps linear amplitude to exact zero. The other segments
interpolate in dB. Thus 72% of the travel serves -24 through +12 dB. The scale
marks useful values and does not spread very quiet settings over most of the
rail. Its labels are +12, 0, −12, −24, and −inf, with the minus sign U+2212
and no tick marks. A tick before a minus sign reads as a second minus. The 0
label sits left of the rail, beside the Unity button. These knots record the
current implementation, not a universal DAW taper.

### Strip controls

The small Unity button is at the 0 dB gain mark. The small Center button
resets pan at the midpoint of its rail. A separate slashed-circle button
reverses the polarity of both channels. Amber means inverted, and its checked
state has a name. Polarity stays independent of gain and pan, even at silence.
Unity does not change it. Pan keeps a readable left, center, or right value.
Every control has an accessible name for its track. Master has its own gain
labels. The header is the top row of the lower panel. Control tooltips and the
Help window explain silence, unity, attenuation, and independent polarity.

`src/ui/mixer/material.rs` paints the Vintage ivory and graphite materials
and the 24 by 32-pixel fader cap in code. Each material is a seeded tile of
fine grain about one 8-bit level deep, with a faint warm and cool speckle.
The cap is a dark machined block lit from the upper left, with three ridges
above and three below a bright ivory indicator stripe. All text, values,
rails, ticks, reset buttons, polarity, routing, focus, and hover stay native.
Paint one texel per physical pixel with aligned bounds. Tile the materials.
Do not change the size of a texture at runtime.

Native mixer buttons use Mixer Face at rest and the shared Raised on hover.
Keyboard focus changes their one-point border to Mixer Amber. It also adds a
two-point Mixer Ink ring, because amber alone is not legible on ivory. The
gain rail, pan rail, and value field show the same ink ring or a cream edge.
Each 28 by 24-point Mixer M/S/L/R button pairs its letter with a 12 by
2-point indicator bar. It uses Accent when on and Muted when off. Arrangement
lane headers keep small square M and S switches that fill Coral and Accent
when on, plus a small pan knob. Both expose the same checked state and an
on/off tooltip for the track. Lane controls show keyboard focus. A lane edit
requests a repaint, so that the mixer refreshes even if the pointer stops. Pan
stays independent of L/R.

The empty Mixer shows one instruction that tells how to add a sound to the
arrangement. The frontend sends edits to the application layer. Visual
changes keep those commands.

## Mastering board and Deep Edit

The compact Mastering board docks Input at the left and Output at the right so
it fits the minimum window size of 960 by 720. Its pedal cards scroll between
those units. A card shows its main dials, power switch, live gain-reduction
readout (including 3-band L/M/H bars on Multiband), and Edit. The signal-order
strip scrolls to a card on click and opens its editor on double-click. The
floating Mastering deep edit window uses the shared shell and gives each pedal
access to its full set of controls. Both Deep Edit windows take the size of
their controls, with no resize handles or scroll bars. On a small screen, they
extend past its edge. Its dial grid uses compact dials, and the Tape speed dial
there has the same compact face as its neighbors. To open Mastering deep edit,
click `Edit` on a card, click the `Booster EQ` 10-band mini-curve, or
double-click a signal-order chip. Press `Alt+Left` or `Alt+Right` to step
between pedals. Each bay offers `Reset`, and a fixed `Master telemetry` column
shows live meters. Help (`?`) opens beside the window. Curves show the current
settings: saturation transfer curves and 20 Hz to 20 kHz EQ magnitude response
curves (`Booster EQ`, `Trim EQ`, and `Lift EQ`). Live scopes show playback: GR
history, 3-band GR, and a rotated M/S stereo vectorscope with phase correlation.

Each pedal paints its own procedural hardware motif and scoped knob caps.
[Colors](colors.md#mastering-board-and-fx-rack) lists all 13 pedal motifs and
their knob styles. Studio paints them as matte color blocks, Aero as molded
plastic, and Vintage as 3D brushed metal. All three themes use the same layout
and controls.

## FX returns board and Deep Edit

Four compact cards, each 228 points high, fit side by side on a Marine board in
a 960-point window. At the lower panel's default height the cards fit the
board's height, with no vertical scroll bar. If other panels reduce the room,
the row scrolls horizontally. From top to bottom, each card has these rows:

1. The header places the bus name and In at the left, and S, Lim, and Edit at
   the right. In, S, and Lim are the quiet bus switches, with the same labels,
   lamps, and struck-off state. Edit opens the bus in the floating FX Deep Edit
   window. Its width follows its label, so the full word shows.
2. The effect and preset selectors, at about 34% and 66% of the width. The
   effect shows its short name, such as Delay.
3. Up to four main dials in equal columns, at most 76 points each. Each value
   window keeps 4 points from its neighbors. When a value does not fit its
   window, kilohertz shortens to "k", such as "7.80k". If it still overflows,
   the window drops the space before the unit, such as "12.0dB". In Sync mode,
   the delay's time dial steps through the note lengths, and the note length
   sits in the value row.
4. The return meters and Clear tail, 26 points high. The meter has lanes with
   8.5-point letters. L and R show peaks from -48 to 0 dBFS, with breaks at
   -24 and -12 dB. D shows the ducker's gain reduction. The D lane shows only
   while the bus's duck amount is above zero. A silent lane still shows its
   track. The right end shows the limiter's gain reduction, or a dot that
   lights while the tail rings.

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

The `816x544` / `816x624` FX deep edit window uses the fixed shared shell with
color-coded `FX 1`–`FX 4` tabs (`Alt+1`–`Alt+4`), a tail pill (`Tail: Active`,
`Tail: Idle`, or `No tail`), a single `Active` switch, `Solo`, `Limiter`,
`Reset`, `Clear tail`, a timed `"Ctrl+Z to undo"` cue, and `?` help. A
collapsible `Post-Limiter Ducker` bay opens by default when viewport height is
at least 760 points. Inactive or bypassed bays show `BYPASSED` or `INACTIVE`
tags. Each effect shows its scope:

- Emberform Drive: transfer curve,
- Echoform Delay: stereo repeat preview,
- Aetherform Reverb: Decay & Space scope.

The Reverb scope shows the pre-delay and the bass, middle, and treble decay
curves. Its footer gives the plotted time range and the decay times. A separate
plot shows the left-channel early reflections after the pre-delay. The bus
buttons select the controls and meters for that bus. Link L/R pairs Echoform's
left and right delay times in both Free and Sync modes.

## Shared shell and controls

All tool windows and utility dialogs use the same shared hardware shell.
`src/ui/dialog.rs` owns the layout, position, resize, and open or collapsed
state of the shell. `src/ui/controls.rs` and `src/ui/controls/` own the shared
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

Rotaries share 150 logical points of drag travel for the full range.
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
