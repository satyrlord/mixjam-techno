# Generate an opaque Flare landscape backdrop

Read this module only before a Flare dry run or live API request.
API means application programming interface.

## Keep the route narrow

Use Flare only for an opaque 16:9 Visualizer landscape backdrop at `2560x1440`
or `3840x2160` pixels.
Use the repository helper with `--asset-role scene-background` and
`--background opaque`.
The helper sends `gpt-image-2.6-flare`, high quality, and PNG output.
Do not use Flare for cropped archway patches, UI icons, or transparent overlays.
For archway inpainting on an accepted backdrop, use
[visualizer-backdrop](../../visualizer-backdrop/SKILL.md).

The helper reads the environment variable `OPENAI_API_KEY`. If the variable is
not set, it reads the key from ignored, untracked `.env.local`.
Do not print the variable, the full environment, or `.env.local`. Do not pass
the key on the command line.
The helper uses the fixed OpenAI endpoint in `scripts/openai-api.ts`.
It never prints or saves provider error bodies.
If `OPENAI_API_KEY` is absent, report the block and stop.

## Plan and dry run

Run all commands from the repository root with Node 26 or newer.

Check the route first:

```text
node .github/skills/generate-scene-openai/scripts/scene-image.ts plan --asset-role scene-background --size 2560x1440 --background opaque
```

Run a dry run before every live request:

```powershell
node .github/skills/generate-scene-openai/scripts/scene-image.ts generate `
  --asset-role scene-background --prompt tmp/scene-generation/run/prompt.txt `
  --out tmp/scene-generation/run/output --size 2560x1440 --background opaque --dry-run
```

The dry run validates the prompt file, reference images, output path, and
payload without network access or key reads.
Remove `--dry-run` only for an owner-authorized live request.

## Send one live request

Use text-only generation for a base scene.
For a secondary camera angle or controlled edit of an inspected base scene,
pass one `--reference <local-image>` for each reference image (up to 16).
Use a fresh directory inside `tmp/` for each run.

```powershell
node .github/skills/generate-scene-openai/scripts/scene-image.ts generate `
  --asset-role scene-background --prompt tmp/scene-generation/angle-left/prompt.txt `
  --reference tmp/scene-generation/angle-center/output/candidate.png `
  --out tmp/scene-generation/angle-left/output --size 2560x1440 --background opaque
```

The helper writes `request-record.json`, `status.json`, `candidate.png`,
`generation.json`, and `inspection.json` in the output directory.
It sends one request with zero automatic retries.
After a timeout or failure, inspect `status.json` before any new run.
Do not repeat a request whose billing outcome is unknown.

## Inspect a saved PNG

Verify any saved PNG with the `inspect` command:

```text
node .github/skills/generate-scene-openai/scripts/scene-image.ts inspect --input tmp/scene-generation/run/output/candidate.png --size 2560x1440
```

Then complete the visual review in [prompt-and-review.md](prompt-and-review.md).
