#!/bin/sh
# docs/current-state.md must name the latest develop commit, so a stale snapshot fails check.
# A change that updates the document itself passes: on a pull request its baseline is the base tip,
# and after a squash merge it can only name the commit before that merge.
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
doc_sha=$(printf '%s\n' "$line" | sed -E 's/.*develop `([0-9a-f]{40})`.*/\1/')
echo "$doc: $line"

event=${GITHUB_EVENT_NAME:-local}
if [ "$event" = "pull_request" ]; then
  base=${GITHUB_BASE_REF:-develop}
elif [ "$event" = "push" ] && [ "${GITHUB_REF_NAME:-}" != "develop" ]; then
  # main is a release snapshot; this document tracks develop.
  echo "push to ${GITHUB_REF_NAME:-?}: 현재 상태 검사는 develop에서만 해요."
  exit 0
else
  base=develop
fi

if [ "$event" = "push" ]; then
  latest=$(git rev-parse HEAD)
else
  latest=$(git rev-parse --verify --quiet "origin/$base" || true)
fi
if [ -z "$latest" ]; then
  echo "origin/$base: develop 최신 커밋을 찾지 못했어요. develop을 fetch하세요." >&2
  exit 1
fi

touches_doc=false
case "$event" in
  pull_request)
    if [ -n "$(git diff --name-only "origin/$base...HEAD" -- "$doc")" ]; then touches_doc=true; fi
    ;;
  push)
    if [ -n "$(git show --name-only --format= HEAD -- "$doc")" ]; then touches_doc=true; fi
    ;;
  *)
    if [ -n "$(git status --porcelain -- "$doc")" ]; then touches_doc=true
    elif [ -n "$(git diff --name-only "origin/$base...HEAD" -- "$doc")" ]; then touches_doc=true
    fi
    ;;
esac

if [ "$touches_doc" = true ]; then
  echo "$doc: 이번 변경이 문서를 갱신해서 SHA 검사를 건너뛰어요."
  exit 0
fi
if [ "$doc_sha" = "$latest" ]; then
  echo "$doc: develop $latest 기준이에요."
  exit 0
fi
echo "$doc: 기준 SHA $doc_sha 가 develop 최신 $latest 와 달라요. develop을 fetch한 뒤 문서를 갱신하세요." >&2
exit 1
