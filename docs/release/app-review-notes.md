# App Review Notes

Paste this into App Store Connect > App Review Information > Notes. Keep the demo phone number and code only in App Store Connect.

## Sign-in

- The app offers Sign in with Apple, Google, GitHub, and phone-number verification.
- Every account also completes one Korean phone-number verification (one person, one account; abuse prevention). After a social sign-in, enter the demo number and code on the phone verification screen.
- Demo phone number: <App Store Connect 심사 정보에 기재>
- Demo verification code: <App Store Connect 심사 정보에 기재>
- The production server has `BOT_REVIEW_PHONE` and `BOT_REVIEW_CODE` set for this demo account. The SMS is not sent; enter the fixed code.
- The demo account already has access. New accounts may see the invitation wait list; that is expected.

After Sign in with Apple, Google, or GitHub, the app shows the phone verification step. Enter the demo phone number and verification code from App Review Information; the server accepts them and the account goes straight into the app.

## Tabs

- Chat (채팅): ask the AI Bot to analyze job postings and draft or edit documents. The first request shows the third-party AI data-transfer consent sheet.
- Code (Code): PRO/ULTRA feature. AI edits the user's GitHub repository in an isolated server container and opens a pull request after approval. No code is downloaded or executed on the device.
- Vault (보관함): saved links, documents, and bookmarks.
- My (마이): account, plan, usage, profile, notifications, and legal documents.
- Report an AI answer: long-press a Bot message and choose "신고".

## Purchases

- My > Plan: PRO and ULTRA monthly subscriptions and a consumable credit pack. My > Usage also sells the credit pack.
- Restore purchases: My > Plan > "구매 항목 복원" at the bottom of the screen.
- Subscriptions bought in the Push app are honored here (multiplatform service).

## Account deletion

- My > Account (마이 > 계정) > "회원 탈퇴" > request a verification code > enter the code > "탈퇴하기" > confirm.
- Deletion takes effect after 30 days; signing in again before then restores the account.

## External site actions

- Automated actions on third-party sites (login, form filling, submission) are turned off in this release. Public job-posting pages can still be read without logging in.

## Privacy and permissions

- No tracking, no ATT prompt, no advertising SDK.
- Notifications are optional and used when a Bot finishes. File and photo attachments use the system pickers. The app does not request camera, microphone, location, or contacts access.
- Encryption: HTTPS and OS-provided encryption only (`ITSAppUsesNonExemptEncryption=false`).

## Contact

- Email: support@push.devcyjoon.tech
- Privacy policy: https://push.devcyjoon.tech/privacy
- Terms: https://push.devcyjoon.tech/terms
- Paid terms: https://push.devcyjoon.tech/paid-terms