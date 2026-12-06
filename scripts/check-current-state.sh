#!/bin/sh
# docs/current-state.md's baseline line must name a full develop SHA and a date, so a stale or malformed update fails check.
doc=docs/current-state.md
if [ ! -f "$doc" ]; then
  echo "$doc: 파일이 없어요." >&2
  exit 1
fi
line=$(grep -E '^- 기준: develop `[0-9a-f]{40}` · [0-9]{4}-[0-9]{2}-[0-9]{2}$' "$doc")
if [ -z "$line" ]; then
  echo "$doc: '- 기준: develop \`<40자리 SHA>\` · <YYYY-MM-DD>' 줄이 없어요." >&2
  exit 1
fi
echo "$doc: $line"
