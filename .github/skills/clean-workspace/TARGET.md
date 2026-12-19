# Cargo artifacts

Use the [target helper](scripts/target.py) from the project root in
PowerShell 7. It uses this checkout's `target/` even if `CARGO_TARGET_DIR`
points elsewhere.

## Audit

1. Measure the build directories.

   ~~~powershell
   $targetTool = '.github/skills/clean-workspace/scripts/target.py'
   python -I -B $targetTool
   ~~~

   **Check** — The command returns zero. If a link or read error stops
   the scan, report the path and keep the cache.
2. Report the total and the debug incremental cache separately.
   **Check** — Use these fields. Do not add rows that overlap.

   - `logical_bytes` counts all paths, as in Explorer.
   - `unique_bytes` counts each file once in the specified directory.
   - `exclusive_bytes` excludes files with other hard links outside it.
     Use this estimate for the space that removal can recover.

For a size question, stop here. For example, “Why is target so large?”
requires only the audit. Recent builds can have large incremental caches.
The [automatic pruner](../../../tools/runtime/prune-target.ps1) has a
separate purpose. [Development](../../../docs/DEVELOPMENT.md#version)
describes the version and time rules.

## Clear only the debug incremental cache

1. Check that the user authorizes removal of this cache.
   **Check** — “Clear the incremental cache” authorizes this step.
   “Clean the workspace” alone permits only a target audit.
2. Wait for Cargo and Rust builds to stop.
   **Check** — Record the free space and the release executable hash
   if the executable exists.
3. Use the command below. Do not use `cargo clean` or the general pruner
   for this request. Both can remove other artifacts.

   ~~~powershell
   python -I -B $targetTool --clear-incremental
   ~~~

   **Check** — The helper uses only `target/debug/incremental/`.
   It checks the Git scope and the session layout under the Cargo lock.
   On failure, inspect the remaining files. Do not force removal.
4. Repeat the audit before the next build.
   **Check** — The cache is empty or absent. Check the release hash,
   dependency directories and coverage results. Report the free space
   change separately. The next debug build can take longer.
