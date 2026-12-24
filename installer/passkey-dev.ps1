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
# Windows refuses a changed package with the version that is already installed.
$now = Get-Date
$version = '0.1.{0}.{1}' -f ($now - [datetime]'2026-01-01').Days, [int][math]::Floor($now.TimeOfDay.TotalSeconds / 2)
(Get-Content -Raw "$PSScriptRoot\passkey-dev.xml").Replace('Version="0.1.0.0"', "Version=`"$version`"") |
    Set-Content -Encoding UTF8 "$folder\AppxManifest.xml"
# The last image in the icon file is a 256 pixel PNG. System.Drawing garbles it.
[byte[]]$icon = [IO.File]::ReadAllBytes("$root\assets\app\app.ico")
$entry = 6 + 16 * ([BitConverter]::ToUInt16($icon, 4) - 1)
$start = [BitConverter]::ToUInt32($icon, $entry + 12)
$end = $start + [BitConverter]::ToUInt32($icon, $entry + 8) - 1
[IO.File]::WriteAllBytes("$folder\logo.png", $icon[$start..$end])

# Windows draws the icon on a plate in the accent color unless the package has unplated images.
$images = "$root\target\passkey-dev-images"
$null = New-Item -ItemType Directory -Force $images
Copy-Item "$folder\logo.png" $images
Add-Type -AssemblyName System.Drawing
$logo = [Drawing.Image]::FromFile("$images\logo.png")
foreach ($size in 16, 20, 24, 32, 40, 48, 64, 256) {
    $image = New-Object Drawing.Bitmap $size, $size
    $canvas = [Drawing.Graphics]::FromImage($image)
    $canvas.InterpolationMode = 'HighQualityBicubic'
    $canvas.PixelOffsetMode = 'HighQuality'
    $canvas.DrawImage($logo, 0, 0, $size, $size)
    foreach ($form in 'unplated', 'lightunplated') {
        $image.Save("$images\logo.targetsize-${size}_altform-$form.png")
    }
    $canvas.Dispose()
    $image.Dispose()
}
$logo.Dispose()
Copy-Item "$images\*.png" $folder
$makepri = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makepri.exe" | Select-Object -Last 1
if (-not $makepri) { throw 'makepri.exe is missing; install the Windows SDK' }
$config = "$root\target\passkey-dev-pri.xml"
$output = & $makepri createconfig /cf $config /dq en-US /o
if (-not $LASTEXITCODE) {
    $output = & $makepri new /pr $images /cf $config /mn "$folder\AppxManifest.xml" /of "$folder\resources.pri" /o
}
if ($LASTEXITCODE) { throw "makepri failed: $output" }

Add-AppxPackage -Register "$folder\AppxManifest.xml" -ForceUpdateFromAnyVersion
Invoke-Provider register
Get-Content $log -Tail 1
