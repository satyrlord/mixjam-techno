---
name: create-skill
description: >
  Create, change, or audit a repository skill: its triggers, steps, completion
  criteria, references, and writing.
---

# Create predictable skills

A skill makes an agent use a predictable process. It does not make the output
the same on each run.

If a term in this skill needs a definition, read [GLOSSARY.md](GLOSSARY.md).

## 1. Set the contract

1. Read the repository instructions.
   Completion criterion: Every rule that applies is in your active checklist.
2. Read the complete current skill.
   Completion criterion: Every existing user change and current branch is in
   your notes.
3. Collect a concrete request example for each valid branch.
   Completion criterion: Each branch has a trigger, an output, a boundary, and a
   failure case.
4. Unless the user asks for a user-invoked skill only, keep the skill
   model-invoked.
   Completion criterion: The invocation policy agrees with the user's request.

## 2. Design the information hierarchy

1. Put the ordered actions in `SKILL.md`.
   Completion criterion: The process has one clear order.
2. End each step with a checkable completion criterion.
   Completion criterion: The agent can tell complete work from incomplete work.
3. Keep the rules that every branch needs in `SKILL.md`.
   Completion criterion: No branch depends on a core rule in a reference file.
4. Move branch-only facts and examples to reference files that `SKILL.md` links
   directly (progressive disclosure).
   Completion criterion: Each context pointer states when to read its target.
5. Give each meaning one owner (single source of truth).
   Completion criterion: No instruction, definition, command list, or policy has
   a second owner.
6. Point to the external repository document when that document owns a fact.
   Completion criterion: The skill cites the external owner without copying it.
7. If one skill has two unrelated triggers or processes, split it (granularity).
   Completion criterion: Each skill has one action and one process.

If a reference file is long, add a contents list. If a test shows premature
completion of a step, make its criterion more precise. If later steps still
cause it, split the sequence.

## 3. Write the skill

1. Start the description with the action.
   Completion criterion: The description states each distinct trigger once,
   without synonyms.
2. Write each procedure as numbered imperative steps.
   Completion criterion: Each numbered step has one action.
3. Apply the Writing policy: ASD-STE100 section of
   [deslop/PROSE.md](../deslop/PROSE.md).
   Completion criterion: The text passes the STE checks in that file.
4. Keep code, identifiers, paths, and command syntax unchanged.
   Completion criterion: Prose edits did not change a technical token.
5. Remove sediment, duplication, sprawl, and no-op instructions.
   Completion criterion: Each remaining sentence changes behavior or supplies
   necessary reference.

## 4. Validate the package

1. Check that `name` is the folder name in hyphen case.
   Completion criterion: The `name` field matches the folder name.
2. Check that frontmatter uses only `name`, `description`, `license`,
   `allowed-tools`, and `metadata`, and that `description` has no angle
   brackets.
   Completion criterion: Frontmatter has no forbidden key or angle bracket.
3. Check each relative link and each anchor.
   Completion criterion: Every relative link resolves, `SKILL.md` has no
   `#fragment` link, and reference-file anchors resolve.
4. Run the Codex quick validator on each changed skill folder:
   `python <codex-home>/skills/.system/skill-creator/scripts/quick_validate.py`
   `<skill-folder>`. `<codex-home>` is `CODEX_HOME`, or `.codex` in the user's
   home folder. The validator needs PyYAML.
   Completion criterion: Every run prints `Skill is valid!`, or the report
   states that the computer lacks the validator.
5. Test each changed branch with a realistic request or artifact. For a simple
   instruction change, a written walkthrough is sufficient.
   Completion criterion: Each branch follows its process without hidden context.
6. After validation, re-read the complete package.
   Completion criterion: No defect in a criterion, trigger, reference, or STE
   rule remains.

For a forward test of a complex skill or a skill with many changes, use a clean
context.
Give the test agent the request and the raw artifacts. Do not give it the
expected answer or the earlier audit findings.

## Completion criterion

The work is complete when each branch has a clear trigger and result. The
package checks pass, and each remaining instruction has a clear purpose.
