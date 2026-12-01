#!/bin/sh
# Renders the line glyphs assets/svg/icon-*.svg into assets/: 80px, white strokes, tinted when drawn
# and scaled down to 28-48px. Runs in the container (make glyphs).
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$ROOT/build"
for svg in "$ROOT"/assets/svg/icon-*.svg; do
    name=$(basename "$svg" .svg)
    sed 's/currentColor/#ffffff/g' "$svg" > "$ROOT/build/$name.svg"
    rsvg-convert -w 80 -h 80 "$ROOT/build/$name.svg" -o "$ROOT/assets/$name.png"
done
ls "$ROOT/assets"
