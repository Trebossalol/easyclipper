# Build release binaries + portable zip (Windows host).
# Prerequisites: rustc target x86_64-pc-windows-msvc, vendor/ffmpeg populated.
param(
    [string]$Version = (Get-Content (Join-Path $PSScriptRoot '..' 'Cargo.toml') |
        Select-String 'version\s*=\s*"([^"]+)"' | Select-Object -First 1 |
        ForEach-Object { $_.Matches.Groups[1].Value })
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $Root

cargo build -p easyclipper-cli -p easyclipper-ui --release

$FfmpegDir = Join-Path $Root "vendor\ffmpeg"
if (-not (Test-Path (Join-Path $FfmpegDir "ffmpeg.exe"))) {
    Write-Host "Fetching bundled ffmpeg..."
    & (Join-Path $PSScriptRoot "fetch-ffmpeg-windows.ps1")
}

$Stage = Join-Path $Root "dist\easyclipper-$Version-windows-x64-portable"
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Force -Path (Join-Path $Stage "ffmpeg") | Out-Null

Copy-Item "$Root\target\release\easyclipper.exe" $Stage
Copy-Item "$Root\target\release\easyclipper-ui.exe" $Stage
Copy-Item "$FfmpegDir\ffmpeg.exe" (Join-Path $Stage "ffmpeg")
Copy-Item "$FfmpegDir\ffprobe.exe" (Join-Path $Stage "ffmpeg")
Copy-Item "$Root\README.md" $Stage -ErrorAction SilentlyContinue
Copy-Item "$Root\docs\packaging.md" $Stage -ErrorAction SilentlyContinue

$Zip = Join-Path $Root "dist\easyclipper-$Version-windows-x64-portable.zip"
if (Test-Path $Zip) { Remove-Item -Force $Zip }
Compress-Archive -Path "$Stage\*" -DestinationPath $Zip
Write-Host "Portable zip: $Zip"
