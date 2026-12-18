#!/usr/bin/env bash
# Download Windows ffmpeg essentials into vendor/ffmpeg (usable from Linux CI).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/vendor/ffmpeg}"
mkdir -p "$OUT"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
ZIP_URL="https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
echo "Downloading $ZIP_URL ..."
curl -fsSL "$ZIP_URL" -o "$TMP/ffmpeg.zip"
unzip -q "$TMP/ffmpeg.zip" -d "$TMP/extract"
FFMPEG="$(find "$TMP/extract" -type f -name ffmpeg.exe | head -n1)"
FFPROBE="$(find "$TMP/extract" -type f -name ffprobe.exe | head -n1)"
test -n "$FFMPEG" && test -n "$FFPROBE"
cp "$FFMPEG" "$OUT/ffmpeg.exe"
cp "$FFPROBE" "$OUT/ffprobe.exe"
echo "Installed to $OUT"
ls -la "$OUT"
