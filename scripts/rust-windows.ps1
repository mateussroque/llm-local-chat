param([Parameter(ValueFromRemainingArguments = $true)][string[]]$CargoArgs)

$ErrorActionPreference = 'Stop'
if (-not $CargoArgs -or $CargoArgs.Count -eq 0) { $CargoArgs = @('run') }
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) { throw 'Cargo não encontrado. Instale Rustup antes de continuar.' }

$gcc = Get-Command 'x86_64-w64-mingw32-gcc.exe' -ErrorAction SilentlyContinue
$gccPath = if ($gcc) { $gcc.Source } else { $null }
if (-not $gccPath) {
    $packages = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
    $winlibs = Get-ChildItem -LiteralPath $packages -Directory -Filter 'BrechtSanders.WinLibs.POSIX.MSVCRT*' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($winlibs) {
        $candidate = Join-Path $winlibs.FullName 'mingw64\bin\gcc.exe'
        if (Test-Path -LiteralPath $candidate) { $gccPath = $candidate }
    }
}
if (-not $gccPath) { throw 'WinLibs POSIX/MSVCRT não encontrado. Instale BrechtSanders.WinLibs.POSIX.MSVCRT pelo winget.' }

$gccBin = Split-Path -Path $gccPath -Parent
$env:PATH = "$gccBin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $gccPath
$env:CC_x86_64_pc_windows_gnu = $gccPath
$env:AR_x86_64_pc_windows_gnu = Join-Path $gccBin 'ar.exe'
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'hybrid-llm-chat-target'

$root = Split-Path -Path $PSScriptRoot -Parent
$manifest = Join-Path $root 'backend\Cargo.toml'
$command = $CargoArgs[0]
$rest = @(if ($CargoArgs.Count -gt 1) { $CargoArgs[1..($CargoArgs.Count - 1)] })
Push-Location $root
try {
    & $cargo +stable-x86_64-pc-windows-gnu $command --manifest-path $manifest @rest
    $result = $LASTEXITCODE
} finally {
    Pop-Location
}
exit $result
