# Prunes obsolete versioned workspace artifacts in target/ without removing
# third-party dependency caches or the active release executable.
param(
    [string]$WorkspaceRoot = '',
    [string]$TargetDir = '',
    [int]$DebugMaxAgeMinutes = 1440,
    [int]$ReleaseGraceMinutes = 10,
    [switch]$Force,
    [switch]$IgnoreActiveBuilds,
    [switch]$WhatIf
)

$ErrorActionPreference = 'Stop'

if (-not $WorkspaceRoot) {
    $WorkspaceRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
}
if (-not $TargetDir) {
    if ($env:CARGO_TARGET_DIR) {
        $TargetDir = if ([IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)) {
            $env:CARGO_TARGET_DIR
        } else {
            Join-Path $WorkspaceRoot $env:CARGO_TARGET_DIR
        }
    } else {
        $TargetDir = Join-Path $WorkspaceRoot 'target'
    }
}
if (-not (Test-Path -LiteralPath $TargetDir -PathType Container)) {
    exit 0
}

$stampPath = Join-Path $TargetDir '.mixjam-last-prune'
$manifest = Join-Path $WorkspaceRoot 'Cargo.toml'
$version = ''
if ([IO.File]::Exists($manifest)) {
    $text = [IO.File]::ReadAllText($manifest)
    $version = [regex]::Match($text, '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
}
if (-not $Force -and -not $WhatIf -and [IO.File]::Exists($stampPath)) {
    $ageHours = ([DateTime]::UtcNow - [IO.File]::GetLastWriteTimeUtc($stampPath)).TotalHours
    $previous = [IO.File]::ReadAllText($stampPath).Trim()
    if ($ageHours -lt 24 -and $previous -eq $version) {
        exit 0
    }
}

if (-not $IgnoreActiveBuilds) {
    $buildTools = @('cargo', 'rustc', 'rustdoc', 'clippy-driver', 'cargo-clippy', 'cargo-llvm-cov')
    $active = Get-Process -Name $buildTools -ErrorAction SilentlyContinue
    if ($active) {
        exit 0
    }
}

$lockPath = Join-Path $TargetDir '.mixjam-prune.lock'
$lockStream = $null
try {
    $lockStream = [IO.File]::Open(
        $lockPath,
        [IO.FileMode]::OpenOrCreate,
        [IO.FileAccess]::ReadWrite,
        [IO.FileShare]::None
    )
} catch [IO.IOException] {
    exit 0
}

function Test-ReparsePoint([IO.FileSystemInfo]$item) {
    return (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0)
}

function Get-LatestWriteUtc([IO.DirectoryInfo]$dir) {
    $latest = $dir.LastWriteTimeUtc
    try {
        foreach ($child in $dir.EnumerateFileSystemInfos()) {
            if (Test-ReparsePoint $child) { continue }
            $childTime = if ($child -is [IO.DirectoryInfo]) {
                Get-LatestWriteUtc $child
            } else {
                $child.LastWriteTimeUtc
            }
            if ($childTime -gt $latest) {
                $latest = $childTime
            }
        }
    } catch {
        return [DateTime]::UtcNow
    }
    return $latest
}

function Get-ActiveBuildDirs([string]$profileDir) {
    $keep = @{}
    $fpDir = Join-Path $profileDir '.fingerprint'
    if (-not (Test-Path -LiteralPath $fpDir -PathType Container)) {
        return $keep
    }
    $newest = @{}
    foreach ($dir in ([IO.DirectoryInfo]::new($fpDir)).EnumerateDirectories()) {
        if ($dir.Name -notmatch '^(?<pkg>mixjam-(?:techno|ui)|legacy-format)-[0-9a-f]{16}$') {
            continue
        }
        $pkg = $Matches['pkg']
        foreach ($marker in @('run-build-script-build-script-build', 'build-script-build-script-build')) {
            $markerPath = Join-Path $dir.FullName $marker
            if ([IO.File]::Exists($markerPath)) {
                $key = "$pkg|$marker"
                $mtime = [IO.File]::GetLastWriteTimeUtc($markerPath)
                if (-not $newest.ContainsKey($key) -or $mtime -gt $newest[$key].Mtime) {
                    $newest[$key] = @{ Name = $dir.Name; Mtime = $mtime }
                }
            }
        }
    }
    foreach ($val in $newest.Values) {
        $keep[$val.Name] = $true
    }
    return $keep
}

$script:removedCount = 0
$script:removedBytes = [int64]0

function Measure-TreeBytes([string]$path) {
    $total = [int64]0
    try {
        $info = Get-Item -LiteralPath $path -Force -ErrorAction Stop
        if (Test-ReparsePoint $info) { return [int64]0 }
        if ($info -is [IO.FileInfo]) { return $info.Length }
        foreach ($file in [IO.Directory]::EnumerateFiles($path, '*', [IO.SearchOption]::AllDirectories)) {
            try {
                $fi = [IO.FileInfo]::new($file)
                if (($fi.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0) {
                    $total += $fi.Length
                }
            } catch {}
        }
    } catch {}
    return $total
}

function Remove-StaleEntry([IO.FileSystemInfo]$item) {
    if (Test-ReparsePoint $item) { return }
    if ($WhatIf) {
        $script:removedCount++
        $script:removedBytes += Measure-TreeBytes $item.FullName
        return
    }
    $bytes = Measure-TreeBytes $item.FullName
    try {
        if ($item -is [IO.DirectoryInfo]) {
            Remove-Item -LiteralPath $item.FullName -Recurse -Force -ErrorAction Stop
        } else {
            Remove-Item -LiteralPath $item.FullName -Force -ErrorAction Stop
        }
        $script:removedCount++
        $script:removedBytes += $bytes
    } catch {
        # Skip locked entries (for example files open in rust-analyzer).
    }
}

try {
    $nowUtc = [DateTime]::UtcNow
    $debugCutoffUtc = $nowUtc.AddMinutes(-[Math]::Max(0, $DebugMaxAgeMinutes))

    $wsDepPattern = '^(lib)?(mixjam_(techno|ui)|legacy_format)-[0-9a-f]{16}\.'
    $wsBuildDirPattern = '^(mixjam-(techno|ui)|legacy-format)-[0-9a-f]{16}$'
    $wsBuildPackages = @('mixjam-techno', 'mixjam-ui', 'legacy-format')
    $hashedExamplePattern = '^.+-[0-9a-f]{16}\.'

    # 1. target/debug/incremental: prune stale incremental session directories.
    $incDir = Join-Path $TargetDir 'debug\incremental'
    if (Test-Path -LiteralPath $incDir -PathType Container) {
        foreach ($entry in ([IO.DirectoryInfo]::new($incDir)).EnumerateFileSystemInfos()) {
            if (Test-ReparsePoint $entry) { continue }
            $mtimeUtc = if ($entry -is [IO.DirectoryInfo]) { Get-LatestWriteUtc $entry } else { $entry.LastWriteTimeUtc }
            if ($mtimeUtc -lt $debugCutoffUtc) {
                Remove-StaleEntry $entry
            }
        }
    }

    # 2. target/debug/deps: prune only stale hashed workspace crate artifacts.
    $debugDepsDir = Join-Path $TargetDir 'debug\deps'
    if (Test-Path -LiteralPath $debugDepsDir -PathType Container) {
        foreach ($entry in ([IO.DirectoryInfo]::new($debugDepsDir)).EnumerateFiles()) {
            if ($entry.Name -match $wsDepPattern -and $entry.LastWriteTimeUtc -lt $debugCutoffUtc) {
                Remove-StaleEntry $entry
            }
        }
    }

    # 3. target/debug/build: prune only stale workspace build script outputs.
    $debugBuildDir = Join-Path $TargetDir 'debug\build'
    if (Test-Path -LiteralPath $debugBuildDir -PathType Container) {
        $activeDebugBuildDirs = Get-ActiveBuildDirs (Join-Path $TargetDir 'debug')
        foreach ($sub in $wsBuildPackages) {
            $nested = Join-Path $debugBuildDir $sub
            if (Test-Path -LiteralPath $nested -PathType Container) {
                foreach ($entry in ([IO.DirectoryInfo]::new($nested)).EnumerateFileSystemInfos()) {
                    if (Test-ReparsePoint $entry) { continue }
                    $mtimeUtc = if ($entry -is [IO.DirectoryInfo]) { Get-LatestWriteUtc $entry } else { $entry.LastWriteTimeUtc }
                    if ($mtimeUtc -lt $debugCutoffUtc) {
                        Remove-StaleEntry $entry
                    }
                }
            }
        }
        foreach ($entry in ([IO.DirectoryInfo]::new($debugBuildDir)).EnumerateDirectories()) {
            if ($entry.Name -match $wsBuildDirPattern -and -not $activeDebugBuildDirs.ContainsKey($entry.Name) -and (Get-LatestWriteUtc $entry) -lt $debugCutoffUtc) {
                Remove-StaleEntry $entry
            }
        }
    }

    # 4. target/debug/examples: prune stale hashed example artifacts.
    $debugExamplesDir = Join-Path $TargetDir 'debug\examples'
    if (Test-Path -LiteralPath $debugExamplesDir -PathType Container) {
        foreach ($entry in ([IO.DirectoryInfo]::new($debugExamplesDir)).EnumerateFiles()) {
            if ($entry.Name -match $hashedExamplePattern -and $entry.LastWriteTimeUtc -lt $debugCutoffUtc) {
                Remove-StaleEntry $entry
            }
        }
    }

    # 5. target/release/{deps,build}: prune only workspace artifacts older than
    #    both the age cutoff and the earliest active top-level release output.
    $releaseCutoffUtc = $debugCutoffUtc
    $graceMinutes = [Math]::Max(0, $ReleaseGraceMinutes)
    $releaseAnchors = @(
        (Join-Path $TargetDir 'release\mixjam-techno.exe'),
        (Join-Path $TargetDir 'release\libmixjam_techno.rlib'),
        (Join-Path $TargetDir 'release\libmixjam_ui.rlib'),
        (Join-Path $TargetDir 'release\liblegacy_format.rlib')
    )
    foreach ($anchor in $releaseAnchors) {
        if ([IO.File]::Exists($anchor)) {
            $anchorCutoff = ([IO.File]::GetLastWriteTimeUtc($anchor)).AddMinutes(-$graceMinutes)
            if ($anchorCutoff -lt $releaseCutoffUtc) {
                $releaseCutoffUtc = $anchorCutoff
            }
        }
    }

    $releaseDepsDir = Join-Path $TargetDir 'release\deps'
    if (Test-Path -LiteralPath $releaseDepsDir -PathType Container) {
        foreach ($entry in ([IO.DirectoryInfo]::new($releaseDepsDir)).EnumerateFiles()) {
            if ($entry.Name -match $wsDepPattern -and $entry.LastWriteTimeUtc -lt $releaseCutoffUtc) {
                Remove-StaleEntry $entry
            }
        }
    }

    $releaseBuildDir = Join-Path $TargetDir 'release\build'
    if (Test-Path -LiteralPath $releaseBuildDir -PathType Container) {
        $activeReleaseBuildDirs = Get-ActiveBuildDirs (Join-Path $TargetDir 'release')
        foreach ($sub in $wsBuildPackages) {
            $nested = Join-Path $releaseBuildDir $sub
            if (Test-Path -LiteralPath $nested -PathType Container) {
                foreach ($entry in ([IO.DirectoryInfo]::new($nested)).EnumerateFileSystemInfos()) {
                    if (Test-ReparsePoint $entry) { continue }
                    $mtimeUtc = if ($entry -is [IO.DirectoryInfo]) { Get-LatestWriteUtc $entry } else { $entry.LastWriteTimeUtc }
                    if ($mtimeUtc -lt $releaseCutoffUtc) {
                        Remove-StaleEntry $entry
                    }
                }
            }
        }
        foreach ($entry in ([IO.DirectoryInfo]::new($releaseBuildDir)).EnumerateDirectories()) {
            if ($entry.Name -match $wsBuildDirPattern -and -not $activeReleaseBuildDirs.ContainsKey($entry.Name) -and (Get-LatestWriteUtc $entry) -lt $releaseCutoffUtc) {
                Remove-StaleEntry $entry
            }
        }
    }

    if (-not $WhatIf) {
        # The file time records the last prune. Its contents identify the build.
        [IO.File]::WriteAllText($stampPath, $version)
    } elseif ($script:removedCount -gt 0) {
        $mb = [Math]::Round($script:removedBytes / 1MB, 1)
        Write-Output ("Would prune {0} stale target entries ({1} MB)." -f $script:removedCount, $mb)
    }
} finally {
    if ($null -ne $lockStream) {
        $lockStream.Dispose()
    }
}

exit 0
