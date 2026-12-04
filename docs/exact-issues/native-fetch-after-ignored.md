# answer fetch … after <ms> does not delay a TypeScript write's reply on the iOS simulator

Draft only, not sent (owner decision).

- App: push-bot (TS data module, Rust data crate mixed; the write's source is the TS one).
- Host: `test ios`, iOS 26.5 simulator, Exact db0da02c7.
- A mutation `patchBot` (`refreshes bots`) fetches PATCH `/bots/b1`. The test arms
  `answer fetch ".../bots/b1" with 200 {...} after 600000` before the tap.
- Expected (contract-grammar.md "answer fetch": "With `after 200`, the request selects its response when it starts
  and delivers it 200 milliseconds later on the test clock"): the reply stays out through `tap` and `clock settle`.
- Seen: the overlay is called twice before the next `expect` — once with the write pending, once with its reply
  `{"ok":true,...}` — and the `refreshes` re-read runs too. Same with `after 5000`. On the web the reply is also
  landed (`answered: true`) by then, but the overlay's value stays shown after the answer asked after it.
- So no host lets a test observe the moment between a write's send and its reply for a TS module write; and the
  web keeps an answered, unkept write's overlay that native retires (contract-for-humans.md, `parallel`: a write
  shows "until its own reply and the answer asked after it").

## 2026-12-05: linux too, and where it goes

- The linux host (macOS build, TS and `PUSH_BOT_RUST_PREVIEW=1`) behaves the same: a profile switch's PATCH armed
  `method PATCH … after 5000` had its reply and the `refreshes` re-read done before the next `expect`
  (`expect sent patchBot times == 1` passed; a GET armed after that check was never read). The web held it.
- `host/painted/src/presenter.rs` and `host/apple/src/abi.rs` send a request with no continuation to
  `fault_dispatch`, which is where `after` (`delay_fetch_fixture`) applies; a TS module's fetch and a Rust
  data crate's fetch carry a continuation and go to `dispatch_work`, so no fixture delay reaches them.
