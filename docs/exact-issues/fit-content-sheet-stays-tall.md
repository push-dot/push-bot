# A fit-content sheet on iOS keeps its taller height after its content shrinks

Draft only, not sent (owner decision).

- App: push-bot, route `botAllowed` presented `navigationPresentation="modal"` with `navigationDetent="fit-content"`.
- Host: `test ios`, iPhone 17 Pro simulator, iOS 26.5, Exact db0da02c7.
- Steps: the sheet opens on a failed read (an error block with a retry button), then the retry answers two rows, which is shorter.
- Seen: the sheet's root column is 386×252.53 at y 613.47 after the steps; the last row ends at 833.35, so about 33 points
  stay blank under it. A fresh build of the same state is 386×219.89. `clock +1000` and `clock settle` do not change it.
  The runner says "the host kept layout from what happened before".
- Expected: the fit-content detent follows the content down as it follows it up (SheetDetentsIOS.swift,
  syncTerminalContent / fitContentHeight).
- Intermittent: on a later build the same test passed in two of three runs and failed in the third with the same
  252.53 against 219.89, so the re-fit races with something rather than never running.
