# Controls and design rules

Part of the [MixJam Techno design system](../DESIGN.md).

## Components

### Buttons

Workspace primary (`action-primary`, Accent fill and dark ink) and secondary
(`action-secondary`, Raised fill) buttons are 30pt tall with 2pt focus
outlines. Hardware shell buttons use pale-metal primary (`modular-primary` /
`modular-ink`), dark secondary (`modular-face` / `modular-cream`), and rust-red
destructive triggers (`modular-danger`). Pressed shell buttons move down 1pt.

### Chips

Sounds browser category chips toggle active filters with a swatch and text
label (`22pt` height). Under the Mastering pedalboard, a `30pt` well strip
shows all 13 pedals as color chips in signal order. Studio uses enamel chips.
Aero and Vintage add a family accent bar. An outline marks the cards in view.

### Cards / Containers

**Mastering Pedalboard.** Hardware cards are `228pt` tall (`184pt` minimum
width, `220pt` for 3-knob units). Directional `22pt` patch cables link them
between a `136pt` Input VU + Trim unit and a `180pt` Output LUFS/true-peak +
`OVER` unit. Each card holds:

- a `36pt` nameplate band with an optional `Booster` eyebrow at `y = 11`, a
  `13pt` title, a `38x20` `Edit` button, and a lit active lamp,
- inline `GR` LEDs or a `164pt` 3-band strip,
- dial columns with editable values on a shared strip in Studio or in
  individual wells in Aero and Vintage,
- left and right reorder buttons around the pedal power switch.

To open `Mastering deep edit`, click `Edit` on a card, click the `Booster EQ`
curve, or double-click a signal-order chip. The neutral rack shell pairs
unit-skinned parameter bays with neutral `Master telemetry`. Each bay keeps
light-faced plates, motif art, knob caps, `Reset`, amber `Bypass all`, and
unit-accented scopes with `Booster EQ` response and `?` help. Off and
chain-bypassed faces dim but stay editable.

**FX Returns Rack.** Four `228pt`-tall cards (`198pt+` wide) sit side by side
with `y = +72 .. -48` motif decks. Studio uses a graphite panel and mounting
rails. Aero and Vintage use the Marine bay. Each card exposes `In`, `S`,
`Lim`, `Edit`, effect and preset pickers, up to 4 macro dials, return meters,
and `Clear tail`. Macro values share a glass strip in Studio. Aero and
Vintage use `56x20` wells when wide and compact wells at minimum width.
The `816x544` / `816x624` `FX deep edit` window adds
`FX 1`–`FX 4` color-coded tabs, one `Active` switch, and pinned
`Output`/`Return` dials. It also includes a collapsible `Post-Limiter Ducker`,
module-scoped knob caps and scopes, `Reset`, and contextual `?` help.

**Floating Windows & Channel Strip.** One collapsible shared hardware shell
wraps the floating tools, Help windows, blocking dialogs, and `Track N EQ`.
Most windows resize and scroll, while `Mastering deep edit` and `FX deep edit`
stay fixed to their content size. Tool bodies include:

- Time Stretcher (`Marine`): `Original BPM` and `Target BPM` bays with a live
  speed and length readout.
- Sample Editor (`Granite`): a waveform `Trim range` editor and a
  `Pitch & speed` bay.
- Effect Studio (`Red`): six accented bays (`bat_toggle` switches on five bays,
  two on `Echo`, and a `key_strip` on `Distortion / output`) with shared rotary
  knobs.
- `Track N EQ`: a `736x520` body with instrument scopes and dials.

### Inputs / Fields

Shared hardware dials give 150pt vertical full-range drag, `Shift` fine
precision, scroll-wheel steps, and double-click reset. Recessed dark value
wells accept typed keyboard entry with optional units.

### Navigation

- The top bar pairs transport, BPM, and project status.
- The left rail groups File, Clips, Mix, Sound, and Library actions above
  collapsible icon mode.
- The tool rail switches Mixer, Mastering, FX returns, and Step synth in the
  lower panel.
- `Ctrl+K` opens the searchable 580pt command palette.
- Status bar panel switches persist workspace visibility.

### Arrangement, Mixer & Step Synth

Arrangement lanes support 20pt, 30pt, and 40pt row heights with lane M/S
switches and a small pan knob. The 108pt-wide Mixer board uses piecewise dB
faders, compact `U` (Unity) and `C` (Center) keys, and routing switches. The
512pt-high Step synth board displays 1, 2, or 4 bars of 16 steps by 25 visible
pitch rows.

## Do's and Don'ts

### Do

- **Do** give every surface the current theme's roles and material. Keep
  `Syncopate` for the `MIXJAM` product mark in all themes.
- **Do** keep track numbers stable and give every widget an explicit accessible
  name. Verify changed layouts at `960x720` (`100%` display scaling).
- **Do** bound pedal and FX motif borders below the header divider
  (`HEADER + 4pt`, `y = 72`) without a redundant top stripe.
- **Do** preserve these five owner-accepted compact exceptions:
  - Mixer `U` (Unity) and `C` (Center) keys, and rail controls below 24pt.
    The accessible names and tooltips keep the full words.
  - Step synth `14pt` cells on a `16pt` row pitch.
  - Icon-only collapsible rail mode (names stay in tooltips).
  - Both the category menu and the chip row in Sounds.
  - No web or mobile `Platform` tag for Windows desktop.

### Do not

- **Don't** mix materials across themes. Use no ivory strips in Studio or Aero,
  no metal bevels in Aero, and no plastic gloss in Studio.
- **Don't** resize controls for a single theme. A size by importance (large
  dials for main values, small dials for trims) applies to all three themes.
- **Don't** put hardware materials on the arrangement, the Sounds panel, or the
  Inspector in Studio.
- **Don't** add dust, fingerprints, scratches, or wear to Studio hardware.
- **Don't** branch on a theme inside tool bodies or interaction logic. Add
  semantic roles to the theme registry or extend shared painters instead.
- **Don't** use color as the sole cue for state, selection, or sound category.
- **Don't** put application rules in the visual layer.
- **Don't** cite screenshots as evidence for DSP parity, hardware behavior, or
  screen-reader support.
- **Don't** let decorative frames or corner hardware overlap pedal nameplate
  text or move buttons.
