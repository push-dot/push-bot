#!/usr/bin/env bash
# Runs the iOS test files, then only the files whose runner or app never started again, on the same simulator
# (docs/exact-issues/ios-agent-socket-first-launch.md). A file that ran is not run again, whatever its result.
# Needs SIM and IOS_LOG; MISS_DIR keeps xcodebuild's log and the busiest process names after a missed start.
command=${IOS_TEST:-"bun run xtask exact test ios --sim $SIM"}
pending=("$@")
summary=()
red=0
out=$(mktemp)
: > "$IOS_LOG"

for round in 1 2 3; do
  echo "== round $round: ${pending[*]}"
  $command "${pending[@]}" 2>&1 | tee "$out"
  status=${PIPESTATUS[0]}
  cat "$out" >> "$IOS_LOG"
  missed=()
  failed=0
  for file in "${pending[@]}"; do
    # One file alone prints no `# <file>` header.
    if [ "${#pending[@]}" -eq 1 ]; then
      part=$(cat "$out")
    else
      part=$(awk -v head="# $file" '$0 == head { on = 1; next } /^# src\// { on = 0 } on' "$out")
    fi
    result=$(grep -E '^[0-9]+ passed, [0-9]+ failed' <<< "$part" | tail -1)
    if [ -n "$result" ]; then
      summary+=("round $round: $file: $result")
      grep -qE '^[0-9]+ passed, 0 failed' <<< "$result" || failed=1
    elif grep -qE 'never opened its agent socket|the touch runner did not start' <<< "$part"; then
      missed+=("$file")
    else
      summary+=("round $round: $file: no result")
      failed=1
    fi
  done
  [ "$failed" -eq 1 ] && red=1
  if [ "${#missed[@]}" -eq 0 ]; then
    # A failing command with every file passed is still a failure.
    [ "$status" -ne 0 ] && [ "$failed" -eq 0 ] && red=1
    pending=()
    break
  fi
  echo "::warning::round $round: no start for ${missed[*]}"
  if [ -n "$MISS_DIR" ]; then
    mkdir -p "$MISS_DIR"
    for log in "${TMPDIR:-/tmp}"/exact-touches-*.log; do
      [ -f "$log" ] && sed '/TOKEN/d' "$log" > "$MISS_DIR/round$round-$(basename "$log")"
    done
    # comm only: no arguments and no environment, the logs are public.
    ps -Ao pcpu=,comm= -r | head -20 | sed -E 's# /.*/# #' > "$MISS_DIR/round$round-processes.txt"
  fi
  pending=("${missed[@]}")
done

for file in "${pending[@]}"; do
  summary+=("$file: never started")
  red=1
done
echo "== result of every file"
printf '%s\n' "${summary[@]}" | tee -a "$IOS_LOG"
exit "$red"
