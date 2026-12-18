# Download Windows ffmpeg essentials (gyan.dev) into vendor/ffmpeg for packaging.
# Run on Windows or any host that can unzip the archive.
param(
    [string]$OutDir = "$(Join-Path $PSScriptRoot '..' 'vendor' 'ffmpeg')"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$zipUrl = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
$zipPath = Join-Path $env:TEMP "ffmpeg-essentials.zip"
Write-Host "Downloading $zipUrl ..."
Invoke-WebRequest -Uri $zipUrl -OutFile $zipPath

$extract = Join-Path $env:TEMP "ffmpeg-essentials-extract"
if (Test-Path $extract) { Remove-Item -Recurse -Force $extract }
Expand-Archive -Path $zipPath -DestinationPath $extract

$bin = Get-ChildItem -Path $extract -Recurse -Filter "ffmpeg.exe" | Select-Object -First 1
if (-not $bin) { throw "ffmpeg.exe not found in archive" }
$srcDir = $bin.Directory.FullName
Copy-Item (Join-Path $srcDir "ffmpeg.exe") (Join-Path $OutDir "ffmpeg.exe") -Force
Copy-Item (Join-Path $srcDir "ffprobe.exe") (Join-Path $OutDir "ffprobe.exe") -Force
Write-Host "Installed to $OutDir"
Get-ChildItem $OutDir
