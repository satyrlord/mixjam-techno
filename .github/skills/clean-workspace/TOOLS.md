# Inventory and recovery tools

The [helper](scripts/workspace.py) uses the Python standard library and Git.
It has no removal command. Run the commands from the project root in
PowerShell 7. Use forward slashes in project paths.

## Inventory

1. Select the helper.

   ~~~powershell
   $tool = '.github/skills/clean-workspace/scripts/workspace.py'
   ~~~

   **Check** — The path identifies the project helper.
2. Run the command for each requested directory.

   ~~~powershell
   python -I -B $tool inventory tmp
   python -I -B $tool inventory local-data
   ~~~

   **Check** — Each command returns zero. Each direct child has one JSON
   record. An empty directory gives no records.

`logical_bytes` includes all readable file paths. Hard links can increase
this number. `linked_files` counts paths with more than one hard link.
`skipped` counts links, special files and read failures. A positive value
indicates an incomplete inventory. Use a narrower directory to locate
the affected group.

## Archive

1. Select an array of individual files from the private plan.

   ~~~powershell
   $files = @('local-data/research/closed/report.md', 'tmp/closed/chart.png')
   ~~~

   **Check** — Each path comes from the plan.
   The list excludes secrets and previous archives.
2. Create a separate ZIP for the group.

   ~~~powershell
   $result = ConvertTo-Json -InputObject $files -Compress | python -I -B -X utf8 $tool archive
   if ($LASTEXITCODE) { throw 'Keep the original files.' }
   $record = $result | ConvertFrom-Json
   ~~~

   **Check** — `$record.verified` identifies a new folder under
   `local-data/archive/`. The file count matches the plan.
   The helper compares each ZIP entry and each original with the manifest.
3. Record the ZIP digest and the recovery instructions in the private plan.
   **Check** — The plan identifies `files.zip` and `manifest.json`.
   The digest in `$record.sha256` has a separate copy.
4. Before any change to the originals, repeat the comparison.

   ~~~powershell
   python -I -B $tool verify $record.verified
   ~~~

   **Check** — The command returns zero. The ZIP digest matches the plan.
   Each original still has its initial identity and contents.

If an archive command fails, keep the originals.
Do not use partial output for recovery.

## Final check

1. After removal, check the ZIP against the manifest and the plan.

   ~~~powershell
   python -I -B $tool verify $record.verified --zip-only
   ~~~

   **Check** — The command returns zero. The ZIP digest matches the
   separate record. The file list matches the plan.

## Recovery

1. Repeat the final check.
   **Check** — The ZIP and all its entries pass.
2. Extract only the required entries to a new private directory.
   **Check** — Each path stays inside the directory.
   Each extracted file matches its size and SHA-256 digest in the manifest.
3. Restore the required files to their original project paths.
   **Check** — No file replaces a newer copy. Each restored file has the
   expected digest. The ZIP preserves file contents and paths only.
   Check permissions and hard links separately.
