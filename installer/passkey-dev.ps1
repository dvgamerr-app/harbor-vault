# Registers a development build as a Windows passkey provider for the current user.
# Needs Developer Mode and Windows 11 24H2 or later. Run in Windows PowerShell:
#   powershell -ExecutionPolicy Bypass -File installer/passkey-dev.ps1 [-Remove]
param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$folder = "$root\target\passkey-dev"
$log = "$env:LOCALAPPDATA\Harbor Vault\passkey-provider.log"

function Invoke-Provider($command) {
    $run = Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\harbor-vault-passkey.exe" $command -Wait -PassThru
    if ($run.ExitCode) { throw "$command failed: $(Get-Content $log -Tail 1)" }
}

$package = Get-AppxPackage HarborVault.Dev
if ($Remove) {
    if (-not $package) { 'The development package is not installed'; return }
    # Removing the package also removes a provider that Windows no longer finds.
    try { Invoke-Provider unregister } catch { Write-Warning $_ }
    $package | Remove-AppxPackage
    'Removed'
    return
}

Push-Location $root
try {
    cargo build --bin harbor-vault --bin harbor-vault-passkey
    if ($LASTEXITCODE) { throw 'cargo build failed' }
} finally { Pop-Location }

$null = New-Item -ItemType Directory -Force $folder
Copy-Item "$root\target\debug\harbor-vault.exe", "$root\target\debug\harbor-vault-passkey.exe" $folder
Copy-Item "$PSScriptRoot\passkey-dev.xml" "$folder\AppxManifest.xml"
# The last image in the icon file is a 256 pixel PNG. System.Drawing garbles it.
[byte[]]$icon = [IO.File]::ReadAllBytes("$root\assets\app\app.ico")
$entry = 6 + 16 * ([BitConverter]::ToUInt16($icon, 4) - 1)
$start = [BitConverter]::ToUInt32($icon, $entry + 12)
$end = $start + [BitConverter]::ToUInt32($icon, $entry + 8) - 1
[IO.File]::WriteAllBytes("$folder\logo.png", $icon[$start..$end])

Add-AppxPackage -Register "$folder\AppxManifest.xml" -ForceUpdateFromAnyVersion
Invoke-Provider register
Get-Content $log -Tail 1
