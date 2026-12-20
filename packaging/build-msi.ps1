# Construit l'installateur à partir de la version finale déjà compilée (cargo build --release).
# WiX 5 : dans le PATH (dotnet tool install --global wix --version 5.0.2), ou celui de DotPlayer.
param([string]$Sortie = 'dist\dotreader-windows.msi')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = $meta.packages[0].version
$release = Join-Path $meta.target_directory 'release'
$exe = Join-Path $release 'dotreader.exe'
# l'icône dessinée par build.rs pendant la compilation
$ico = Get-ChildItem (Join-Path $release 'build') -Recurse -Filter dotreader.ico | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not (Test-Path $exe) -or -not $ico) { throw "Lance d'abord : cargo build --release" }

$wix = (Get-Command wix -ErrorAction SilentlyContinue).Source
if (-not $wix) {
    $outils = Join-Path $env:USERPROFILE '.dotplayer-build'
    $wix = Join-Path $outils 'wix\wix.exe'
    if (-not (Test-Path $wix)) { throw 'WiX introuvable : dotnet tool install --global wix --version 5.0.2' }
    $env:DOTNET_ROOT = Join-Path $outils 'dotnet'
}
& $wix build packaging\dotreader.wxs -arch x64 -d "Version=$version" -d "Exe=$exe" -d "Ico=$($ico.FullName)" -pdbtype none -o $Sortie
if ($LASTEXITCODE -ne 0) { throw 'WiX a échoué' }
Write-Output "$Sortie, version $version"
