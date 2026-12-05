# Rust 전환 3c: 소스 전환 순서

목표: Contract 소스를 전부 Rust(`data/src`)가 답하고, TS(`app.ts`, `data/**/*.ts`, `screens/*/sources.ts`, `components/*/sources.ts`, `*.test.ts`)를 0줄로 만든다.

## 지켜야 할 것

- **갱신기는 하나만 있어야 한다.** TS의 `client.ts`·`refresher.ts`와 Rust의 `auth::refresher`가 같은 `secret.keep session`을 동시에 쓰면 #58 경합이 다시 생긴다. 같은 refresh token으로 두 번 갱신하고, 세대 판단도 깨진다.
- **로그인·로그아웃 리스너도 TS에 있다.** TS 쪽 bots·chat·materials·applications·purchases는 `sessions.onSignInOrOut`로 캐시를 비운다. 로그인·로그아웃이 Rust로 가면 이 리스너가 듣지 못한다.
- 그래서 세션이나 API를 쓰는 소스는 **한 PR에서 한꺼번에** Rust로 넘어간다. TS가 Rust 세션을 쓰는 과도기는 두지 않는다.
- 세션을 쓰지 않는 소스는 이미 넘어갔다(`termsDocument`). 지금 남은 앱 소스는 전부 API를 쓴다. 넘어가지 않은 것은 `exactViewport`와 `@exact/push`의 `pushPermissionState`·`subscribePush` 같은 Exact 패키지 소스다.

따라서 다음 순서로 한다.

1. Rust 소스를 기능별 PR로 미리 만들고 `cargo test`로 검증한다. 이때 `RUST_SOURCES`에는 넣지 않는다(dark).
2. 마지막 전환 PR 하나에서 `RUST_SOURCES`를 전부로 바꾸고 TS를 지운다.

## PR 목록

| PR | 내용 | 앱이 온전한 이유 | 증명 |
|---|---|---|---|
| 3c-0 (이 문서) | 전환 설계 | 코드 변경 없음 | — |
| 3c-1 runtime + auth + push | `PushBot`에 `answer`/`parse`/`dispatch`/`release`/`discard`(+`forgotten`) 연결. 소스 하나에 `Task` 하나를 둔다. `Want::Send`는 `Answer::Later`, `Want::Hold`는 continuation + `Dispatch::Held`, 시한은 `Request::wake`, 해제는 `Dispatch::Again` 뒤 `Task::again`, 답을 놓으면 `Task::cancel`. `now`는 Store의 clock+epoch. Idempotency-Key는 네이티브(iOS)에서 `exact_data::crypto::random_uuid`, 웹(wasm32)에서는 시계·카운터·세션 해시(웹 JS 대상의 Rust 모듈은 엔트로피를 못 뽑는다, `data/src/crypto.rs:221`). grants 전부. auth 소스 7개(`access`…`openLink`), `pushRegister`(Expo 토큰 교환은 `@exact/push/expo`와 같은 `exp.host` 요청을 Rust로) | `RUST_SOURCES` 그대로라 TS가 답한다 | cargo test. TS `entry`/`push-devices` 테스트는 이미 옮겼다. 새로 shape 직렬화, 부팅 시 `access`가 `Err`를 내지 않음(QUEUE.md:1050), 소스별 `World` 시나리오 |
| 3c-2 bots | `bots`·`botSearch`·`botNotifications`·`patchBot`…`readAllNotifications`(23개) + `botsOverlay` | dark | `tests/bots-sources.test.ts`, `bots-overlay.test.ts`, `data/api/bots.test.ts`를 cargo test로 |
| 3c-3 materials·docs·applications·files | materials 17개, applications 2개, `saveFile`·`uploadFile`(파일 바이트 그대로 `body_from`으로 `POST sources?kind=RESUME`, push-be #500 raw body. 다운로드는 `body_to`) | dark | `materials-feed`, `docs-sources`, `files`, `upload/source`, `applications-feed` 테스트 이전 |
| 3c-4 me + purchases | me 24개 + `meOverlay`. StoreKit은 `infra/native` purchases 바인딩(#67 `tests/native.rs`에서 실증)으로. 정산 단일 비행, 계정 확인 | dark | `purchases.test.ts`(389줄), `purchases-runtime`, `api/me`, `profile-changes` 테스트 이전 |
| 3c-5 chat | chat 34개. `chat-session.ts`(461줄)의 상태 기계, SSE는 `Answer::stream` + `stream_open`, 끊기면 1·2·4초 재시도(`Request::due`), 401이면 `fresh`/renew 후 다시 붙기. quick-start, mentions, 첨부, 리뷰, 클립보드 | dark | `chat-session`, `exact-stream`, `chat-stream`, `quick-start`, `clipboard`, `links`, `attachments` 테스트 이전 |
| 3c-6 전환(완료) | `RUST_SOURCES` = 전부. `app.ts`·`data/**/*.ts`·`screens/*/sources.ts`·`components/*/sources.ts`·`domain/**/*.ts`·`tests/*.ts`·`*.test.ts` 삭제. package.json의 `es-hangul`·`typecheck`·`bun test` 정리, `scripts/check` 갱신, README | 모든 소스를 Rust 한 곳이 답한다. 갱신기와 세션 세대도 하나다 | **test:web 전체**(CI web): 화면 계약이 그대로 통과하면 동작이 같다는 뜻이다. iOS 시뮬레이터에서 로그인 → Bot 홈. `bun run check`·`types:check` |

- domain 의존: 3c-2·3c-4·3c-5는 domain worker의 `feat/rust-domain-rest`(quick-start, billing, me, bots notifications 등)가 develop에 들어간 뒤 시작한다. 3c-1과 3c-3은 지금 있는 domain으로 된다.
- 각 dark PR은 test:web을 CI web job에서 돌린다. 앱이 TS로 답하므로, 여기서 보이는 것은 "아직 아무것도 깨지지 않았다"는 것뿐이다.

## 전환 PR의 위험을 미리 줄이는 방법

- 3c-1부터 `build.rs`가 `PUSH_BOT_RUST_PREVIEW=1`을 읽어 `cfg(push_bot_preview)`를 켠다. 웹(wasm32)과 linux 화면 테스트 빌드에서만 받고(Mac에서 빌드한 linux 호스트는 macOS 빌드라 macOS도 받는다), 출시·share·ios(시뮬레이터·기기) 빌드는 멈춘다. 이 cfg가 켜지면 `RUST_SOURCES`에 그때까지 만든 dark 소스가 모두 들어간다.
- 각 dark PR은 로컬에서 이 플래그로 자기 화면의 `*.test.contract`를 돌리고, 결과를 PR에 적는다. 이 미리보기에서는 TS와 Rust 갱신기가 함께 돌지만, 가짜 서버로 하는 테스트일 뿐이고 출시 빌드에는 들어가지 않는다.
- 3c-6은 `RUST_SOURCES`를 바꾸고 TS를 지우기만 한다. 그래서 그 PR의 test:web 실패는 미리보기에서 이미 본 것이어야 한다.

## 시점

- chat 스트림·업로드·purchases·push·clipboard
  - push: 3c-1. clipboard(`chatReadClipboard`): 3c-5(chat 소스). 모듈 바인딩은 #67에서 실증했다.
  - TS 채팅 소스는 `screens/chat/chat-sources.ts`의 `createChatSources`(서비스·시계·클립보드·업로드·스트림 fetch를 인자로)가 만들고 `screens/chat/sources.ts`는 조립만 한다. parity 기록기(`tests/parity/chat.ts`)가 같은 팩토리를 가짜 push-be로 돌린다. 3c-6에서 함께 지운다.
  - 업로드: 3c-3. multipart 대신 push-be #500의 raw body(본문=파일 바이트, `Content-Type`=MIME, `X-File-Name`=NFC 후 퍼센트 인코딩)로 보낸다. 파일은 `body_from`으로 디스크에서 흘려 보내 Exact 쪽 크기 제한이 없다. TS(multipart)는 3c-6까지 그대로라, 업로드만 parity 픽스처가 없다.
  - purchases: 3c-4.
  - chat 스트림: 3c-5. 가장 크고, 미리보기로 가장 오래 검증한다.
- iOS 확인: 3c-6에서 시뮬레이터 하나로 로그인 → Bot 홈. 끝나면 삭제한다. dark PR은 iOS 동작을 바꾸지 않는다.

## 시간대

- 날짜는 기기 시간대로 그린다(TS·fo-mobile과 같다). 앱 루트가 `exactTime().utcOffset`을 시작할 때와 바뀔 때 `setTimeOffset`으로 넘기고, Rust는 `App.zone` 한 곳에 둔다. 넘어오기 전과 알 수 없는 값이면 UTC+9(`domain::time::KOREA`)다. 날짜를 쓰는 소스는 `App::time_zone(store)`로 읽어 zone이 바뀌면 다시 답한다. 단, TS와 Rust가 섞인 동안(미리보기)에는 Exact가 TS 쪽 알림 통로만 듣기 때문에 다시 답하지 않고, 3c-6부터 다시 답한다.

## 되돌리기

- 3c-6 하나만 되돌리면 TS 경로로 돌아간다. dark PR은 앱 동작을 바꾸지 않는다.

## 웹 JS 호스트 한계 (화면 테스트 기준 호스트는 네이티브)

출시 대상은 iOS(네이티브)뿐이다. Rust data 소스를 웹 JS 호스트에서 돌리면 아래가 TS와 다르다. 그래서 화면 테스트의 기준 호스트는 네이티브(`test linux`/`test macos`)로 옮긴다. 웹 `preview` job은 그때까지 참고용이다.

| 웹 JS 호스트에서 없는 것 | 근거 | 영향 |
|---|---|---|
| continuation(대기) | `logic/abi/src/lib.rs:688`이 거절 | 401 동시 합류, 로그아웃 동결·기기 대기, 등록 순서, 구매 정산 합류 |
| 시계 | `Store::module_mirror`가 시계를 넣지 않음(0) | 만료 판단, 대기 시한, 세션 `accessExpiresAt` |
| 한 답의 여러 요청(`more_for`)과 요청별 답(`parse_fetch_for`) | logic seam이 `parse_for`만 부르고, `rust-data.js`는 호출마다 요청 하나 | 병렬 읽기가 차례 읽기가 됨(`Task`가 wasm32에서 `Need::All`을 한 번에 하나씩 보낸다. 흐름은 `Need::All`만 내면 되고 `cfg`를 따로 보지 않는다), 다시 물은 호출의 답 짝짓기(웹은 FIFO) |
| exact-native 요청(`Need::Native`) | 웹 호스트에서 Rust 모듈의 native 요청이 그 press를 막는다 | 채팅 링크 시트의 클립보드 읽기 |
| `forgotten` | 웹 runner가 넘기지 않음 | 놓아 준 호출을 정리하지 못함. 표시 없는 답은 같은 대상의 가장 오래된 호출로 가므로, 열린 채팅 스트림을 새 호출이 바꾸면 새 스트림의 메시지가 옛 호출로 갈 수 있다(네이티브는 fetch로 짝짓는다) |
| 디스크에서 흘려 보내는 본문(`body_from`) | 웹 runner가 `exactBodyFrom cannot cross the Rust module seam`으로 거절 | 파일 올리기(`uploadFile`, 채팅 전송의 파일), 파일 공유(`saveFile`의 `body_to`) |
| 엔트로피 | `data/src/crypto.rs:221` | 웹에서는 Idempotency-Key를 시계·카운터·세션 해시로 만듦 |

CI `preview` job(`bun run test:preview`)은 웹 preview에서 통과하는 화면 테스트만 돌린다: auth, bots 전부, `screens/me/me.test.contract`, `screens/me/settings-refresh.test.contract`, `screens/materials/materials.test.contract`, `screens/materials/docs.test.contract`, `screens/applications/applications.test.contract`, `components/a2ui/fixtures.test.contract`. 채팅(`chat`, `attach`)은 web preview에서는 기록용 단계로 돌고, linux preview에서는 실패하면 job을 멈춘다(linux에서 54·16개 모두 통과).

웹 preview에서만 실패하는 화면 테스트(원인: 웹 JS 호스트 한계):
- `screens/me/me-data.test.contract`: "the 나 tab says it is loading until the profile arrives", "a failed billing read leaves the plan row out …", "memories: 모두 지우기 is not there while the list is still loading", "the profile page says it is loading, and an editor whose read failed retries it". 네 읽기를 한 번에 보내지 못해, 테스트가 정한 한 번의 `clock` 안에 끝나지 않는다.
- `screens/materials/upload.test.contract`: 올리기 4개. Rust `uploadFile`은 파일을 `body_from`으로 디스크에서 흘려 보내는데, 웹 JS 호스트는 이것을 Rust 모듈로 넘기지 못한다(`exactBodyFrom cannot cross the Rust module seam`). 공유(`saveFile`) 1개는 통과한다.
- `screens/chat/chat.test.contract`: "spent credits show the banner when the chat opens, and ULTRA offers credits …" 1개. 크레딧 구매 정산이 `purchase`와 같은 이유로 웹에서 되지 않는다.
- `screens/chat/chat.test.contract`: "an @ opened again after its lists went stale …" 1개. @ 목록의 30초 캐시가 `now`(`store.epoch_at_zero()+store.clock_ms()`)로 만료를 보는데, 웹 JS 호스트의 Rust 모듈은 테스트의 `clock +31000`을 받지 못해 캐시가 계속 신선하다. 네이티브 World 테스트와 parity는 통과한다.
- `screens/chat/chat.test.contract`: "the link sheet takes an address and sends it with the hub profile" 1개. Rust `chatReadClipboard`는 `Need::Native`(exact-native 요청)로 읽는데, 웹 호스트에서는 이 요청이 press 전체를 막아 시트가 열리지 않는다. TS는 `@exact/clipboard`를 모듈 seam으로 불러 통과한다.
- `screens/chat/attach.test.contract`: "파일에서 고르기 keeps the picked file as the draft's one file …", "a file push-be will not take ends the send with its words …" 2개. 채팅 전송의 파일 올리기가 `body_from`을 쓰는데, 웹 JS 호스트가 이것을 Rust 모듈로 넘기지 못한다(`exactBodyFrom cannot cross the Rust module seam`).
- `screens/chat/attach.test.contract`: "a result card's share reads the document and exports its PDF; a failed export says so" 1개. `saveFile`이 `body_to`로 디스크에 쓰는데, 웹 JS 호스트가 이것을 Rust 모듈로 넘기지 못한다(`exactBodyTo cannot cross the Rust module seam`).
- `screens/me/purchase.test.contract`: 구매·복원 9개. 정산이 `@exact/purchases` 모듈 호출과 정산 합류(대기)를 쓰는데, 웹 JS 호스트의 Rust 모듈에서는 둘 다 TS처럼 되지 않는다.

Exact 팀에 보낼 요청은 `docs/exact-issues/web-js-rust-module-limits.md`에 초안만 남겼다(외부 게시는 owner 결정).

## 화면 테스트 호스트: linux

웹(JS 대상)에서는 Rust 소스가 continuation을 못 쓰고 시계도 0이다. 그래서 3c-6 뒤 test:web은 로그인 갱신 대기·로그아웃·푸시 등록 경로를 검증하지 못한다. 네이티브 호스트는 `Held`를 주차하고 `Again`으로 풀며 시계를 준다. 그래서 CI에 linux job을 둔다.

- `app.json`의 `host.linux`와 `deploy.store.linux: "0"`은 화면 테스트용이다. 출시 대상은 iOS뿐이고, linux 바이너리는 배포하지 않는다.
- `bun run xtask exact linux`로 headless 호스트를 빌드하고, `bun run xtask exact test linux <파일>`로 돌린다. macOS에서도 화면 없이 돈다.
- ubuntu CI에서 TS가 답하는 화면 테스트 360개 중 358개가 통과한다(실패하면 job을 멈추는 19개 파일 358개 전부, 기록용 2개 파일 2개는 실패). 실패 2개는 모두 test:web과 iOS 시뮬레이터에서는 통과하는 호스트 한계다.
  - `applications/pull-refresh`: 당겨서 새로고침은 목록 drag다. headless linux 호스트는 목록 drag의 contact를 첫 move에서 잃는다("no contact is down"). Exact가 이미 알고 있는 일이다(QUEUE.md, "Keep a headless Linux list drag through lift"). 이 테스트만 파일로 나눠 `applications`는 게이트로 돈다.
  - `bots/row-preview`: linux 호스트는 context menu를 그릴 때 `contextPreview` 행을 빼고 만든다(Exact `host/painted/src/presenter/top/shape.rs`의 `menu`). 그래서 눌러 볼 미리보기가 없다. 이것도 파일로 나눠 `bots`는 게이트로 돈다.
  - `profile`의 2개(거절 토스트, 마지막 사이트를 지우면 시트 닫힘)는 테스트 순서 문제였다(#102와 같은 원인). 네이티브 호스트는 쓰기의 답과 `refreshes` 다시 읽기를 입력 단계 안에서 끝낸다. 그래서 고정된 `answer source botProfile`이 쓰기 전 프로필을 다시 답했다. 앞의 것은 스위치가 켜진 채로 돌아가 두 번째 `type`이 아무 쓰기도 보내지 않았고, 뒤의 것은 사이트가 되살아나 `closeEmpty`가 돌지 않았다. 쓰기 뒤 서버 상태를 그 입력 바로 뒤에 걸어 고쳤다. `answer source`는 걸자마자 살아 있는 resource에 다시 답하므로 입력 앞에 걸면 안 된다.
  - `optimistic`은 앱 결함이 아니라 테스트 순서 문제였다. 네이티브 호스트는 쓰기의 답과 그 답이 부르는 `refreshes` 다시 읽기를 tap 안에서 끝낸다. 그런데 테스트는 쓰기 뒤의 서버 상태(목록)를 tap 뒤에 걸었다. 그래서 다시 읽기가 쓰기 전 목록을 받았고, 답이 온 쓰기는 overlay에서 빠졌다(`contract-for-humans.md`: 쓰기는 "its own reply and the answer asked after it"까지만 보인다). 네이티브에서도 overlay는 불린다(쓰기 대기 중과 답 뒤 두 번). 쓰기 뒤 목록을 tap 전에 걸어 고쳤다. 네이티브에서는 `answer fetch … after <ms>`가 쓰기의 답도 다시 읽기도 늦추지 못해(iOS 시뮬레이터, `after 600000`) 답 전 순간을 볼 수 없다(Exact 피드백 초안은 `docs/exact-issues/native-fetch-after-ignored.md`). 그래서 답 전 단언(overlay를 끄면 실패하는 것)은 `optimistic-before-reply.test.contract`로 나눠 웹(test:web, test:preview)에서만 돌린다.
- macOS에서 돌린 linux 호스트는 popover를 띄우지 못한다("Linux does not support popover presentation"). 그래서 로컬 macOS에서는 42개가 실패한다. 판정은 ubuntu CI 결과로 한다.
- Exact의 네이티브 호스트는 data 타입에 `Send`를 요구한다(`Placed<D: DataSource + Send>`). `Box<dyn Flow>`, `Box<dyn FnMut(&Store) -> String>`, `steps::Finish`의 `Box<dyn FnOnce>`를 들고 있으면 웹은 빌드되지만 linux 빌드는 `E0277`로 멈춘다(같은 `Placed`를 쓰는 iOS도 같을 것이다). `Flow: Send`처럼 경계를 붙여라. #80 뒤 develop이 이 이유로 linux에서 빌드되지 않았고, 이 PR에서 고쳤다. `data/tests/send.rs`가 `PushBot: Send`를 cargo test로 지킨다.
- linux job은 마지막에 preview(`PUSH_BOT_RUST_PREVIEW=1`)로 다시 빌드해 Rust가 답하는 화면(app, auth, push, bots 중 linux에서 다 통과하는 new-bot·optimistic·poll, me 4개)을 돌린다. 128개가 통과한다. 웹 preview에서만 실패하는 `me-data`(5개)·`purchase`(19개)도 linux에서는 통과한다. 다만 auth·push 화면 테스트에는 `Held`를 일부러 만드는 시나리오(401 갱신 대기)가 아직 없다.
- 네이티브 호스트(iOS, linux)는 `answer fetch … after <ms>`로 쓰기의 답을 붙잡지 못한다. 러너는 `after`를 continuation 없는 요청(`fault_dispatch`)에만 걸고, TS 모듈의 fetch와 Rust `Steps`의 fetch는 continuation이 있어 `dispatch_work`로 간다(Exact `host/painted/src/presenter.rs`, `host/apple/src/abi.rs`의 같은 분기). linux에서 프로필 스위치 PATCH에 `after 5000`을 걸어도 다시 읽기가 이미 끝나 있었다(TS·Rust preview 둘 다, 웹은 붙잡힘). 그래서 답 전 overlay 단언은 웹 전용 `optimistic-before-reply.test.contract`에만 있다. Exact 피드백 초안은 `docs/exact-issues/native-fetch-after-ignored.md`(보내지 않음).

## iOS에서만 실패하던 화면 테스트

iOS 시뮬레이터(`test ios`)에서만 실패하던 4개를 원인별로 나눴다(iPhone 17 Pro, iOS 26.5).

- 알림 목록이 비었을 때(`bots`의 2개): 앱 결함이었다. `EmptyArea`가 자리를 `resize` 때 한 번만 읽었는데, 종을 눌러 밀려 들어오는 동안 읽은 y로 위 여백을 잡아 글이 48pt 아래에 머물렀다. fo-mobile은 `EMPTY_SETTLE_MS`(150ms) 뒤에 한 번 더 읽는다(`src/shared/components/empty-area.tsx`). 같은 다시 읽기를 넣었다. 테스트는 `clock +150`으로 그 읽기를 기다린다.
- 시간 바퀴 높이(`profile`): 테스트 문제였다. iOS 26은 `fit-content` 시트를 떠 있는 카드로 줄여(0.96배) 그린다. Exact도 이를 "a presentation the platform draws scaled"로 적는다(`host/apple/Sources/ExactKit/IOS/AgentNativeIOS.swift`). 그래서 저작한 120(fo-mobile `WHEEL_HEIGHT.short`)이 115.22로 읽힌다. 시간 바퀴 120 단언은 시트를 그대로 그리는 web과 linux에서만 돈다.
- 허용한 사이트 다시 시도(`profile`): Exact iOS 호스트 한계다. 오류 블록이 있던 시트가 짧은 목록으로 바뀌어도 `fit-content` 시트가 줄지 않아 아래 33pt가 빈다(새로 띄우면 219.89, 단계 뒤 252.53, 시간이 지나도 같다). 늘 그렇지는 않다. develop 병합 뒤 세 번 돌려 두 번은 통과했다. 호스트의 detent 맞춤이 경합하는 것으로 보인다. 피드백 초안은 `docs/exact-issues/fit-content-sheet-stays-tall.md`(보내지 않음). 테스트는 그대로 둔다.

## 3c-6 전환 PR 준비물

도구는 둘이다.

- `bun run xtask ts-zero [--list] [--strict]`(Rust, `.xtask/src/ts_zero.rs`): `exact.mjs`(Exact의 생성 파일)와 `docs/`(Exact 이슈 재현물)를 뺀 모든 `.ts/.tsx/.mts/.cts/.js/.jsx/.mjs/.cjs`의 파일·줄 수를 센다. `scripts/`도 센다(owner 규칙은 TS 0줄이다). `bun run check`에는 보고 모드로 들어 있고, 3c-6에서 `--strict`(0이 아니면 실패)가 된다. 지운 파일은 세지 않는다.
- `bun scripts/cutover.ts [--write]`: 3c-6의 기계적인 부분을 만든다. 기본은 dry run으로 바뀔 것과 손으로 할 목록을 보여 준다. `--write`는 다음 셋 중 하나라도 어긋나면 거절한다. (1) `RUST_SOURCES`가 계약(`app.contract.d.ts`의 `SourceMap`, 지금 113개)의 모든 소스를 덮는지, (2) 옮기기로 한 `scripts/` 파일이 모두 Rust로 옮겨졌는지, (3) 작업 트리가 깨끗한지.
  - 자동: `data/src/lib.rs`의 `cfg` 두 갈래를 지우고 `PREVIEW_SOURCES`를 유일한 `RUST_SOURCES`로, 다른 `data/` 파일의 이름 바꾸기, 앱 TS와 "지움" 표시된 `scripts/` 파일 `git rm`, `package.json`에서 `typecheck`·`test`·`test:preview`·`es-hangul` 제거와 `check`의 `ts-zero` strict 전환.
  - 손(스크립트가 출력한다): `data/build.rs`의 `push_bot_preview`, `PREVIEW_SETTING`·`preview_refusal`, CI `preview` job, `data/src/tests.rs:20`과 `data/src/infra/secret.rs:86`이 `app.ts`를 `include_str!`로 읽어 grants를 대조하는 부분(Rust 기대값으로 바꾼다. `grants`와 `overlay`는 `app.ts`가 아니라 `PushBot`이 답한다), README, `biome.json`·`tsconfig.json`, `bun.lock`.
  - 이미 처리: `scripts/lib/api-origin.ts`가 `domain/constants`를 가져와 `types`·`test:web`이 멈추던 것은 이 PR에서 스테이징 주소를 그 파일에 두어 끊었다.

### scripts/의 TS (36개, 5177줄)

`scripts/`도 TS 0줄에 들어간다. 필요 없는 것은 3c-6에서 지우고, 남길 도구는 `.xtask/`(별도 Rust crate, `cargo run --manifest-path .xtask/Cargo.toml -- <동사>`)로 옮긴다. xtask는 보이는 폴더에 두면 Exact가 자기 workspace(`.exact/shells`)에 넣으라고 요구하는데, 그 workspace는 `bun run setup` 뒤에야 생겨서 setup 자체를 xtask로 못 돌린다. 그래서 Exact가 훑지 않는 숨김 폴더 `.xtask/`에 독립 workspace로 둔다. 이름은 `push-bot-` 접두를 쓰지 않는다(target 공유 거부 규칙). 옮기는 PR은 3c-6 앞에 따로 올린다. 표는 `scripts/cutover.ts`의 `SCRIPT_PLAN`과 같고, `scripts/cutover.test.ts`가 `scripts/`의 모든 파일이 표에 있는지 지킨다.

| 파일 | 하는 일 | 처리 | 이유 |
|---|---|---|---|
| `parity/*` 13개(run, capture, code, compare, fo, pb, report, scan, screens, sign-in, sources, 테스트 2) | fo-mobile과 Contract 값 대조, TS 소스 응답 기록 | 3c-6에서 지움 | 기록기가 지워지는 TS(`data/`, `domain/`)를 가져온다. 3c-6 직전에 마지막 기록을 `data/src/<기능>/fixtures/parity` 픽스처로 남긴다 |
| `smoke/*` 2개 | 로컬 push-be에 TS 데이터 계층으로 부르는 스모크 | 3c-6에서 지움 | TS 데이터 계층 전용. 같은 순서의 실서버 스모크가 필요하면 Rust 통합 테스트로 새로 쓴다 |
| `typecheck.ts` | TS 타입 검사 | 3c-6에서 지움 | 검사할 TS가 없다 |
| `scripts.test.ts` | 아래 도구들의 단위 테스트 모음 | 3c-6에서 지움 | 각 도구를 옮길 때 그 테스트를 Rust 테스트로 같이 옮긴다 |
| ~~`sync-contract.ts`~~ | push-fe API 타입을 `data/api/contract/*.ts`로 복사 | 지움(옮기지 않음) | 복사 대상이 TS 폴더다. Rust 계약 타입(`data/src/contract/`)은 직접 고친다 |
| `cutover.ts`, `cutover.test.ts` | 이 전환 도구 | 3c-6에서 지움 | 한 번 쓰고 끝난다. `--write`가 자기 자신도 지운다 |
| ~~`exact-checkout.ts`, `lib/rustup.ts`~~ | `setup`·`preinstall`·`bump`: Exact 체크아웃 고정 | 옮김: xtask `setup`·`check`·`bump` | `bun run setup`의 핵심 |
| ~~`exact.ts`, `lib/api-origin.ts`(+테스트)~~ | `exact.mjs`를 rustup PATH와 스테이징 주소로 감싼다 | 옮김: xtask `exact`(`lib/rustup.ts`는 `exact-checkout.ts`가 쓰는 동안 남는다) | 모든 Exact 명령(`types`, `test:web`)이 지난다 |
| ~~`cargo-test.ts`~~ | `exact.mjs lock`, `cargo fmt --check`, `cargo test` | 옮김: xtask `test` | `check`의 마지막 단계 |
| ~~`a2ui-gen.ts`(+테스트)~~ | A2UI 레벨 Contract와 렌더 테스트 생성 | 옮김: xtask `a2ui-gen`(`data/src/domain/a2ui/tests/gen.rs`가 Rust `domain::a2ui`로 만들고 `cargo test`가 최신인지 확인) |
| ~~`check-late-children.ts`, `settle-lint.ts`(+테스트)~~ | `.contract`·`.test.contract` 정적 검사 | 옮김: xtask `lint`(#95) | 읽는 것이 Contract 파일이라 언어만 바꾸면 된다 |
| ~~`sync-tokens.ts`, `sync-legal.ts`, `lib/upstream.ts`~~ | push-fe에서 토큰·약관 가져오기 | 옮김: xtask `sync tokens`·`sync legal` | `app.forma`·`documents.json`을 만든다 |
| ~~`gate/stream-proxy.ts`~~ | iOS 게이트용 가짜 chat 스트림 서버 | 옮김: xtask `gate-proxy`(전달은 `curl`로, std만 써서 TLS가 없다) |

이 표대로 하면 `scripts/`에 TS가 남는 동안 `ts-zero --strict`는 실패한다. 3c-6의 `--write`는 옮겨야 할 파일이 남아 있으면 거절하므로 순서가 지켜진다. 옮기는 PR을 먼저 올리고 3c-6을 마지막에 올린다.

### 전환 PR에서 돌릴 검증

앞 단계가 막히면 다음으로 가지 마라. 1~4는 3c-6을 올리기 전에 `RUST_SOURCES = 전부`인 브랜치에서 한 번 먼저 돈다.

1. **TS 0줄**: `bun run xtask ts-zero --strict`가 0으로 끝난다.
2. **로컬 검사**: `bun run check`(cargo fmt·cargo test 포함), `bun run types:check`.
3. **parity 전부**: 지우기 전에 `bun run parity`로 TS와 Rust가 같은 입력에 같은 답을 내는 픽스처를 모두 통과시키고 마지막으로 기록한다. 업로드만 픽스처가 없다(multipart와 raw body 차이, 위 시점 절).
4. **화면 테스트 전체**: `bun run test:web`. 기준 호스트는 네이티브다. 이는 #83(linux 호스트 CI `linux` job)이 머지된 뒤에 성립한다. 웹 JS 호스트는 continuation·시계가 없어 로그인 갱신 대기, 로그아웃, 푸시 등록, 구매 정산을 검증하지 못한다(위 표).
   - #83 결과: 실패하면 job을 멈추는 15개 파일에서 307개 통과, 0개 실패. 기록용 4개 파일은 45개 통과, 5개 실패(applications 당겨서 새로고침, bots 미리보기, optimistic 음소거, profile 둘). 3c-6 전에 이 5개를 원인별로 정리한다. 호스트 차이 2개는 linux에서 건너뛰거나 테스트를 나누고, 미확정 3개(mutation 답 뒤 `then`/`after` 경로)는 먼저 원인을 가른다.
   - `PUSH_BOT_RUST_PREVIEW`가 사라지므로 CI는 `web`과 `linux` 둘로 돌고, `linux` job의 기록용 파일도 필수로 올린다.
   - 401 갱신 대기(`Held`→`Again`) 화면 테스트가 auth에 없다. 전환 전에 더하거나, cargo test(`a_boot_with_the_keychain_locked_is_pending…`)가 지키는 것으로 갈음한다고 PR에 적는다.
5. **CI 전부 초록**: check, web, linux(#83 머지 뒤). 실패한 테스트가 미리보기에서 이미 본 것인지 확인한다.
6. **iOS 시뮬레이터**: 시뮬레이터 하나만 만든다. `bun exact.mjs verify ios`로 빌드하고 로그인(전화번호 → 인증 코드) → Bot 홈이 뜨는지 본다. 끝나면 시뮬레이터와 `CARGO_TARGET_DIR`를 지운다. 실제 기기·푸시·구매는 이 PR에서 확인하지 못하면 "iOS 확인 필요"로 적는다.
7. **갱신기 하나**: TS `client.ts`·`refresher.ts`가 지워졌고 Rust `auth::refresher`만 `secret.keep session`을 쓰는지 `rg "keep session"`으로 확인한다(#58 경합).
8. **되돌리기**: PR 하나를 되돌리면 TS 경로로 돌아가는지(커밋이 전환만 담는지) 본다.
9. **계정이 바뀐 뒤 온 채팅 답**: 채팅 흐름이 시작한 뒤 로그인이 바뀌면, 그 뒤에 온 답은 `data/src/chat/owned.rs` 의 `ChatFlow::stale` 로 간다. `bot()` 으로 Bot 을 알려 주는 흐름은 그 Bot 세션이 새로 만들어진 경우에도 그렇다. `bot()` 이 없는 흐름은 로그인 변경만 막는다. 기본값은 401 종류의 실패(`ACCOUNT_CHANGED`)다. Thread·Stop·Clear 는 지금 화면을, PageBack 은 지금의 이전 대화 답을, Grant·QuickStartSend 는 `ok: false` 를 돌려준다. 3c-6 연결 뒤 linux 화면 테스트나 시뮬레이터에서 확인한다. `chatBot`·`chatQuick`·`chatMentionLists` 같은 읽기가 진행 중일 때 로그아웃하고 다른 계정으로 들어가, 화면이 이 실패를 빈 값, 오류 문구, 다시 읽기 중 무엇으로 그리는지 본다. 이전 계정의 오류 문구가 다음 계정 화면에 남으면 resource 의 `else` 나 그 흐름의 `stale` 답을 고친다.

## 주석 금지 (coding-hooks)

- `.contract`와 `.rs`에는 주석이 없다. `.rs`는 `bun run xtask lint comments`가, `.contract`는 `.contract-comments/`의 `cargo test`가 막는다(둘 다 `bun run check`와 CI의 check job). `.contract`는 손으로 짠 스캐너 대신 Exact의 파서에 묻는다: `//`가 나오는 자리마다 거기서 줄 끝까지(또는 `}`·`` ` ``까지)를 공백으로 덮어도 파싱 결과(AST)가 같으면 Exact가 버리는 주석이므로 실패다. 문자열·템플릿 안의 `//`나 `${name // c}`도 Exact가 보는 그대로 판정한다. 예외는 Exact의 경고 id(`contract/lower/src`의 `lower-…`)만 적은 `// exact-accept <id>` 단독 줄과, xtask가 쓰는 생성 파일 머리글의 정확 일치(`theme/tokens.contract` 1·2줄, `components/a2ui/levels.contract`·`fixtures.test.contract` 1줄; 생성기가 다시 쓴다)뿐이다. `.contract-comments/`는 Exact 체크아웃의 `contract-syntax`를 경로로 쓰는 별도 crate다(`data/`에 넣으면 셸 워크스페이스의 같은 crate와 lockfile이 충돌한다).
- 주석에 있던 의미는 이름(컴포넌트·액션·상수·함수)과 테스트 이름이 말한다. 지울 때 필요했던 사실 하나는 이 문서에 둔다: 어떤 화면 테스트가 어느 호스트에서만 도는가.
  - `screens/applications/pull-refresh.test.contract`: 헤드리스 linux 호스트가 목록 드래그의 접촉을 첫 이동에서 잃는다(Exact QUEUE.md "Keep a headless Linux list drag through lift"). linux에서는 기록용이다.
  - `screens/bots/row-preview.test.contract`: linux 호스트는 컨텍스트 메뉴를 미리보기 행 없이 만든다(Exact `host/painted/src/presenter/top/shape.rs`의 `menu`). linux에서는 기록용이다.
  - `screens/bots/optimistic-before-reply.test.contract`: 웹에서는 fetch 답이 `clock data`에 도착해 `clock settle`이 보내기와 답 사이의 순간이다. 네이티브는 `answer fetch … after`가 있어도 탭 안에 답과 다시 읽기가 끝나므로 웹 전용이고, 네이티브는 `optimistic.test.contract`가 맡는다.
  - `screens/me/purchase.test.contract`: 웹에는 스토어가 없어(`purchasesStatus().available`이 false) 가짜 스토어가 거래를 쌓고 정산이 `POST billing/iap/verify`로 보낸다.
  - `screens/bots/sheets.contract`의 분절 슬라이더: `-exact-layout-transition="250ms ease-out"`은 fo-mobile `SEGMENT_SPRING`(speed 18, bounciness 2)의 대용이다. iOS에서 튕김이 보이면 스프링으로 맞춘다.
