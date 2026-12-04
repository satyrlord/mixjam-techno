# Visualizer scene backdrops

Runtime 4K PNG artwork (`3840×2160`) and matching RGBA semantic masks for the
21 landscape Visualizer presets (`Aurora`, `Old Town`, `New Town`,
`Zen Village`, and the 17 landscape realms). All dynamic elements (aurora
curtains, snow, stars, lights, fireworks, 3D drones, clouds, water and
waterfall ripples, lava glow, lightning, and embers) are generated
algorithmically in GLSL.

`src/application/visualizer.rs` reads these files at run time from
`assets/visualizer` through `runtime_data::find("visualizer")`, so they are not
compiled into the executable. See [CREDITS.md](../../CREDITS.md) for the
photographer, license, native source size, and Commons source record of each
image.

## Winter scenes

| Scene | Color backdrop | Semantic RGBA mask (`R`, `G`, `B`, `A`) |
| --- | --- | --- |
| Aurora | `aurora.png` | Open sky, frozen glacial lake, valley depth, canopy rim |
| Old Town | `old-town.png` | Sky/mountain mist, town buildings, warm lights, foreground |
| New Town | `new-town.png` | Night sky, skyscrapers, tower ID gradient, harbor water |
| Zen Village | `zen-village.png` | Pond water, warm highlight emitters, light spill, upper canopy |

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
