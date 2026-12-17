#!/bin/sh
# Rasterizes assets/icons/tabs/svg/*.svg into 96px template PNGs (24pt at 4x).
set -eu
for svg in assets/icons/tabs/svg/*.svg; do
  name=$(basename "$svg" .svg)
  tmp=$(mktemp -t tab-icon).svg
  sed 's/<svg /<svg width="96" height="96" /' "$svg" > "$tmp"
  sips -s format png "$tmp" --out "assets/icons/tabs/$name.png" >/dev/null
  rm -f "$tmp"
done
