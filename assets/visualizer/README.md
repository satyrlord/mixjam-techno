# Visualizer scene backdrops

Runtime PNG artwork (`1920×1080`) and RGBA semantic masks for the static
landscapes of all 21 landscape Visualizer presets (`Aurora`, `Old Town`,
`New Town`, `Zen Village`, and the 17 Heroes of Might and Magic realms).
All dynamic elements (aurora curtains, relighting, snow, stars, lights,
fireworks, 3D drones, clouds, water/waterfall ripples, lava, steam, portal
runes, lightning, and creatures) are generated algorithmically in GLSL.

`src/application/visualizer.rs` reads these files at run time from
`assets/visualizer` through `runtime_data::find("visualizer")`, so they are not
compiled into the executable.

## Winter scenes

| Scene | Color backdrop | Semantic RGBA mask (`R`, `G`, `B`, `A`) |
| --- | --- | --- |
| Aurora | `aurora.png` | Open sky, frozen glacial stream, valley depth, canopy rim |
| Old Town | `old-town.png` | Sky, winter tree, market lights/festoons, cobblestones |
| New Town | `new-town.png` | Sky, office skyscrapers, tower ID, harbor water |
| Zen Village | `zen-village.png` | Pond water, paper lamplight emitters, light spill, sky |

## Heroes of Might and Magic realms

All 17 HoMM II & III backdrops (`homm-<town>.png`, paired with
`homm-<town>-mask.png`) share a uniform RGBA semantic contract: `R` = open sky
or cavern ceiling vault, `G` = water, waterfalls, whirlpools, molten lava, or
factory steam plumes, `B` = portals, windows, lanterns, braziers, spires, and
heraldic highlights, and `A` = atmospheric mist, dust, or valley depth.

- **Heroes III** (`12`): `castle`, `rampart`, `tower`, `conflux`, `cove`,
  `fortress`, `stronghold`, `factory`, `bulwark`, `dungeon`, `inferno`,
  `necropolis`
- **Heroes II** (`5`): `knight`, `sorceress`, `wizard`, `warlock`, `necromancer`
