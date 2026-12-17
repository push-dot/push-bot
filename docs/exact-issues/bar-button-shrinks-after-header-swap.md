# A glass bar button drawn at 44 points shrinks to 36 after the header is swapped for a find bar and back

Draft only, not sent.

- App: push-bot, chat screen. `ChatNativeHeader` (src/screens/chat/native_header.contract:18) writes
  `button buttonStyle="glass" width=44 height=44 popovertarget="chat-menu" testId="chat-more"`.
  Tapping a menu item sets `finding`, which hides the header button and shows a find bar; closing find shows it again.
- Host: `test ios --touch platform`, simulator 440x956.
- Steps: open `/bots/b1`; `expect layout "chat-more" height == 44` passes. Tap `chat-more`, tap `menu-find`,
  `clock settle`, tap `find-close`, `clock settle`, then expect `chat-more` height == 44
  (chat.test.contract, test "the chat header still swaps for find with reduced motion").
- Expected: 44, as before the swap and as the contract writes. A 44 point tap target is the owner's rule.
- Actual: "height of chat-more is 36, expected 44". The item is smaller than its tap target after the swap.
- Doc lines: contract-for-agents.md:5062-5064 say a header button is UIKit's own bar item and
  `buttonStyle="glass"` gives it a capsule of its own; they give no size rule for the item, and
  nothing says its size may change after the bar is rebuilt.
