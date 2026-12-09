# Packt Rui für Windows. Vorher: cargo build --release -p rui
#
#   dist\rui.exe           portabel, ohne Installation
#   dist\rui-setup.exe     Setup (Inno Setup), pro Benutzer ohne Adminrechte
#   dist\rui-setup.msi     MSI (WiX 5) für Intune/GPO, für alle Benutzer
#
# Braucht Inno Setup 6 (ISCC.exe) und das .NET-Tool `wix` (5.x):
#   choco install innosetup
#   dotnet tool install --global wix --version 5.0.2
#
#   ./scripts/package-windows.ps1 [-SkipSetup] [-SkipMsi]
param(
    [switch]$SkipSetup,
    [switch]$SkipMsi
)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$root = (Get-Location).Path

# Version aus Cargo.toml: 1.0.0-alpha.8 -> numerisch 1.0.0.8 (Windows will
# vier Zahlen; das vierte Feld zählt die Vorabversion).
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$short = ($version -split '-')[0]
$pre = '0'
if ($version.Contains('-') -and $version -match '\.(\d+)$') { $pre = $Matches[1] }
$numVersion = "$short.$pre"
Write-Host "==> Rui $version ($numVersion)"

$bin = Join-Path $root 'target\release'
$exe = Join-Path $bin 'rui.exe'
if (-not (Test-Path $exe)) { throw "$exe fehlt - erst: cargo build --release -p rui" }
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item $exe (Join-Path $dist 'rui.exe') -Force
Write-Host '==> dist\rui.exe'

# Dateiendungen -> Registry-Einträge für Setup und MSI.
$extensions = Get-Content (Join-Path $root 'packaging\windows\extensions.txt') |
    ForEach-Object { $_.Trim() } |
    Where-Object { $_ -and -not $_.StartsWith('#') }
$iss = foreach ($ext in $extensions) {
    "Root: HKA; Subkey: ""Software\Classes\.$ext\OpenWithProgids""; ValueType: string; ValueName: ""Rui.File""; ValueData: """"; Flags: uninsdeletevalue; Tasks: associate"
    "Root: HKA; Subkey: ""Software\Classes\Applications\rui.exe\SupportedTypes""; ValueType: string; ValueName: "".$ext""; ValueData: """"; Tasks: associate"
    "Root: HKA; Subkey: ""Software\Rui\Capabilities\FileAssociations""; ValueType: string; ValueName: "".$ext""; ValueData: ""Rui.File""; Tasks: associate"
}
$work = Join-Path $root 'target\package-windows'
New-Item -ItemType Directory -Force -Path $work | Out-Null
$wxi = @('<?xml version="1.0" encoding="utf-8"?>', '<Include xmlns="http://wixtoolset.org/schemas/v4/wxs">')
foreach ($ext in $extensions) {
    $wxi += "  <RegistryValue Root=""HKLM"" Key=""Software\Classes\.$ext\OpenWithProgids"" Name=""Rui.File"" Type=""string"" Value=""Rui"" />"
    $wxi += "  <RegistryValue Root=""HKLM"" Key=""Software\Classes\Applications\rui.exe\SupportedTypes"" Name="".$ext"" Type=""string"" Value=""Rui"" />"
    $wxi += "  <RegistryValue Root=""HKLM"" Key=""Software\Rui\Capabilities\FileAssociations"" Name="".$ext"" Type=""string"" Value=""Rui.File"" />"
}
$wxi += '</Include>'
# Inno und WiX lesen UTF-8 mit BOM sicher.
$utf8Bom = New-Object System.Text.UTF8Encoding($true)
[System.IO.File]::WriteAllLines((Join-Path $root 'packaging\windows\associations.iss'), $iss, $utf8Bom)
[System.IO.File]::WriteAllLines((Join-Path $work 'associations.wxi'), $wxi, $utf8Bom)

if (-not $SkipSetup) {
    $iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
    if (-not $iscc) { $iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }
    if (-not (Test-Path $iscc)) { throw 'Inno Setup 6 fehlt (choco install innosetup)' }
    & $iscc /Q "/DAppVersion=$version" "/DNumVersion=$numVersion" "/DBinDir=$bin" "/DOutDir=$dist" `
        (Join-Path $root 'packaging\windows\rui.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC: $LASTEXITCODE" }
    Write-Host '==> dist\rui-setup.exe'
}

if (-not $SkipMsi) {
    & wix build (Join-Path $root 'packaging\windows\rui.wxs') -arch x64 `
        -d "Version=$numVersion" -d "BinDir=$bin" `
        -d "IconFile=$(Join-Path $root 'packaging\icons\rui.ico')" `
        -d "LicenseFile=$(Join-Path $root 'LICENSE')" `
        -includepath $work -o (Join-Path $dist 'rui-setup.msi')
    if ($LASTEXITCODE -ne 0) { throw "wix: $LASTEXITCODE" }
    Write-Host '==> dist\rui-setup.msi'
}
