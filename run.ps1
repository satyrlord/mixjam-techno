param(
    [string]$App = '',
    [string]$Mix = '',
    # Up to 9 library folders.
    [string[]]$Samples = @(),
    [double]$SourceBpm = 140,
    [switch]$Build,
    # Let a local agent operate the window. See docs/AGENT-CONTROL.md.
    [switch]$Agent,
    [int]$AgentPort = 0
)
$ErrorActionPreference = 'Stop'
$executable = Join-Path $PSScriptRoot 'target\release\mixjam-techno.exe'
Push-Location $PSScriptRoot
try {
    $exists = Test-Path -LiteralPath $executable
    $outdated = $false
    if ($exists) {
        # Each release changes the workspace version, thus a pull can leave an old executable.
        $manifest = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml')
        if ($manifest -notmatch '(?ms)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"') {
            throw 'Cannot read the workspace version in Cargo.toml.'
        }
        $sourceVersion = $Matches[1]
        $builtVersion = (Get-Item -LiteralPath $executable).VersionInfo.ProductVersion
        $outdated = $builtVersion -ne $sourceVersion
    }
    if ($Build -or $outdated -or -not $exists) {
        if ($outdated) { Write-Host "Building version $sourceVersion. The executable is version $builtVersion." }
        try {
            $localDataRoot = & (Join-Path $PSScriptRoot 'tools\runtime\local-data-root.ps1')
            if (Test-Path -LiteralPath (Join-Path $localDataRoot 'toolchain\cargo\bin\cargo.exe')) {
                & (Join-Path $PSScriptRoot 'tools\runtime\cargo.ps1') -CargoArguments @('build','--release','--locked')
            } else {
                & cargo build --release --locked
            }
            if ($LASTEXITCODE -ne 0) { throw 'The Rust build failed.' }
        } catch {
            # An automatic build must not prevent the start of a usable executable.
            if ($Build -or -not (Test-Path -LiteralPath $executable)) { throw }
            Write-Warning "$_ Version $builtVersion starts instead."
        }
    }
    $arguments = @('gui')
    if ($App) { $arguments += @('--app',$App) }
    foreach ($folder in $Samples) { $arguments += @('--samples',$folder) }
    if ($Samples) { $arguments += @('--source-bpm',$SourceBpm.ToString([Globalization.CultureInfo]::InvariantCulture)) }
    if ($Mix) { $arguments += @('--mix',$Mix) }
    if ($AgentPort) { $arguments += @('--agent-port',$AgentPort) } elseif ($Agent) { $arguments += '--agent' }
    # Wait for the Windows GUI process before reading its exit code.
    & $executable @arguments | Out-Host
    if ($LASTEXITCODE -ne 0) { throw 'The application reported an error.' }
} finally { Pop-Location }
