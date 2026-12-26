#!/bin/sh
# Which screen test files each part of the CI web job runs (.github/workflows/ci.yml).
#   sh scripts/web-test-parts.sh <m> <n>   files of part m of n, split by the number of tests
#   sh scripts/web-test-parts.sh check <n> the n parts together are every file exactly once
set -eu
export LC_ALL=C

listed() {
  printf '%s\n' app.test.contract src/screens/*/*.test.contract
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
  echo "$(listed | wc -l | tr -d ' ') files in $1 parts"
}

case "${1:-}" in
  check) check "$2" ;;
  *) part "$1" "$2" ;;
esac
