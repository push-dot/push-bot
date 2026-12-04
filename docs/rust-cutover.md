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
| 3c-6 전환 | `RUST_SOURCES` = 전부. `app.ts`·`data/**/*.ts`·`screens/*/sources.ts`·`components/*/sources.ts`·`domain/**/*.ts`·`tests/*.ts`·`*.test.ts` 삭제. package.json의 `es-hangul`·`typecheck`·`bun test` 정리, `scripts/check` 갱신, README | 모든 소스를 Rust 한 곳이 답한다. 갱신기와 세션 세대도 하나다 | **test:web 전체**(CI web): 화면 계약이 그대로 통과하면 동작이 같다는 뜻이다. iOS 시뮬레이터에서 로그인 → Bot 홈. `bun run check`·`types:check` |

- domain 의존: 3c-2·3c-4·3c-5는 domain worker의 `feat/rust-domain-rest`(quick-start, billing, me, bots notifications 등)가 develop에 들어간 뒤 시작한다. 3c-1과 3c-3은 지금 있는 domain으로 된다.
- 각 dark PR은 test:web을 CI web job에서 돌린다. 앱이 TS로 답하므로, 여기서 보이는 것은 "아직 아무것도 깨지지 않았다"는 것뿐이다.

## 전환 PR의 위험을 미리 줄이는 방법

- 3c-1부터 `build.rs`가 `PUSH_BOT_RUST_PREVIEW=1`을 읽어 `cfg(push_bot_preview)`를 켠다. 웹(wasm32)과 linux 화면 테스트 빌드에서만 받고(Mac에서 빌드한 linux 호스트는 macOS 빌드라 macOS도 받는다), 출시·share·ios(시뮬레이터·기기) 빌드는 멈춘다. 이 cfg가 켜지면 `RUST_SOURCES`에 그때까지 만든 dark 소스가 모두 들어간다.
- 각 dark PR은 로컬에서 이 플래그로 자기 화면의 `*.test.contract`를 돌리고, 결과를 PR에 적는다. 이 미리보기에서는 TS와 Rust 갱신기가 함께 돌지만, 가짜 서버로 하는 테스트일 뿐이고 출시 빌드에는 들어가지 않는다.
- 3c-6은 `RUST_SOURCES`를 바꾸고 TS를 지우기만 한다. 그래서 그 PR의 test:web 실패는 미리보기에서 이미 본 것이어야 한다.

## 시점

- chat 스트림·업로드·purchases·push·clipboard
  - push: 3c-1. clipboard(`chatReadClipboard`): 3c-5(chat 소스). 모듈 바인딩은 #67에서 실증했다.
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
| 한 답의 여러 요청(`more_for`)과 요청별 답(`parse_fetch_for`) | logic seam이 `parse_for`만 부르고, `rust-data.js`는 호출마다 요청 하나 | 병렬 읽기가 차례 읽기가 됨(웹 빌드는 `cfg(target_arch = "wasm32")`이라 자동으로 차례로 읽음), 다시 물은 호출의 답 짝짓기(웹은 FIFO) |
| `forgotten` | 웹 runner가 넘기지 않음 | 놓아 준 호출을 정리하지 못함 |
| 엔트로피 | `data/src/crypto.rs:221` | 웹에서는 Idempotency-Key를 시계·카운터·세션 해시로 만듦 |

CI `preview` job(`bun run test:preview`)은 웹 preview에서 통과하는 화면 테스트만 돌린다: auth, bots 전부, `screens/me/me.test.contract`, `screens/me/settings-refresh.test.contract`.

웹 preview에서만 실패하는 화면 테스트(원인: 웹 JS 호스트 한계):
- `screens/me/me-data.test.contract`: "the 나 tab says it is loading until the profile arrives", "a failed billing read leaves the plan row out …", "memories: 모두 지우기 is not there while the list is still loading", "the profile page says it is loading, and an editor whose read failed retries it". 네 읽기를 한 번에 보내지 못해, 테스트가 정한 한 번의 `clock` 안에 끝나지 않는다.
- `screens/me/purchase.test.contract`: 구매·복원 9개. 정산이 `@exact/purchases` 모듈 호출과 정산 합류(대기)를 쓰는데, 웹 JS 호스트의 Rust 모듈에서는 둘 다 TS처럼 되지 않는다.

Exact 팀에 보낼 요청은 `.exact/diary`에 초안만 남겼다(외부 게시는 owner 결정).

## 화면 테스트 호스트: linux

웹(JS 대상)에서는 Rust 소스가 continuation을 못 쓰고 시계도 0이다. 그래서 3c-6 뒤 test:web은 로그인 갱신 대기·로그아웃·푸시 등록 경로를 검증하지 못한다. 네이티브 호스트는 `Held`를 주차하고 `Again`으로 풀며 시계를 준다. 그래서 CI에 linux job을 둔다.

- `app.json`의 `host.linux`와 `deploy.store.linux: "0"`은 화면 테스트용이다. 출시 대상은 iOS뿐이고, linux 바이너리는 배포하지 않는다.
- `bun scripts/exact.ts linux`로 headless 호스트를 빌드하고, `bun scripts/exact.ts test linux <파일>`로 돌린다. macOS에서도 화면 없이 돈다.
- ubuntu CI에서 TS가 답하는 화면 테스트 361개 중 356개가 통과한다. 실패 5개는 모두 test:web에서는 통과한다. 2개는 호스트 기능 차이고, 3개는 원인을 아직 모른다.
  - 목록의 당겨서 새로고침이 linux에서는 drag가 아니다(`applications`, 1개).
  - context menu가 미리보기(`row-preview`)를 그리지 않는다(`bots`, 1개).
  - Bot 쓰기 3개가 답 뒤에 오는 일을 놓친다. 낙관적 음소거가 메뉴에 안 보이고(`optimistic`), 거절 토스트가 안 뜨고, 마지막 사이트를 지워도 시트가 안 닫힌다(`profile`). 셋 다 mutation의 `then`이나 `after` 타이머가 답 뒤에 돌아야 하는 경로다. 웹과 순서가 다른 까닭이 Exact 호스트인지, 웹의 순서에 기대는 앱인지 아직 가르지 못했다.
  - 그래서 CI는 이 4개 파일을 기록용(`continue-on-error`)으로 돌리고, 나머지 15개 파일은 실패하면 job을 멈춘다.
- macOS에서 돌린 linux 호스트는 popover를 띄우지 못한다("Linux does not support popover presentation"). 그래서 로컬 macOS에서는 42개가 실패한다. 판정은 ubuntu CI 결과로 한다.
- Exact의 네이티브 호스트는 data 타입에 `Send`를 요구한다(`Placed<D: DataSource + Send>`). `Box<dyn Flow>`, `Box<dyn FnMut(&Store) -> String>`, `steps::Finish`의 `Box<dyn FnOnce>`를 들고 있으면 웹은 빌드되지만 linux 빌드는 `E0277`로 멈춘다(같은 `Placed`를 쓰는 iOS도 같을 것이다). `Flow: Send`처럼 경계를 붙여라. #80 뒤 develop이 이 이유로 linux에서 빌드되지 않았고, 이 PR에서 고쳤다. `data/tests/send.rs`가 `PushBot: Send`를 cargo test로 지킨다.
- linux job은 마지막에 preview(`PUSH_BOT_RUST_PREVIEW=1`)로 다시 빌드해 Rust가 답하는 화면(app, auth, push, bots 중 linux에서 다 통과하는 new-bot·poll, me 4개)을 돌린다. 119개가 통과한다. 웹 preview에서만 실패하는 `me-data`(5개)·`purchase`(19개)도 linux에서는 통과한다. 다만 auth·push 화면 테스트에는 `Held`를 일부러 만드는 시나리오(401 갱신 대기)가 아직 없다.
