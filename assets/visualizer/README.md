# Visualizer scene backdrops

Runtime 4K PNG artwork (`3840×2160`), matching RGBA semantic masks, and 1080p
`RGBA8` surface maps (`*-depth.png`: `R` = self-guided occlusion depth,
`G`/`B` = tangent-space surface normal XY, `A` = cavity ambient occlusion)
for the 60 landscape Visualizer presets (`Aurora`, `Old Town`, `New Town`,
`Zen Village`, and the 56 landscape realms). Backdrops stay strictly rigid so
architecture and hairlines never smudge; dynamic elements (2D normal-mapped
portal and sky relighting, drifting cloud shadows, single-pass depth-occluded
god rays, 3-slice rolling atmospheric mist, aurora curtains, 3-tier Z-depth
particles, noise-driven window glow, skyline searchlights, water/waterfall
flow, light trails, lightning, and embers) are synthesized in GLSL.

`tools/assets/generate-surface-maps.py` builds the surface maps from each
color backdrop, its mask, and its calibrated gate. The `visualizer-backdrop`
skill documents the procedure. Place the gate on an existing opening when
possible. On open terrain the shader can form the gate at ignition. Keep
the threshold on solid ground, a rock shelf, or a supported platform.
The green water channel must stop at the bank in shoreline scenes.
Keep the photograph and the motion masks intact at those locations. Rebuild
the surface map after a change to the opening or the photograph.

`src/application/visualizer.rs` reads these files at run time from
`assets/visualizer` through `runtime_data::find("visualizer")`, so they are not
compiled into the executable. See [CREDITS.md](../../CREDITS.md) for the
photographer, license, native source size, and source record of each
image.

## Semantic scene tags (`scene-tags.json`)

`assets/visualizer/scene-tags.json` (`schema: 1`) supplies the AI director with
profiles for all 105 scenes during playback and MP4 export. The application
reads the file when the Visualizer opens or an export starts. Changes to
trigger words and profiles do not require a new build.

- `tags` maps each semantic tag name (`nature`, `water`, `ocean`, `desert`,
  `fire`, `storm`, `ice`, `ancient`, `urban`, `neon`, `industrial`, `night`,
  `cosmos`, `mist`, `calm`, `melancholy`, `epic`, `drive`) to whole-word and
  multi-word trigger phrases matched against section bookmarks, unmuted sample
  names, library groups, pack folder names, and song titles.
- `scenes` maps each scene key to its `tags`, `energy` (`calm`, `mid`, or
  `peak`), and `brightness` (`dark` or `bright`). Each tag must appear in
  the top-level `tags` map.

For the 60 landscapes, use the color image filename without `.png`, such as
`realm-harbor-keep`. For the 45 procedural scenes, use the lowercase scene
name with each space replaced by a hyphen, such as `rose-window`. The 19
travel tunnels use this same naming rule. Each tunnel has one profile, even
when the director uses it for both a passage and a full scene.

## Winter scenes

| Scene | Color backdrop | Semantic RGBA mask (`R`, `G`, `B`, `A`) |
| --- | --- | --- |
| Aurora | `aurora.png` | Open sky, nocturnal lake, valley depth, canopy rim |
| Old Town | `old-town.png` | Alpine mountain mist, lakeside water, warm village windows, snowy village foreground |
| New Town | `new-town.png` | Night sky, skyscrapers, lit windows, harbor water |
| Zen Village | `zen-village.png` | Reflection pond, stone lantern & brook highlights, warm foliage, upper maple canopy |

## Landscape realms

The 56 landscape realm backdrops (`realm-<name>.png`, paired with
`realm-<name>-mask.png`) use `R` for open sky or the Metro Escalator ceiling,
`G` for water or moving details such as grass, headlights or stairs,
`B` for portal rim highlights, illuminated architecture or glowing accents,
and `A` for atmospheric mist, haze or valley depth.

Sunset Drive uses `G` for approaching headlights and `B` for receding taillights
and the bronze arch. The source is Emily Hassell's public domain photograph
[Pinto Basin Road at sunset](https://commons.wikimedia.org/wiki/File:Pinto_Basin_Road_at_sunset_(51144210967).jpg)
for the National Park Service.

Sunstone Arch places the rounded gate inside the distant sandstone opening.
Its mask isolates sky, snow, sunlit sandstone and valley haze in RGBA order.
The source is Jacob W. Frank's public domain National Park Service photograph
[First Light on Turret Arch Framed by North Window](https://commons.wikimedia.org/wiki/File:First_Light_on_Turret_Arch_Framed_by_North_Window_%288390475338%29.jpg).

| Preset | File stem | Primary shader drivers |
| --- | --- | --- |
| Citadel | `realm-citadel` | Drifting clouds, golden sunbeams, warm highlights, birds |
| Emerald Falls | `realm-emerald-falls` | Cascading waterfall foam, canyon mist, woodland fireflies |
| Glacier Peak | `realm-glacier-peak` | Glacial lake wave distortion, frost highlights, snowfall |
| Aurora Canyon | `realm-aurora-canyon` | Twilight aurora ribbons, waterfall flow, valley fireflies |
| Starlit Cove | `realm-starlit-cove` | Starry twilight sky, coastal surf waves, horizon glow |
| Cloud Citadel | `realm-cloud-citadel` | Andean clouds, sunbeams, rolling mist, condors |
| Red Mesa | `realm-red-mesa` | Sunset canyon beams, glowing desert clouds, drifting dust |
| Crescent Fjord | `realm-crescent-fjord` | Polar twilight stars, amber horizon pulse, mirror fjord ripples, snowfall |
| Arctic Fjord | `realm-arctic-fjord` | Arctic sky stars and aurora band, fjord waves, snowfall |
| Neon Grove | `realm-neon-grove` | Midnight stars, glowing violet-cyan canopies, cyber spores |
| Sunset Drive | `realm-sunset-drive` | Sunset behind the ridge, valley haze, two lanes of light trails |
| Moonlit Abbey | `realm-moonlit-abbey` | Storm clouds, lightning, ruin mist, wisps, ravens |
| Harbor Keep | `realm-harbor-keep` | Highland clouds, sunbeams, calm loch waves, birds |
| Prism Bridge | `realm-prism-bridge` | Pulsing cyan diamond LEDs, tilted square portal, twilight flurries |
| Azure Cliffs | `realm-azure-cliffs` | Sunlit clouds, turquoise bay waves, coastal sparkles |
| Storm Crag | `realm-storm-crag` | Storm clouds, mountain lightning, mist, soaring birds |
| Shadow Ruins | `realm-shadow-ruins` | Highland fog drift, emerald lightning, spectral wisps |
| Hyperway | `realm-hyperway` | Midnight stars, monolith glow, laser-trail shimmer, cyber sparks |
| Cyber Canyon | `realm-cyber-canyon` | Flickering window grids, crimson traffic pulse, neon canyon smog |
| Spire Horizon | `realm-spire-horizon` | Starry cobalt sky, irregular harbor ripples, dark ring reflection with glints at ignition |
| Basalt Surf | `realm-surf-rocks` | Surging basalt surf foam, coastal sunbeams, sea spray mist |
| Lantern Court | `realm-lantern-court` | Breathing palace lanterns, wet stone ripples, gentle night mist |
| Frost Viaduct | `realm-rail-bridge` | Blue-hour snow drift, sweeping truss shimmer, snow flurries |
| Metro Viaduct | `realm-elevated-transit` | Pulsing metro light trail, river ripples, evening drizzle |
| Prairie Wind | `realm-grassland-wind` | Swaying tallgrass wind gusts, golden sun shafts, warm seed motes |
| Stone Cloister | `realm-courtyard` | Slanting arcade sunbeams, warm sandstone shimmer, floating courtyard dust |
| Drift Ice | `realm-drift-ice` | Glacial ice prism glints, polar surf mist, drifting frost spindrift |
| Night Port | `realm-night-port` | Pulsing crane beacons, harbor searchlight sweep, dark water ripples |
| Mossy Creek | `realm-forest-creek` | Rippling woodland brook, dappled canopy sunbeams, glowing forest motes |
| Stone Aqueduct | `realm-aqueduct` | Sunlit Roman arches, river shimmer, slanting valley rays, warm dust motes |
| Polar Dawn | `realm-polar-dawn` | Rose-gold mountain alpenglow, calm twilight lake shimmer, high-latitude snow |
| Glass Atrium | `realm-bright-atrium` | Sunlit glass pavilion prism sweeps, turquoise mirror pool ripples, sky rays |
| Salt Mirror | `realm-salt-flats` | Flooded sunrise salt-flat reflection, golden horizon rays, drifting sheen |
| Mist Terraces | `realm-hillside-terraces` | Stepped emerald rice paddies, wind-rippled terrace pools, valley mist |
| Snow Pines | `realm-snow-forest` | Sparkling sun-dusted alpine snow, sunlit winter rays, three-layer snowfall |
| Metro Escalator | `realm-escalators` | Ascending LED stair pulses, metallic reflections, vaulted station energy |
| Canyon Falls | `realm-canyon-waterfall` | Plunging cliff waterfall foam, churning gorge rapids, rising spray mist |
| Sunstone Arch | `realm-sunstone-arch` | Sunrise on sandstone, blue snow highlights and distant canyon haze |
| Polar Outpost | `realm-research-station` | Swaying southern aurora ribbons, crimson lab beacons, polar snow |
| Dawn Skyline | `realm-dawn-rooftops` | Blazing sunrise canyon shafts, shimmering glass towers, rooftop haze |
| Pine Passage | `realm-pine-passage` | Sunbeams, canopy highlights and woodland motes |
| Rainbow Basin | `realm-rainbow-basin` | Thermal water, steam and reflected light |
| Golden Bend | `realm-golden-bend` | Grass highlights, stream ripples and mountain haze |
| Corona Arch | `realm-corona-arch` | Sandstone glints and windblown dust |
| Maple Bridge | `realm-maple-bridge` | Autumn canopy light and pond reflections |
| Highland Fountain | `realm-highland-fountain` | Fountain spray and castle highlights |
| Twilight Spires | `realm-twilight-spires` | Lit windows and river reflections |
| Winter Crown | `realm-winter-crown` | Snow layers, lake shimmer and tower lights |
| Alpine Switchbacks | `realm-alpine-switchbacks` | Snow highlights, drifting flakes and alpine haze |
| Glacial Vault | `realm-glacial-vault` | Glacial light, runoff and ice crystals |
| Amber Basin | `realm-amber-basin` | Alpenglow and lake reflections |
| Aurora Inlet | `realm-aurora-inlet` | Aurora and inlet ripples |
| Pearl River Lights | `realm-pearl-river-lights` | Skyline lights and river ripples |
| Amber Loop | `realm-amber-loop` | Curved bands of light and floor reflections |
| Floodgates | `realm-floodgates` | Dam lights, falling water and spray |
| Silver Current | `realm-silver-current` | Ceiling and floor light bands along the walkway |

Amber Loop and Silver Current have no sky. Their red mask channel is zero.
Amber Loop maps input levels 28 through 255 to the full output range.
After that adjustment, pixels with a maximum RGB channel of 40 or less
map to pure black (`#000000`). A smoothstep curve restores the original
gain between 40 and 92. This preserves the lit tiles and ceiling lights.
The black exterior above and beside the arch has no isolated reflections.
