#!/bin/sh
missing=0
for tab in chat materials applications projects my; do
  for name in "$tab" "$tab-fill"; do
    if [ ! -f "assets/icons/tabs/$name.png" ]; then
      echo "assets/icons/tabs/$name.png: 파일이 없어요." >&2
      missing=1
    fi
  done
done
exit "$missing"
