---
name: generate-scene-openai
description: >
  Generate or edit opaque 1440p or 4K MixJam Techno Visualizer landscape
  backdrops and multi-angle scene prototypes through the OpenAI Flare image API.
---

# Generate Visualizer landscapes with OpenAI Flare

This skill produces opaque `2560x1440` or `3840x2160` landscape PNG candidates
in `tmp/scene-generation/` with `gpt-image-2.6-flare`.
Do not use Flare for cropped Realm Gate archway patches or small UI assets.
For release backdrop integration, mask creation, and `RealmGate` calibration,
follow [visualizer-backdrop](../visualizer-backdrop/SKILL.md).

## Branches

| Request | Size | Endpoint | Output destination |
| --- | --- | --- | --- |
| Prototype or multi-angle test | `2560x1440` | `generations` or `edits` | `tmp/scene-generation/` |
| New or replacement 4K base landscape | `3840x2160` | `generations` or `edits` | `tmp/scene-generation/` until owner approval |
| Route plan without paid calls | `2560x1440` or `3840x2160` | None (`plan` or `--dry-run`) | Terminal JSON report only |

## Step 1: Confirm scope and authorization

1. Read `AGENTS.md` and confirm the owner authorized paid Flare API requests,
   the target count, and the target size (`2560x1440` or `3840x2160`).
   Completion criterion: Target count, size, and live-request authorization are
   recorded.
2. Choose one fresh run folder inside `tmp/scene-generation/` for each planned
   request.
   Completion criterion: Every planned output path is inside `tmp/` and does
   not exist on disk.

## Step 2: Research references and prepare prompts

1. For any new release candidate scene, run online research on real locations,
   documentary landscape photography, and real camera optics before you write
   the prompt.
   Completion criterion: Real location cues, camera body, lens, aperture, and
   film or sensor notes are recorded in your prompt notes.
2. Read [references/prompt-and-review.md](references/prompt-and-review.md) and
   write each prompt to `tmp/scene-generation/<run>/prompt.txt`.
   Completion criterion: Each prompt file exists and uses concrete photographic
   settings without AI hype words.
3. For reference-guided angles or edits, inspect every local reference image
   before use.
   Completion criterion: Every reference image is visually verified as a static
   PNG, JPEG, or WebP under 50 MB.

## Step 3: Validate the request with a dry run

1. Read [references/api-generation.md](references/api-generation.md).
   Completion criterion: You know the helper arguments, key rules, and no-retry
   rules.
2. Run `scripts/scene-image.ts plan` and `scripts/scene-image.ts generate` with
   `--dry-run` for each planned request.
   Completion criterion: Every dry run outputs `requestConstructed: true` and
   `networkRequest: false`.

## Step 4: Execute authorized Flare requests

1. For a multi-angle set, run the center view first and inspect its
   `candidate.png` before you send left or right reference edits.
   Completion criterion: The center candidate passes visual review before
   dependent edit requests run.
2. Run `scripts/scene-image.ts generate` without `--dry-run` using a fresh
   `--out` path for each authorized image.
   Completion criterion: Each run saves `request-record.json`, `status.json`,
   `generation.json`, `inspection.json`, and `candidate.png`.
3. Stop after an authentication failure, refusal, quota error, or timeout with
   an unknown billing outcome.
   Completion criterion: Zero automatic retries or duplicate paid requests occur.

## Step 5: Inspect candidates and hand off

1. Inspect every `candidate.png` visually against
   [references/prompt-and-review.md](references/prompt-and-review.md).
   Completion criterion: Measured size, visual defects, and multi-angle
   consistency facts are recorded.
2. Keep unapproved candidates out of `assets/visualizer/`. If the owner
   approves a `3840x2160` base for release, hand off to
   [visualizer-backdrop](../visualizer-backdrop/SKILL.md) to paint the gate,
   create the RGBA mask, generate the surface map (its step 6), and update
   `CREDITS.md` and `assets/visualizer/README.md`.
   Completion criterion: Release assets change only after owner approval.

## Completion criterion

The work is complete when every authorized candidate is generated in `tmp/`,
decoded at exact `2560x1440` or `3840x2160`, visually reviewed, and reported
with exact file paths, model name (`gpt-image-2.6-flare`), and open defects.
