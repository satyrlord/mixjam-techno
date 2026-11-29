---
name: run-quality-gate
description: >
  Run or repair MixJam Techno's documented Rust and native-artifact checks.
  Use for repository checks, build failures, or release readiness.
---

# Run the MixJam Techno quality gate

The repository documents own the check commands. This skill owns the order,
the status of each check, and the report. Run each command exactly as its
owner writes it, through `tools/runtime/cargo.ps1` for Cargo. Keep the exact
command results.

## 1. Select the branch

1. If the user asks for results only, use verify mode.
   Completion criterion: You do not change source, tests, or configuration.
2. If the user asks for fixes, use repair mode.
   Completion criterion: The permitted repair scope is explicit.

Do not add suppressions, exclusions, disabled rules, or lower thresholds without
explicit approval.

## 2. Find the current gate

1. Read `docs/ARCHITECTURE.md`, `docs/DEVELOPMENT.md`, the Cargo manifests, and
   the affected source or tests. Also read the product and compatibility
   authorities that the Toolchain and folders section of
   [docs/DEVELOPMENT.md](../../../docs/DEVELOPMENT.md) names.
   Completion criterion: Applicable contracts and documented checks are listed.
2. Before you run `tools/runtime/cargo.ps1` or any verifier, read its code.
   Completion criterion: The toolchain, the inputs, and the side effects are
   recorded.
3. Read the Applicability section of [REFERENCE.md](REFERENCE.md).
   Completion criterion: The phase rule for the scope is selected.
4. Take a worktree baseline.
   Completion criterion: Changed and untracked paths before any check are
   recorded.
5. Mark each documented check as applicable, blocked, or not available.
   Completion criterion: Every check has one current status.
6. Compare the package version in `Cargo.toml` with the version that `cargo.ps1`
   writes from the current commit count.
   Completion criterion: Any version mismatch between the two files is noted.
7. In verify mode, if the versions differ, run the `cargo.ps1` checks in an
   isolated checkout with the same changes. If no isolated checkout is
   available, report those checks as blocked.
   Completion criterion: Verify mode does not rewrite the user's manifests.

If a check is necessary but has no documented procedure, report the gap. Do not
invent a pass.

## 3. Run the checks that apply

1. Run each command in the Checks section of
   [docs/DEVELOPMENT.md](../../../docs/DEVELOPMENT.md).
   Completion criterion: Each command has a current result or a documented
   skip reason.
2. Run `python tools/measure-change.py` without `--lcov`, and obey the coverage
   rules in the Change measurements section of
   [docs/DEVELOPMENT.md](../../../docs/DEVELOPMENT.md).
   Completion criterion: Measurement results match the permitted coverage mode.
3. When the built executable matters, build the release binary as `AGENTS.md`
   states.
   Completion criterion: The release build passed or its failure is recorded.
4. For native font assets, run the font check in
   [assets/fonts/README.md](../../../assets/fonts/README.md).
   Completion criterion: The font check has a current result.
5. For visual assets, run the raster check in the Visual assets section of
   [docs/DEVELOPMENT.md](../../../docs/DEVELOPMENT.md).
   Completion criterion: No tracked or non-ignored file contains an SVG asset.
6. For visual assets, run the `--check` command that the `README.md` of each
   affected `assets/` folder names.
   Completion criterion: Each prepared asset matches, or the report names the
   missing private input.
7. For UI changes, run the capture procedure in the UI verification section of
   [docs/development/verification.md](../../../docs/development/verification.md)
   against the release build.
   Completion criterion: The capture procedure has a current result.
8. For UI changes, inspect the captures at each size in that section.
   Completion criterion: Each capture has a recorded visual result.
9. For import, project, render, or audio changes, run the focused tests that
   apply.
   Completion criterion: Each focused test has a current result.
10. For those changes, run built-artifact scenarios with representative files.
    Completion criterion: Each scenario has a current result.
11. Record device behavior, listening, and clean-machine checks separately.
    Completion criterion: No check takes its result from a different check.
12. In verify mode, after a failure, run the independent checks that are safe.
    Completion criterion: Each safe check that does not depend on the failure
    has a current result.
13. In repair mode, read the Stop conditions section of
    [REFERENCE.md](REFERENCE.md) before each fix.
    Completion criterion: You continue only if the next fix needs no product
    decision, policy change, or larger scope, and has a verifier.
14. In repair mode, record the exact diagnostic before you edit.
    Completion criterion: The record names the failed check and its message.
15. In repair mode, fix the smallest root cause.
    Completion criterion: The edit addresses only the recorded failure.
16. In repair mode, run the same check again.
    Completion criterion: The same check passes, or you report a blocker.

## 4. Report the gate

1. Report each command or documented procedure, its status, and short evidence.
   Completion criterion: Each check is `pass`, `fail`, `blocked`, or
   `not available`.
2. Keep pre-existing failures separate from failures that the scoped change
   causes.
   Completion criterion: Each attribution has repository evidence.
3. Claim an overall pass only if every necessary check that applies passes.
   Completion criterion: The overall status follows from the individual results.

Do not invent a coverage percentage or change the meaning of a configured
threshold. Report the capture limits that the UI verification section of
[docs/development/verification.md](../../../docs/development/verification.md)
states. Do not report a display scale that it excludes from scope.

## Completion criterion

Verify mode is complete when all safe checks that apply have a current status.
Repair mode is complete when you fix and check again each root cause in scope.
State every unavailable check, blocker, and runtime area that you did not
verify.
A focused check does not prove an overall pass.
