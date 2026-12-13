# Type, layout, and materials

Part of the [MixJam Techno design system](../DESIGN.md).

## Typography

**Display Font:** Syncopate Bold (700) paints only the MIXJAM brand in every
theme.

**Heading Font:** IBM Plex Sans SemiBold (Studio), Michroma at 86% scale
(Aero), or Barlow Condensed SemiBold at 120% scale (Vintage).

**Body Font:** Inter Medium (Studio), Fira Sans Medium (Aero), or Barlow Medium
(Vintage). Inter Medium supplies shared fallback symbols.

**Print Font:** The text face of the current theme for printed hardware legends.

**Value Font:** Cascadia Mono Regular for values and names in graphical
displays. The application bundles it with its SIL Open Font License 1.1.

Heading faces pin every uppercase title row to a uniform 1.041 em line box.
Measured rise offsets (`0.1555 em`, `0.176 em`, `0.2162 em`) center the title
letters in those rows.

### Hierarchy

- **Display** (700, 20px base, 11px or 9px subtitle): `MIXJAM` header mark with
  the muted `TECHNO` sub-mark.
- **Headline** (600, 20px) and **Section** (600, 18px, uppercase): Arrangement
  header and floating window titles.
- **Title** (600, 15px, uppercase) and **Board Heading** (600, 16px): Top-bar
  project name and lower-panel board titles. The project name shrinks to a 9px
  floor below full width.
- **Body & Button** (500, 13px, 1.21 line-height): Form labels, actions, tool
  inputs, and track headers.
- **Clip / Small / Metadata** (500, 12px / 11px / 10px): Arrangement clip
  names, compact resets, and pedal eyebrows (`8.5px`). Clip names shrink to
  10px below 28pt height.
- **Print / Value** (500, 12px / 400, 11px): Studio hardware legends and display
  readouts.

### Typography rules

**The Name Remains Rule.** Keep clip sample names visible at every zoom and
lane height. Use one line below 38pt and up to two lines when taller. Truncate
long names and show full names in tooltips.

**The Latin Uppercase Transliteration Rule.** Transliterate Romanian diacritics
before uppercase display: `Ș/Ş -> S`, `Ț/Ţ -> T`, `Â/Ă -> A`, `Î -> I`. Keep
exact spelling in stored names and paths.

## Layout

The native viewport opens at 1440x1000 logical points and enforces a 960x720
minimum at 100% display scaling. Structural panels dock from outer to inner
priority:

- 64pt top bar, which narrows its 42x42 transport keys to 34x34 below 1240pt
  when the title needs room.
- 30pt status bar.
- 84pt labeled (or 64pt icon-only) left tool rail.
- Optional lower board panel.
- Full-width collapsible Sounds panel below the score, 288pt high by default,
  and 280pt collapsible Inspector (28pt bar or strip when folded).
- Arrangement canvas with a 60pt overview, toolbar, 26pt ruler, and 196pt lane
  headers.

Lower boards claim preferred minimum heights (`Mixer` 400pt, `Mastering` 346pt,
`FX returns` 320pt, `Step synth` 580pt). Taller boards can shrink to 370pt to
leave 150pt for the lanes.

Floating windows use the shared collapsible shell and collapse in place to
their 44pt header bar. Resizable windows open to content-fit sizes (`300x160`
minimum) and show solid scrollbars when content overflows. The Mastering and FX
Deep Edit windows are fixed to their content size with no resize handles or
scrollbars. Scrollable panes draw 4pt floating scrollbars over content, and do
not take layout width.

## Elevation & Depth

Studio relies on tonal separation and hairline 1pt borders with flat borderless
popups. Aero shades raised widgets vertically from +6% at the top to -10% at
the foot. It adds a soft white gloss (alpha 10/255) and rims controls over
translucent tool bays. Vintage places brushed olive-sage plates inside dark
rack cabinets with recessed seams, slotted corner screws, and 3D hardware
bevels. A sheen from the lamp crosses each plate.

### Shadow Vocabulary

- **Window Shadow**: A soft drop shadow (`[0, 5]`, blur 12, black alpha 85/255)
  sits under every open or collapsed floating shell. Blocking modals add a
  black alpha 85/255 backdrop.
- **Mastering Pedal Lift** (`mastering-pedal`): An upper-left key light at 135
  degrees casts `[5, 8]` blur-16 ambient and `[1, 2]` blur-4 contact shadows
  under a 4pt extruded body. Vintage cards add a 6pt lit bevel and 4pt shade
  walls.
- **Aero Card Drop** (`aero-card`): A quiet `[0, 3]` blur-8 shadow (alpha
  100/255) lifts molded-plastic pedal and FX shells above the rack bay.

### Depth rules

**The Code-Only Hardware Rule.** Paint every chassis bevel, screw, rotary dial,
meter, pedal face, and Mixer strip in code. Use `egui` geometry, or textures
that code makes from a seed and keeps. Use prepared artwork only for the brand
mark and rail alpha masks. Apply state changes immediately.

**The One Lamp Rule.** One lamp at the upper left lights all hardware of a
theme. Bevels, highlights, and shadows agree with it. A raised control has a
contact shadow. Parts of one kind can have small seeded differences in gloss,
but never dust, fingerprints, or scratches in Studio.

**The Wear Rule.** Only Vintage shows wear. A tool plate can have one or two
small chips near its corners and faint dust along its lower edge. Wear stays
in the margin of the plate, clear of print and controls. A seed sets the wear,
so it does not change between frames. The contrast tests set the strength of
every material detail in Aero and Vintage.

**The Display Rule.** A scope or a value readout can be a recessed display with
a bezel and faint glass. The glass must not decrease the contrast of the text
below the limits in this document. Several scopes of one tool share one
display, and the values of one row of dials share one readout strip.

**The Print Rule.** Group hardware controls with printed brackets, engraved
grooves, and shared displays, not with a box around each group. Do not add
accent stripes. Do not repeat a word that a group title or a unit already
gives: the dials under MID are HZ, GAIN, and Q, and a value shows its unit
once.

## Shapes

Corner radii come from `Roles::corner(base)`:

- Studio halves radii to a `4pt` maximum (`4pt` on flat cards).
- Aero scales radii by `1.6x` to a `14pt` maximum (`10pt` on plastic cards).
  Clips cap at `8pt` so names clear corners.
- Vintage keeps nominal radii: `9pt` on 3D metal pedals, `7pt` on Vintage
  panels and rack cabinets, and `6pt` on metal bays.

Resting controls use 1pt borders. Selection and keyboard focus use 2pt rings.
Rail tools mark selection with a 2pt left accent bar and keep accent outlines
only for keyboard focus.

Every Mastering pedal and FX return unit keeps a clear nameplate band above its
deck rule. Motif frames, sunbursts, bezels, stripes, and phase waves stay
inside `HEADER + 4.0 .. FOOTER_TOP - 4.0` (Mastering) and `y = +72 .. -48`
(FX). This bound keeps strokes clear of header titles and corner screws.
