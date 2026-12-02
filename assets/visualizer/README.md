# Visualizer scene backdrops

Runtime PNG artwork and RGBA semantic masks for the static landscapes of the
winter Visualizer scenes (`Aurora`, `Old Town`, `New Town`, and `Zen Village`).
All dynamic elements (aurora curtains, live relighting, snow, stars, lights,
fireworks, 3D drones, water waves, and drifting ice blocks) are generated
algorithmically in GLSL.

`src/application/visualizer.rs` reads these files at run time from
`assets/visualizer` through `runtime_data::find("visualizer")`, so they are not
compiled into the executable.

| Scene | Color backdrop | Semantic RGBA mask (`R`, `G`, `B`, `A`) |
| --- | --- | --- |
| Aurora | `aurora.png` | Open sky, frozen glacial stream, valley depth, canopy rim |
| Old Town | `old-town.png` | Sky, winter tree, market lights/festoons, cobblestones |
| New Town | `new-town.png` | Sky, office skyscrapers, tower ID, harbor water |
| Zen Village | `zen-village.png` | Pond water, paper lamplight emitters, light spill, sky |
