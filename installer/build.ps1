# Builds target/release/harbor-vault-<version>-setup.exe (unsigned).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$programs = ${env:ProgramFiles(x86)}

# GPUI compiles its release shaders with fxc.exe from the Windows SDK.
if (-not $env:GPUI_FXC_PATH) {
    $env:GPUI_FXC_PATH = Get-ChildItem "$programs\Windows Kits\10\bin\*\x64\fxc.exe" |
        Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName
    if (-not $env:GPUI_FXC_PATH) { throw 'fxc.exe not found: install the Windows SDK' }
}
$makensis = "$programs\NSIS\makensis.exe"
if (-not (Test-Path $makensis)) { throw 'makensis.exe not found: install NSIS 3' }

# A static C runtime, so the app starts without the Visual C++ redistributable.
$flags = $env:RUSTFLAGS
$env:RUSTFLAGS = '-C target-feature=+crt-static'
Push-Location $root
try {
    cargo build --release --locked --bin harbor-vault --bin harbor-vault-proxy
    if ($LASTEXITCODE) { throw 'cargo build failed' }
    & $makensis /V2 /WX installer\harbor-vault.nsi
    if ($LASTEXITCODE) { throw 'makensis failed' }
} finally {
    Pop-Location
    $env:RUSTFLAGS = $flags
}
Get-Item "$root\target\release\harbor-vault-*-setup.exe"
