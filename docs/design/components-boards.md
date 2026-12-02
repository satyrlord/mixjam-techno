# Components: Mixer, tool windows, and shared controls

## Mixer

In Vintage, Mixer uses compact ivory strips in a graphite surround. Studio uses
raised hardware panels with recessed displays, while Aero uses its theme
surfaces. Track identity and gain are first in the hierarchy. Strips show only
for occupied tracks. Track and Master strips are 108 points wide. Master stays
outside the horizontal track scroller, and the scroller keeps its scroll bar
visible. Track numbers, sound summaries, dB gain values, pan descriptions, and
output state stay grouped in each strip. In Studio, lane number, dB value, and
sound summary share one header display recess, and the status text sits in its
own display recess. A track with several different sounds shows the first sound
to play, then "+N" for the others. Hover lists all names. Narrow strips keep the
visible tracks without larger controls.

L/R routing uses small named toggle buttons with live enabled indicators. Two
rows of buttons sit at the foot of a track strip:

- The upper row: EQ, Mute, and Solo. In Studio, keys use a 28 by 18-point grid
  where EQ and Solo light lime and Mute lights amber. Elsewhere, the 26 by
  24-point EQ button fills amber while track EQ, drive, compressor, ducker, or
  filter is on or width or bass mono differs from default.
- The lower row: polarity invert (amber when inverted), L, and R (lime when
  enabled in Studio).

The status line under pan tells why a track is silent. The order is Muted, then
No output (both L and R off), then Solo elsewhere.

Gain runs from negative infinity (silence) to +12 dB, with 0 dB at unity.
Negative dB attenuates the signal. The label and initial entry text show one
decimal place. A typed value can specify more precision. Focus without an
edit preserves the saved amplitude and the audio. Relative increases must leave
silence and raise very quiet positive gains. A saved gain below -96 dB must
not become silent when it increases.

Master uses the same dB presentation and stays outside the scroller. In Aero and
Vintage, its name uses the heading face at the 15-point section size, so it
ranks above the 13-point track names; in Studio, it shares the unified display
recess in lime. Its summary line gives the pedalboard state: Bypassed, No
pedals on, or the count of pedals that are on. In place of pan and routing,
Master shows the master meter:

- the Mastering true-peak bar (-24 to 0 dBTP, with peak hold and the -1 dBTP
  line),
- the highest true peak of the playback in dBTP,
- the OVER lamp (coral in Studio).

The lamp shares its latch with Mastering. A click on either clears it. Under
the meter sits an 80 by 24-point Bypass button, aligned with the return-strip
Edit buttons. In Studio, Bypass is a backlit hardware key that lights amber
while bypassed. Elsewhere, it shows a lamp bar over its label and fills amber
while bypassed. A Mastering board on bypass draws at 45% opacity and stays
usable.

### Channel Strip window

The `Track N EQ` window uses the Utility palette and opens the Studio
hardware panel in Studio. Its header selects the track, shows six lime state
LEDs in Studio or colored pills in Aero and Vintage, and resets the EQ. The
next row shows the 20 Hz to 20 kHz EQ response, the static Drive transfer
curve, and compressor and ducker gain-reduction meters. In Studio, all four share
one display recess; Aero, Vintage, and the Inspector keep separate scopes.

The EQ bay groups its bands under printed brackets and has a cut slope selector.
Below a panel groove, vertical grooves separate Drive, Compressor & Stereo, and
Filter & Ducker. In Studio, lit section keys (`EQ`, `DRIVE`, `COMP`, `DUCK`)
replace the `Power` switches while keeping the same accessible names, and dial
rows share readout strips. Powered sections disable their dials while off. The
ducker key steps over the active track.

The body is 736 by 520 points. It fits by default at 960 by 720 points. Scroll
bars keep all controls reachable when the user makes the window smaller.

### Sends and returns

Four 16-point send knobs sit below the gain rail of each track, with send bus
numbers printed below them in Studio (bright when non-zero, dim at zero). After
the tracks, four return strips hold the FX bus return levels, input switches
(lime when on), limiter switches (lime when on), and Edit buttons. Edit opens
the selected bus on the FX returns board.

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
rail. Its labels are +12, 0, −12, −24, and −inf, with the minus sign U+2212. In
Studio, 21 scale ticks flank the gain slot and all five labels print right of
the slot beside the `U` key. Elsewhere, the 0 label sits left of the rail
without ticks, because a tick before a minus sign reads as a second minus. These
knots record the current implementation, not a universal DAW taper.

### Strip controls

The small Unity key (`U` in Studio, `Unity` elsewhere) is at the 0 dB gain
mark. The small Center key (`C` beside the pan rail in Studio, `Center` below
the pan rail elsewhere) resets pan to center. In Studio, 9 ticks mark the pan
slot. A separate slashed-circle button reverses the polarity of both channels.
Amber means inverted, and its checked state has a name. Polarity stays
independent of gain and pan, even at silence. Unity does not change it. Pan keeps
a readable left, center, or right value. Every control has an accessible name
for its track. Master has its own gain labels. The header is the top row of the
lower panel. Control tooltips and the Help window explain silence, unity,
attenuation, and independent polarity.

`src/ui/mixer/material.rs` paints the Vintage ivory and graphite materials
and the 24 by 32-pixel fader cap in code. Each material is a seeded tile of
fine grain about one 8-bit level deep, with a faint warm and cool speckle.
The cap is a dark machined block lit from the upper left, with three ridges
above and three below a bright ivory indicator stripe. All text, values,
rails, ticks, reset buttons, polarity, routing, focus, and hover stay native.
Paint one texel per physical pixel with aligned bounds. Tile the materials.
Do not change the size of a texture at runtime.

In Aero and Vintage, native mixer buttons use Mixer Face at rest and the shared
Raised on hover. Keyboard focus changes their one-point border to Mixer Amber.
It also adds a two-point Mixer Ink ring, because amber alone is not legible on
ivory. The gain rail, pan rail, and value field show the same ink ring or a
cream edge. Each 28 by 24-point Mixer M/S/L/R button pairs its letter with a
12 by 2-point indicator bar using Accent when on and Muted when off. In Studio,
backlit frosted keys obey the lit color rule: lime for active EQ, S, L, R,
Input, and Limiter; amber for active M, polarity, and Master bypass; coral only
for record and errors. Arrangement lane headers keep small square M and S
switches that fill Coral and Accent when on, plus a small pan knob. Both expose
the same checked state and an on/off tooltip for the track. Lane controls show
keyboard focus. A lane edit requests a repaint, so that the mixer refreshes
even if the pointer stops. Pan stays independent of L/R.

The empty Mixer shows one instruction that tells how to add a sound to the
arrangement. The frontend sends edits to the application layer. Visual
changes keep those commands.

## Mastering board and Deep Edit

See the [Mastering board and Deep
Edit](components-racks.md#mastering-board-and-deep-edit).

## FX returns board and Deep Edit

See the [FX returns board and Deep
Edit](components-racks.md#fx-returns-board-and-deep-edit).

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
