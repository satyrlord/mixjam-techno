---
name: full-code-review
description: >
  Review a MixJam Techno change set against current code and product contracts.
  Use for a diff, branch, pending work, or repair of confirmed review findings.
---

# Review MixJam Techno code

Start with a read-only review. Only when the user asks for fixes, repair
findings.

## 1. Set the scope

1. Inspect the worktree status and the complete diff.
   Completion criterion: Every modified path is listed.
2. Inspect untracked files and recent history.
   Completion criterion: Every new or excluded path has a disposition.
3. Before you edit, identify the user changes that exist.
   Completion criterion: The repair scope does not include unrelated work.
4. Read each scoped file.
   Completion criterion: The changed behavior in each file is understood.
5. Read the callers and tests of each scoped file.
   Completion criterion: You can describe the changed behavior and its
   consumers.
6. Read the documents that own the changed behavior:
   - the owner's current decisions and the product and compatibility
     authorities that the Toolchain and folders section of
     [docs/DEVELOPMENT.md](../../../docs/DEVELOPMENT.md) names, for product
     scope
   - `docs/ARCHITECTURE.md` and the architecture pages that apply, for
     application ownership
   - `docs/DESIGN.md` for native UI work

   Completion criterion: Each changed behavior has a current contract or a
   stated gap.
7. Map the affected behavior to current tests and artifact evidence.
   Completion criterion: Each check that applies has the status pass, fail,
   blocked, or not run.

Use original product artifacts and measured behavior to assess parity claims.
If skills are in scope, read them once in `.github/skills`. The folders
`.agents/skills`, `.claude/skills`, and `.codex/skills` link to it.

## 2. Review each affected boundary

1. Check each item in this list that applies to the change:
   - product behavior, compatibility limits, and acceptance evidence
   - Rust crate, `Session`, engine, native UI, and composition ownership
   - typed edits, history, gesture boundaries, and project validation
   - JSON schema, migrations, import rejection, and file replacement
   - product and sample identity, catalogs, WAV folders, and source tempo
   - render timing, channel routing, recording, device lifetime, and background
     work
   - native input, focus, accessibility, layout, and bundled assets
   - original-product parity claims
   - focused tests, both Cargo feature sets, release artifact, visual, and audio
     evidence

   Completion criterion: Each item that applies has a result from current source
   and evidence.
2. If a confirmed defect needs a common repair pattern, read
   [REFERENCE.md](REFERENCE.md).
   Completion criterion: The remedy agrees with the owning contract.
3. If you use subagents, start at most two. Set each one to
   Sonnet | Hydrogen | Luna, unless the review area is high risk.
   Completion criterion: Each subagent has a stated model and scope.

A unit test that passes does not prove native interaction, physical audio, or
original-product parity. Do not use a file-size limit. Check ownership,
cohesion, and edit cost.

## 3. Report findings

1. Order the confirmed findings by user impact and release risk.
   Completion criterion: Blocking findings come first.
2. For each finding, give the path, location, broken contract, evidence, impact,
   and remedy.
   Completion criterion: Another agent can reproduce each finding.
3. Account for every scoped path and affected contract.
   Completion criterion: The report keeps findings separate from areas that
   you did not verify.

Until current evidence confirms them, treat existing review comments as
hypotheses. If you confirm no defect, say so and state the limits of the review.

## 4. Repair when the user asks

1. Fix each confirmed defect within the permitted scope.
   Completion criterion: The repair removes the stated cause.
2. Add a focused regression check for each behavior repair.
   Completion criterion: The check fails for the defect and passes for the
   repair.
3. Run the checks that apply, with the `run-quality-gate` skill.
   Completion criterion: Each affected check has a current result.
4. Review the final diff and the workspace state.
   Completion criterion: Each accepted finding has a fix or a stated blocker.

If a clean context is available for a broad or high-risk repair, get an
independent review. Unless the user asks, do not stage, commit, or publish as
part of a review.

## Completion criterion

The review accounts for each scoped path, contract, and verification result.
Every finding has reproducible evidence and a remedy that an agent can apply.
Each requested repair has direct regression evidence and current check results.
