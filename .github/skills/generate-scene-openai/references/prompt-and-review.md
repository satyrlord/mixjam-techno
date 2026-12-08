# Prepare prompts and inspect candidates

Read this module before prompt work or visual candidate review.

## Research before writing a prompt

Before you write a new release landscape prompt, do online research on real
places and documentary landscape photography for that setting.
Extract concrete architectural materials, weather cues, natural light angles,
and real camera setups instead of generic scene tropes.

## Write a naturalistic landscape prompt

Write one concise prompt in `tmp/scene-generation/<run>/prompt.txt`.
Avoid AI hype words (`photorealistic`, `hyperdetailed`, `8k`, `masterpiece`,
`cinematic`) because they produce plastic surfaces and synthetic HDR contrast.
Specify real photographic and optical constraints:

- **Style and medium**: Unretouched documentary or architectural landscape
  photograph with natural asymmetry, weathered surfaces, and muted real tones.
- **Camera and lens**: One real full-frame or medium-format body and prime lens
  (for example, a medium-format body with a 50 mm lens, or a full-frame
  rangefinder with a 35 mm lens).
- **Optical settings**: Concrete aperture (`f/5.6` to `f/8` for deep scenes,
  `f/2.8` for gentle foreground falloff), tripod shutter speed, and ISO.
- **Film or sensor profile**: Concrete stock or raw profile (for example, an
  ISO 400 color negative portrait film or ungraded digital RAW) with fine
  luminance grain and mild edge falloff.
- **Depth layers**: Clear foreground, midground, and distant planes with crisp
  straight verticals for clean parallax separation.
- **Natural light**: Real overcast, dusk, or available ambient light with local
  practical lamps, and no uniform full-frame color wash.
- **Realm Gate space**: One open, grounded spot for a stone archway when the
  scene enters release as a Visualizer preset.

Include explicit exclusions:

- No HDR sheen, glossy surfaces, hyper-saturation, or fantasy symmetry.
- No text, watermarks, logos, borders, frames, or user-interface overlays.
- No lit portal vortex unless the owner requests a baked prototype preview.
- No fisheye distortion, extreme tilt, or duplicated landmarks.

## Multi-angle view prompts

For multi-angle parallax prototypes of one location:

1. Generate the center view first from text and inspect it visually.
2. Pass the accepted center PNG with `--reference` to generate the left and
   right views.
3. Describe the exact camera translation (for example, a small horizontal shift
   left or right at the same lens focal length and eye height).
4. Command the edit to preserve every building, window, roof line, lantern,
   weather detail, and light color, and change only perspective parallax.

## Inspect each candidate

Open every `candidate.png` visually and inspect these criteria:

- Exact decoded PNG size (`2560x1440` or `3840x2160`) and opaque output.
- Naturalistic photographic realism free of glossy AI sheen, plastic texture,
  or synthetic HDR contrast.
- Straight architectural lines without melted facades, warped roofs, or extra
  limbs and artifacts.
- Clear foreground, midground, and distant depth separation.
- Absence of text, watermarks, borders, or accidental lit overlays.
- For multi-angle sets, stable building identity, window layouts, light, and
  true perspective parallax shift between views.

Keep agent inspection distinct from owner acceptance.
Do not copy an unapproved candidate into `assets/visualizer/`.
