# Exact iOS: a first launch on a fresh CI simulator can miss the 20 s agent-socket wait

Draft only, not sent (owner decision).

- App: push-bot, `bun run xtask exact test ios <files> --sim <udid>` on GitHub's `xcode-27` runner
  (Xcode 27.2, a new iPhone 17 simulator on iOS 27.2, booted just before), Exact db0da02c7.
- Seen: in 2 of 5 runs the first test file never started:
  `the app never opened its agent socket; simctl named no process for it` (run 47421305866, attempts 1 and 2, one cold
  build and one warm). The next file in the same invocation launched and passed (`10 passed, 0 failed`), and the
  command exited 1. The other three runs launched the first file fine.
- Where: `scripts/agent-ios.mjs` waits 20 s after `simctl launch` for the app's agent socket, then kills the launch.
  On a simulator that has just booted, the first launch of a freshly installed app can take longer than that.
- Ask: let the wait follow a first launch after boot (or an install), or retry the launch once before failing, so a
  slow first launch is not reported as a crash.
- Our workaround: the CI step reboots the simulator and runs once more only when the log has
  `never opened its agent socket`.
