# Themes

The theme is an application preference on the Options Workspace page. Studio
is the default. Apply changes the theme at once, also during playback. The
theme never changes songs, history, audio, or renders.

All three themes share the workspace layout, control ranges, keyboard order,
accessible names, and features. Studio hardware can group and place controls
differently inside a shared surface, as the component pages specify. Each
named dial size has the same dimensions in all themes. A control that sizes to
its label, such as a toolbar button, uses the width of the current text face.

`src/ui/theme.rs` owns one set of theme roles:

- workspace colors
- chassis and control colors
- tool palettes
- Mixer strip colors
- lamps and meters
- grid colors

It also owns the material, the corner radii, and the fonts of each theme.
Renderers ask for a role. Where the shape is different, they branch on the
material in the shared painters. These are `controls/`, `mixer/`, `master/`,
and the clip and transport painters in `view/clip_paint.rs` and
`view/header.rs`. Tool bodies never name a theme. The interaction code is the
same for every material.

| Theme | Material | Workspace | Tools and boards | Accent |
| --- | --- | --- | --- | --- |
| Studio | Flat workspace, graphite hardware | Graphite `#15171a` / `#1c1f23` | Graphite hardware panels and bespoke pedalboard motifs | Lime `#bee860` |
| Aero | Y2K molded plastic, softer gloss | Cobalt `#144084` and navy `#0b2450` | Molded tool plastic and multi-tone stompbox shells | Lime `#96ec5a` |
| Vintage | Modular anodized metal | Stark rack `#0b0d0c` / `#141815` | Brushed olive-sage plates, bespoke hardware stompboxes, and ivory Mixer | Orange `#f89e3e` |

**Studio.** Flat fills with hairline edges, and no cast shadow on menus or
tooltips. Radii are half the shared values, up to 4 points. Dials are flat.
They have a dark face, a pointer, and a 270-degree value arc in the tool accent
(ink on light surfaces) in place of tick marks. Faders have a flat 24 by
16-point cap.
Clips are tight tabs.

The tool windows, the boards, the Mixer, and the transport of Studio can have a
hardware material:

- coated graphite metal panels with a fine grain,
- spun or coated knobs with a pointer, machined faders, and backlit keys,
- recessed displays with a bezel and faint glass.

Mastering pedals and populated FX units use shaded enamel in their own colors,
with knob caps and printed motifs specific to each unit.

A surface without its hardware material stays flat, as this section describes.
The arrangement, the Sounds panel, and the Inspector always stay flat, as a
screen set into the hardware.

**Aero.** Every raised surface is molded plastic:

- a vertical shade, from 6% lighter at the top to 10% darker at the foot,
- a quiet white highlight (alpha 10) across the upper 45%,
- a restrained rim.

These keep the gloss soft, so that text on plastic keeps its contrast. Do not
use a high-gloss finish. Sound rows use a darker cobalt than other raised
surfaces, because they have small text under a category tint. The test
`text_on_painted_surfaces_keeps_its_contrast` checks text against the lightest
and darkest points that each material paints. Radii are 1.6 times the shared
values, up to 14 points. Knobs are colored molded caps (accent by default, or
per-pedal cap styles). Faders have a 24 by 24-point molded cap. Inset bays
are luminous navy displays. Clips are rounded bubbles, with a maximum radius of
8 points, so that their names clear the curve. Tests verify that ink on every
lit and off pedal and FX face keeps at least 5:1 contrast across the plastic
shading.

Aero shows light through water. Code in `src/ui/material/` paints these
details:

- Tool chassis and rails show faint caustics in their lower half: a net of
  thin, wavy lines of light. Fine vertical ribs cross them. Pedal and FX
  shells, bays, and buttons do not show them.
- A lit key is a drop of gel that glows from its lower half. A lit key
  without a label also has a halo.
- A dial shows a scale of 19 segments. The segments up to the value glow in
  the accent. The other segments keep the 1-point weight of a tick.

The contrast tests set the strength of each detail.

**Vintage.** Vintage pairs dark rack cabinets (`#0b0d0c`) with these hardware
details:

- raised anodized plates in brushed olive-sage and slotted corner screws,
- orange-amber status LEDs,
- burnt-orange routing traces and bracket rules,
- machined slider blocks with silver tops,
- fluted phenolic skirts with spun aluminum or scoped anodized/chrome caps.

Pedals layer custom hardware artwork under a 3D bevel, grain, sheen, and
scratch pass. Mixer strips keep their fine-grained ivory. The VU face uses
warm cream. The position readout and indicators use modular orange-amber.

Vintage shows worn hardware. Code in `src/ui/material/` paints these details:

- Tool plates are brushed metal: the grain of the pedals, a sheen from the
  lamp that only makes the plate darker, and a faint pool of lamp light at
  the upper left.
- Each knob has its own skirt shade, a cap that is a little warmer or cooler,
  and two worn patches on its rim. The knob's id sets them, so a knob does
  not change between frames.
- Value windows and scopes have smoked glass: a faint white band and a shadow
  under the bezel.
- A lit key or switch glows through its rubber in the lamp color, with a soft
  glow on the plate around it.
- A tool plate has light wear: one or two small chips near its corners, which
  show the bare metal, and faint dust along its lower edge.

Wear stays clear of print and controls. The arrangement, the Sounds panel,
and the value wells have no wear. The contrast tests set the strength of each
detail.

**Category colors** for sounds and **section colors** are the same in every
theme. States keep their cues that are not color (outlines, bars, names, and
selected states) in every theme.

**Typography.** Every theme uses three UI fonts plus Syncopate Bold for the
MIXJAM TECHNO product name. Headings and window titles use the heading face of
the theme, in uppercase. Graphical displays use Cascadia Mono across every
theme. Controls, legends, and status text use the text face of the theme.
Heading rows have a fixed height of 1.041 em. This is the line box of
Syncopate, and the shared layout uses it for its measures. Each face moves up
by its measured offset, so that its capitals are centered in that row. Text
faces have line boxes near the 1.21 em of Inter, so heights that follow the
text stay the same. Inter supplies symbols that a theme face does not have.

| Theme | Headings | Text | Graphical displays |
| --- | --- | --- | --- |
| Studio | IBM Plex Sans SemiBold, raised 0.1555 em | Inter Medium | Cascadia Mono |
| Aero | Michroma at 86%, raised 0.176 em | Fira Sans Medium | Cascadia Mono |
| Vintage | Barlow Condensed SemiBold at 120%, raised 0.2162 em | Barlow Medium, raised 0.05 em | Cascadia Mono |

Hardware panels print their legends in `Print`, which resolves to the text
face of the theme, and their displays show values in `Value` (`Cascadia Mono`).

Every font file is unchanged from its pinned source, has its license, and
permits installable embedding. `tools/assets/prepare-fonts.py` checks this.
The executable embeds every face. The font setup loads only the faces of the
current theme, Cascadia Mono, the brand face, and Inter.

The Channel Strip, FX rack, Mastering board modules, and Deep Edit share the
instrument painters in `src/ui/controls/instrument.rs` and
`instrument_scopes.rs`. The painters use `Material` to select the surface
details. Studio hardware uses coated panels and recessed scopes. Aero uses
translucent plastic frames with a blue scope. Vintage uses olive-sage anodized
plates, slide-handle switches, and a phosphor green scope.

**Code-only rendering.** All three themes paint chassis, bays, buttons, and
dials in code, as bounded geometry or as textures. Code makes a texture from a
seed, one time for each size and material, and keeps it. No hardware skin comes
from a file. A theme change builds the style and fonts once. Only the PNG brand
and rail icons stay on disk.
