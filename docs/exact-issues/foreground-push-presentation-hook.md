# Exact: no per-push foreground presentation decision (willPresent) with the push data

Draft only, not sent (owner decision).

- App: push-bot (Exact iOS). The Code session screen reports viewing to the server so the server can skip Code pushes for a session the person is watching.
- Current docs: reference.md:4837-4838 say "The system shows it, with the app in front too. Its tap opens the top-level `navigate` string…" and reference.md:4843-4846 add "Nothing else of the payload is read and no event is raised". So there is no Contract or TypeScript hook to decide presentation per push.
- What: while the app is in front, every alert push is shown by the system, even when its payload belongs to the Code session on screen.
- Why: the server-side skip is best-effort. A push already in flight when viewing starts still banners over the session the person is watching; a per-push decision on the device can suppress exactly those.
- Expected API: a foreground presentation hook like iOS `UNUserNotificationCenterDelegate userNotificationCenter(_:willPresent:withCompletionHandler:)`, called before an incoming alert is presented while the app is in front, given the push payload (`aps`, the top-level `navigate`, and the `data` / Expo `body` object), returning whether to show the banner/list, play the sound, and set the badge. Exact would call it from Contract or app.ts and default to today's behavior (show) when it returns nothing.