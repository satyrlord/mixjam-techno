# PowerShell removes a bare `--` from positional arguments. To pass one to Cargo,
# use the named form: cargo.ps1 -CargoArguments @('test','--','--ignored')
param([Parameter(ValueFromRemainingArguments=$true)][string[]]$CargoArguments)

$ErrorActionPreference = 'Stop'

$subcommand = $null
for ($index = 0; $index -lt $CargoArguments.Length; $index++) {
    $arg = $CargoArguments[$index]
    if ($arg -eq '--') { break }
    if ($arg -cin '--config', '--color', '--explain', '-C', '-Z') {
        $index++
        continue
    }
    if ($arg -and $arg -notlike '-*' -and $arg -notlike '+*') {
        $subcommand = $arg
        break
    }
}
if ($subcommand -eq 'llvm-cov' -and $env:MIXJAM_ALLOW_LLVM_COV -ne '1') {
    [Console]::Error.WriteLine(
        "Blocked 'cargo llvm-cov': coverage runs are disabled by default due to runtime cost. Set MIXJAM_ALLOW_LLVM_COV=1 only when the owner explicitly invokes run-quality-gate and asks for a full gate or coverage run."
    )
    exit 1
}

$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$toolchainRoot = Join-Path (& (Join-Path $PSScriptRoot 'local-data-root.ps1')) 'toolchain'

$savedCargo = $env:CARGO_HOME
$savedRustup = $env:RUSTUP_HOME
$savedPath = $env:PATH
try {
    $env:CARGO_HOME = Join-Path $toolchainRoot 'cargo'
    $env:RUSTUP_HOME = Join-Path $toolchainRoot 'rustup'
    $env:PATH = (Join-Path $env:CARGO_HOME 'bin') + [IO.Path]::PathSeparator + $env:PATH
    $cargo = Join-Path $env:CARGO_HOME 'bin\cargo.exe'
    if (-not (Test-Path -LiteralPath $cargo)) { throw 'Run tools\runtime\install-rust.ps1 to install the local Rust toolchain.' }
    & $cargo @CargoArguments
    $result = $LASTEXITCODE
} finally {
    $env:CARGO_HOME = $savedCargo
    $env:RUSTUP_HOME = $savedRustup
    $env:PATH = $savedPath
}

if ($result -eq 0 -and $subcommand -and $subcommand -notin @('clean', 'fmt', 'metadata', 'version', 'help')) {
    $pruneScript = Join-Path $PSScriptRoot 'prune-target.ps1'
    if (Test-Path -LiteralPath $pruneScript) {
        try {
            & $pruneScript -WorkspaceRoot $workspace
        } catch {
            # Target pruning is best-effort and must not fail a successful Cargo run.
        }
    }
}

exit $result
