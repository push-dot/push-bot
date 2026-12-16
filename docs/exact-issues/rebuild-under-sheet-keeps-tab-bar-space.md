# A fresh build of a chat with a sheet on top reserves the bottom tab bar's height under the chat

Draft only, not sent.

- App: push-bot, chat route with a sheet route on top (`chatConsent`, `quickStart`, `chatPick`). `app.contract:376`:
  `row role="tablist" display=(access.kind == "admitted" and nav.tab == top(nav).name and not searching ? "flex" : "none")`.
  With a sheet on top, `top(nav).name` is the sheet's name, so the display is "none" both live and after a rebuild.
- Host: `test ios --touch platform`, simulator 440x956, PR 247 at 5aa8c000.
- Steps: open `/bots/b1`, let the chat load, then present a sheet over it (consent, link chip, quick start, 자료 고르기)
  and end the test with the sheet up. The runner then builds the same state again (`rebuild`, testing.md ~270).
- Expected: the chat page is the same height after the steps and when built fresh.
- Actual (sheet scales the chat to about 0.8996, so x 22.09 and width 395.82):
  `chat-empty` is 395.82x739.46 after the steps and 395.82x664.79 fresh; the composer `View#167` is at y 801.46 after
  and 726.79 fresh, with the same height 120.54. Unscaled that is 822 against 739: 83 pt, a 49 pt tab bar plus the 34 pt
  home indicator. In the older a8852e0f log every chat test showed the 49 pt part; PR 246 fixed the chat-on-top cases,
  and only the cases that end with a sheet over the chat are left.
- Tests: "a Push Bot asks for the consent when the account has not given it", "the consent sheet waits while the header
  menu is open and opens after it closes", "the link chip opens its sheet before the clipboard read finishes",
  "a quick start whose lists fail says so", "서류 첨부 in the read-off bubble opens 자료 고르기 for this chat"
  (`View#245`, 807.82 after and 733.16 fresh).
- Doc lines: contract-for-agents.md:4980-4981 "Hide the tablist on the pushed route that owns the toolbar" and 4989
  "UIKit keeps the tabs hidden if you push another screen from Detail". They tie the hiding to a route pushed live; nothing
  says what a rebuild does when the stack is replayed with a sheet already on top.
- Suspected: the replay pushes the chat entry while the tab bar is not hidden for it. Not checked in the host source.
