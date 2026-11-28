# Test slop

Test slop gives no unique defect signal, gives false confidence, or checks the
wrong contract. It can also be unstable, or it can cost more than its evidence
is worth.

A smell starts an inspection. It does not prove that a test is slop.

## Contents

- [Qualification evidence](#qualification-evidence)
- [High-confidence candidates](#high-confidence-candidates)
- [Contract-tracing candidates](#contract-tracing-candidates)
- [Valid counterexamples](#valid-counterexamples)
- [Cleanup process](#cleanup-process)
- [Dispositions](#dispositions)

## Qualification evidence

Before you edit a candidate, identify its protected behavior and relevant
defect. Require current code, an owning contract, and a sibling test.

If evidence proves one of these findings, classify a test as slop:

- **No signal:** No observable postcondition exists, or the assertion is tautological.
- **False signal:** The expected value repeats the production algorithm or mock
  value.
- **Wrong contract:** The test checks an unowned internal detail.
- **Unreliable signal:** The test depends on leaked state, order, random input,
  or arbitrary delay.
- **Duplicate signal:** Another test catches the same defect under the same conditions.
- **Disproportionate cost:** The test adds maintenance or runtime without
  distinct evidence.

Coverage, test count, file size, mock count, and assertion count are not proof.
Coverage shows execution. It does not prove that a test checked a meaningful result.

## High-confidence candidates

Inspect these candidates first:

- empty bodies, tautologies, self-equality, and assertions that accept almost
  any result
- stale `#[ignore]` markers or disabled test modules
- files that current runner configuration cannot discover
- missing imports, feature-only compile failures, and fixtures that conflict
  with contracts
- a mocked subject under test
- assertions that repeat a configured mock result
- leaked environment variables, files, device state, or fixture state
- real sleeps, arbitrary timeouts, and immediate reads of eventual UI state
- native UI assertions that check coordinates only and hide user intent
- blind capture updates, unstable snapshots, and debug output

## Contract-tracing candidates

After you trace the contract, inspect these candidates:

- happy paths that omit owned failures or boundaries
- assertions on private methods or unowned call order
- expected values that restate production code
- mocks for fast deterministic collaborators
- several tests with the same setup and behavioral assertion
- one test that mixes unrelated behavior
- shared setup that hides or performs unused work
- broad snapshots that exceed the stable public contract
- built-artifact paths that add no integration or runtime evidence

## Valid counterexamples

If context proves one of these values, keep the test:

- the Rust test runner detects a panic, compile, callback, or non-panic contract
  without an explicit assertion
- several assertions describe one coherent outcome
- a table or literal makes boundaries clear
- a mock controls a slow, destructive, random, or external boundary
- exact interaction is the public contract
- a fixed wait is part of an explicit timing contract
- a focused snapshot owns a stable render, schema, or serialized value
- a simple test protects an important invariant
- small duplication improves isolation and local clarity

## Cleanup process

1. Read Cargo manifests, feature settings, production code, contract, test, and
   one sibling.
   Completion criterion: You know the runner, environment, fixtures, and claimed
   behavior.
2. Run the candidate unchanged with the narrowest configured command.
   Completion criterion: You record the pre-edit result and pre-existing failures.
3. State the unique behavior and defect for each candidate.
   Completion criterion: Each proposed edit has evidence beyond a smell name.
4. If static evidence cannot prove signal, put a controlled fault in an isolated
   copy when possible.
   Completion criterion: The test responds as predicted, and you discard the
   copy.
5. Select the smallest safe disposition.
   Completion criterion: The choice follows the rules below.
6. Run every changed test and the test suite that owns it.
   Completion criterion: The full affected suite passes, or you report a
   pre-existing blocker.
7. Report each disposition and skipped proof.
   Completion criterion: You account for every candidate and runtime area.

For a native UI test, build the release executable. Then run the capture
procedure in the
[UI verification](../../../docs/development/verification.md#ui-verification)
section of `docs/development/verification.md`, and inspect the images. That
section states what the captures do not verify.

## Dispositions

- **Keep:** The signal is unique, or material uncertainty remains.
- **Refactor:** A public result can replace an internal or unstable assertion.
- **Merge:** Distinct cases remain visible after the merge.
- **Delete:** The test is empty, irrecoverable, or proven duplicate.
- **Replace:** A meaningful contract test must preserve the only intended protection.
