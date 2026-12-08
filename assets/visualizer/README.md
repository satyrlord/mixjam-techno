# Visualizer scene backdrops

Runtime 4K PNG artwork (`3840×2160`), matching RGBA semantic masks, and 1080p
`RGBA8` surface maps (`*-depth.png`: `R` = self-guided occlusion depth,
`G`/`B` = tangent-space surface normal XY, `A` = cavity ambient occlusion)
for the 21 landscape Visualizer presets (`Aurora`, `Old Town`, `New Town`,
`Zen Village`, and the 17 landscape realms). Backdrops stay strictly rigid so
architecture and hairlines never smudge; dynamic elements (2D normal-mapped
portal and sky relighting, drifting cloud shadows, single-pass depth-occluded
god rays, 3-slice rolling atmospheric mist, aurora curtains, 3-tier Z-depth
particles, noise-driven window glow, skyline searchlights, water/waterfall
flow, lava glow, lightning, and embers) are synthesized in GLSL.

`tools/assets/generate-surface-maps.py` builds the surface maps from each
color backdrop, its mask, and its calibrated gate; the `visualizer-backdrop`
skill documents the procedure.

`src/application/visualizer.rs` reads these files at run time from
`assets/visualizer` through `runtime_data::find("visualizer")`, so they are not
compiled into the executable. See [CREDITS.md](../../CREDITS.md) for the
photographer, license, native source size, and Commons source record of each
image.

## Winter scenes

| Scene | Color backdrop | Semantic RGBA mask (`R`, `G`, `B`, `A`) |
| --- | --- | --- |
| Aurora | `aurora.png` | Open sky, nocturnal lake, valley depth, canopy rim |
| Old Town | `old-town.png` | Alpine mountain mist, lakeside water, warm village windows, snowy village foreground |
| New Town | `new-town.png` | Night sky, skyscrapers, lit windows, harbor water |
| Zen Village | `zen-village.png` | Reflection pond, stone lantern & brook highlights, warm foliage, upper maple canopy |

## Landscape realms

All 17 landscape realm backdrops (`realm-<name>.png`, paired with
`realm-<name>-mask.png`) share a uniform RGBA semantic contract: `R` = open sky
or cavern ceiling vault, `G` = water, waterfalls, or molten lava channels, `B` =
portal rim highlights, sunlit highlights, or glowing mineral accents, and `A` =
atmospheric mist, haze, or valley depth.

| Preset | File stem | Primary shader drivers |
| --- | --- | --- |
| Citadel | `realm-citadel` | Drifting clouds, golden sunbeams, warm highlights, birds |
| Emerald Falls | `realm-emerald-falls` | Cascading waterfall foam, canyon mist, woodland fireflies |
| Glacier Peak | `realm-glacier-peak` | Glacial lake wave distortion, frost highlights, snowfall |
| Aurora Canyon | `realm-aurora-canyon` | Twilight aurora ribbons, waterfall flow, valley fireflies |
| Starlit Cove | `realm-starlit-cove` | Starry twilight sky, coastal surf waves, horizon glow |
| Misty Bayou | `realm-misty-bayou` | Canopy sun shafts, wetland ripple reflections, mist |
| Red Mesa | `realm-red-mesa` | Sunset canyon beams, glowing desert clouds, drifting dust |
| Iron Gorge | `realm-iron-gorge` | Misty clouds, ocean surf waves, fog, wind sparks |
| Arctic Fjord | `realm-arctic-fjord` | Arctic sky stars and aurora band, fjord waves, snowfall |
| Crystal Cavern | `realm-crystal-cavern` | Underground haze, glowing mineral highlights, spore motes |
| Volcanic Caldera | `realm-volcanic-caldera` | Molten lava river glow, storm lightning, rising embers |
| Moonlit Abbey | `realm-moonlit-abbey` | Storm clouds, lightning, ruin mist, wisps, ravens |
| Harbor Keep | `realm-harbor-keep` | Highland clouds, sunbeams, calm loch waves, birds |
| Sunlit Glade | `realm-sunlit-glade` | Forest canopy sunbeams, woodland mist, fairy motes |
| Azure Cliffs | `realm-azure-cliffs` | Sunlit clouds, turquoise bay waves, coastal sparkles |
| Storm Crag | `realm-storm-crag` | Storm clouds, mountain lightning, mist, soaring birds |
| Shadow Ruins | `realm-shadow-ruins` | Highland fog drift, emerald lightning, spectral wisps |
