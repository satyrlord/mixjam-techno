# Code slop

For a diff, compare each addition with the original code and nearby functions.
Separate the intended change from incidental edits.

## Comments and errors

Inspect these candidates:

- comments that only restate clear code
- comments that duplicate Rust type or function names
- swallowed errors that hide distinct failures
- debug logs in production paths
- commented implementations and expired migration notes

Keep comments that explain a format, lifecycle, native UI, audio, or
architecture constraint. A comment that names a lock adds little. A comment
that explains why the audio callback cannot wait for the lock prevents errors.

## Types and control flow

Inspect these candidates:

- unchecked conversions or `unwrap` calls that bypass an available error path
- type overrides such as `as any` or `# type: ignore` that hide a mismatch
- guards already guaranteed by a documented caller contract
- broad catches that hide actionable failures
- half-renamed symbols and abandoned imports
- local flags that duplicate an owned state model

Before you remove a guard, check every entry path and the error policy.
Validation in a dialog gives no guarantee for a project that loads from disk.
Keep checks at input boundaries. Keep a conversion if the interface requires
it. If a cast hides a defect, report the defect separately from cleanup.

## Structure and dependencies

Inspect these candidates:

- helpers that duplicate a current utility
- imports with no current package or export
- local Python imports where the module normally imports at the top
- wrappers that hide no policy or complexity
- types that duplicate an owned contract
- environment values outside an existing configuration seam

Before you move an import, check for optional packages, cycles, and effects
at startup. For example, a local import can keep `--help` available without an
audio driver. Keep constants that express intentional limits.

## Style

Match the file family for imports, extensions, quotes, indentation, punctuation,
and blank lines. If the repository formatter owns those rules, use it.
