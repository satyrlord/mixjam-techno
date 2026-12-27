---
name: deslop
description: >
  Find or remove slop in code, UI, prose, data, configuration, and tests.
  Use for a slop audit or cleanup of a draft, diff, branch, or file set.
  Also use to make technical prose conform to ASD-STE100.
---

# Find or remove slop

**Slop** conflicts with a contract, obscures information, or adds work without
a purpose. Judge the artifact. Do not guess who wrote it.

## 1. Set the scope

1. Select the requested action.
   For an audit, report findings without a rewrite or file changes.
   For cleanup, edit only the requested material.
   Completion criterion: You know if the user wants findings or corrections.
2. Identify the material in scope from the table.
   Completion criterion: You can name the input or revisions to compare.

| Request | Scope |
| --- | --- |
| Supplied draft or patch | Only the supplied text or changed lines. Return the result in the reply unless the user specifies a file. |
| Current branch | Compare the merge base with `HEAD`. For a target of `main`, use `git diff main...HEAD`. Read the committed versions. Exclude pending work. |
| Pending work | Inspect `git diff --cached`, `git diff`, and the files from `git ls-files --others --exclude-standard`. |
| Named paths | Include tracked and untracked first-party files within those paths. |
| No narrower scope | Include tracked and untracked first-party source, documentation, data, configuration, and tests. |

For a diff, use unchanged lines as context only. If the target branch is
unknown, check the pull request or local Git references. If the base remains
uncertain, report the gap. Do not extend the review to the entire repository.

## 2. Establish the baseline

1. For repository work, record the revision and worktree status.
   Completion criterion: The inventory separates scoped changes from other work.
2. List the scoped items by family.
   Unless the user requests them, exclude generated files, vendor files,
   lockfiles, and binary assets.
   Completion criterion: Each exclusion has a reason.
3. Read each applicable reference.
   - [CODE.md](CODE.md) for source code
   - [UI.md](UI.md) for visual elements and interface text
   - [PROSE.md](PROSE.md) for drafts, documentation, skills, agent definitions,
     and other prose
   - [DATA.md](DATA.md) for data and configuration
   - [TEST.md](TEST.md) for tests

   Completion criterion: You covered all families in each item.
4. Read each scoped file and a representative sibling in full.
   For a draft or excerpt, use the supplied context.
   Completion criterion: You know the local conventions and gaps in evidence.

## 3. Prove each candidate

1. Compare the candidate with its contract, siblings, and consumers.
   Completion criterion: You can state what a reader or caller loses if you
   remove it, or which evidence you lack.
2. For a test, use the qualification evidence in [TEST.md](TEST.md).
   Completion criterion: You can name the defect the test detects or the gap
   in its protection.
3. Classify the candidate.
   - Keep a difference that serves a purpose.
   - Flag proven slop with its location, evidence, and effect.
   - Leave an unresolved item intact. Name the check that can settle it.

   Completion criterion: Each decision has a reason beyond a pattern match.
   Do not use tone, syntax, file size, counts, or coverage alone as proof.

For reachability, use `dead-code-audit` in the same mode.
For an audit, go to section 5.

## 4. Remove proven slop

For tests, apply the cleanup process in [TEST.md](TEST.md) throughout this
section. Run the unchanged test before you edit it.

1. Before each edit, check the current text against the baseline.
   If other work overlaps the candidate, reassess it before you edit.
   Completion criterion: The edit preserves concurrent changes.
2. Make the smallest correction that resolves the finding.
   Completion criterion: The correction preserves behavior, facts, constraints,
   and voice.
3. After each group of related edits, run the narrowest applicable check.
   For repository changes, use the
   [checks for the change type](../run-quality-gate/REFERENCE.md).
   Completion criterion: Each check passes or has a documented failure or gap.

## 5. Verify and report

1. Read the scoped material again in full.
   Completion criterion: Each finding still applies or has a verified fix.
2. For repository work, compare the final diff and status with the inventory.
   Completion criterion: Each edit matches a finding. No unrelated work changed.
3. Give the requested result first.
   For an audit, list the findings or state that you found none.
   For draft cleanup, return the corrected text.
   For file edits, summarize the changes.
   Completion criterion: The report accounts for exclusions, unresolved items,
   and check results. For files, give the counts of edited and unchanged files.

## Completion criterion

An audit leaves the material intact. After cleanup, no proven slop remains
in scope. Correct any new failure before you claim success. Report blocked
checks separately from failures that you reproduced before the edits.
