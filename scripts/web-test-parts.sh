#!/bin/sh
# Which screen test files each part of the CI web job runs (.github/workflows/ci.yml).
#   sh scripts/web-test-parts.sh <m> <n>   files of part m of n, split by the number of tests
#   sh scripts/web-test-parts.sh web-only  files that run for the record and cannot fail the result
#   sh scripts/web-test-parts.sh check <n> the n parts together are every other file exactly once
set -eu
export LC_ALL=C

# The web JS host cannot give the Rust data module continuations, a clock, more_for or body_from/body_to, so these
# files fail there by design (docs/rust-cutover.md, "웹 JS 호스트 한계").
web_only() {
  printf '%s\n' \
    src/screens/my/my_data.test.contract \
    src/screens/my/purchase.test.contract \
    src/screens/materials/upload.test.contract \
    src/screens/chat/chat.test.contract \
    src/screens/chat/attach.test.contract
}

listed() {
  for file in app.test.contract src/screens/*/*.test.contract; do
    web_only | grep -qxF "$file" || printf '%s\n' "$file"
  done
}

# Largest file first, each into the part that has the fewest tests so far.
part() {
  listed | while read -r file; do
    printf '%s %s\n' "$(grep -c '^test ' "$file" || true)" "$file"
  done | sort -k1,1nr -k2,2 | awk -v m="$1" -v n="$2" '
    { best = 1; for (i = 2; i <= n; i++) if (sum[i] + 0 < sum[best] + 0) best = i
      sum[best] += $1; if (best == m) print $2 }'
}

check() {
  together=$(i=1; while [ "$i" -le "$1" ]; do
    files=$(part "$i" "$1")
    [ -n "$files" ] || { echo "part $i of $1 is empty" >&2; exit 1; }
    printf '%s\n' "$files"
    i=$((i + 1))
  done)
  if [ "$(printf '%s\n' "$together" | sort)" != "$(listed | sort)" ]; then
    echo "the parts are not the list of test files, each once" >&2
    exit 1
  fi
  web_only | while read -r file; do
    [ -f "$file" ] || { echo "$file: listed as web-only and not there" >&2; exit 1; }
  done
  echo "$(listed | wc -l | tr -d ' ') files in $1 parts"
}

case "${1:-}" in
  web-only) web_only ;;
  check) check "$2" ;;
  *) part "$1" "$2" ;;
esac
