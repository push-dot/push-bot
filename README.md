# push-bot

Push 앱(fo-mobile)의 Bot 기능을 따로 떼어 낸 iOS 앱이에요. [Expo Exact](https://github.com/expo/exact)로 만들고, 번들 ID는 `app.push.bot`, 앱 이름은 "Push Bot"이에요.

iPhone 전용 앱이에요. web 호스트는 개발과 화면 테스트에만 써요. web으로 배포하는 스크립트와 `deploy.store.web` 은 두지 않아요(web의 `secret.keep` 은 localStorage라 토큰을 지킬 수 없어요).

지금은 기반만 있어요. 로그인 게이트(로그인 전, 입장 대기, 입장 완료)와 하단 탭 4개(Bot, 자료함, 지원함, 나)가 제목만 보여 주고, 데이터 계층(API 클라이언트, 세션 저장, 토큰 갱신, `exactStream` 어댑터)은 단위 테스트로 검증했어요.

## 시작하기

준비물은 Bun 1.4.2, rustup, git이에요. Exact는 패키지 배포가 없어서 고정한 커밋을 직접 받아요.

```sh
curl -fsSL https://bun.sh/install | BUN_INSTALL=~/.bun-1.4.2 bash -s bun-v1.4.2
export PATH=~/.bun-1.4.2/bin:$PATH
bun run setup                           # ~/.cache/push-bot/exact/<커밋> 에 고정 커밋을 받고 web setup, .exact/checkout 링크, bun install 까지 순서대로
bun run test:web                        # app.test.contract 와 screens/*/*.test.contract 를 web 호스트에서 실행
bun exact.mjs web                       # 개발 서버 http://127.0.0.1:8765/
bun run check                           # app.contract.d.ts 만들기, 타입 검사, 린트, iOS 배경 가림 검사, 단위 테스트
```

- `bun install` 만 먼저 하면 `@exact/clipboard` 를 못 찾으니, `preinstall` 이 `bun run setup` 을 쓰라는 안내와 함께 멈춰요. CI와 `scripts/smoke` 도 같은 확인을 거쳐요. 체크아웃만 받으려면 `bun run xtask install` 이에요.
- Exact는 커밋마다 따로 받아요(`~/.cache/push-bot/exact/<커밋>`). 같은 커밋을 쓰는 worktree는 한 디렉터리를 같이 쓰고, 다른 커밋은 다른 디렉터리를 써요. 받는 동안에는 `~/.cache/push-bot/exact/.lock` 잠금을 걸어서 여러 worktree가 동시에 `install` 해도 한 번만 받아요. 한 worktree가 `bump` 해도 다른 worktree의 링크는 그대로예요.
- `EXACT_HOME` 으로 받을 위치를, `EXACT_REPO` 로 받아 올 저장소(로컬 미러 등)를 바꿀 수 있어요. 고정 커밋이 바뀐 브랜치로 옮겼으면 `install` 을 다시 실행하세요.
- macOS에서 `contract` 명령이 처음 컴파일러를 빌드할 때 Xcode 라이선스 동의가 없으면 링크 단계에서 멈춰요. `sudo xcodebuild -license accept` 를 한 번 실행하세요.
- iOS 시뮬레이터: `bun .exact/checkout/scripts/exact.mjs setup` 이 iOS 타깃과 Hermes 번들을 받아요(`setup --platform ios` 는 확인만 해요). `setup --check --platform ios` 가 모두 `ok` 면 `bun exact.mjs ios --run` 으로 빌드하고 띄워요. `bun run setup`, `bun run test:web`, `bun run types` 는 `bun run xtask exact`(`.xtask/src/rustup.rs`)를 거쳐 rustup의 `cargo` 를 PATH 맨 앞에 두고 실행해서, Homebrew `cargo` 가 앞에 있어도 `rust-toolchain.toml` 의 툴체인으로 빌드해요. rustup이 없으면 설치 안내와 함께 멈춰요. `bun exact.mjs ...` 를 직접 부르는 명령(`ios`, `share` 등)은 이 보호를 거치지 않으니 `bun run xtask exact ios --run` 처럼 부르거나 `export PATH=~/.cargo/bin:$PATH` 를 먼저 해요. 첫 빌드는 5분쯤, 그 뒤 Contract·TS만 바뀌면 몇 초예요.
- 서버는 `PUSH_BOT_API_ORIGIN` 으로 골라요. `data/runtime.ts` 에 기본값이 없어서 값이 없으면 Exact가 빌드를 멈춰요. `bun run xtask exact` 와 이를 거치는 `bun run` 명령은 값이 없을 때 staging(`https://push-be-staging.youngjoon568.workers.dev`)을 넣어요. 출시 빌드(`--release`·`--archive`·`--distribution`·`--bundle`, `deploy`·`push`·`release`, 환경에 `EXACT_UPDATE_TRUST=production`)는 값이 없으면 staging을 넣지 않고 멈춰요. production은 `PUSH_BOT_API_ORIGIN=https://push-be.youngjoon568.workers.dev` 를 환경이나 `.env.local` 에 적어요. `bun exact.mjs` 를 직접 부를 때도 같은 곳에 적어요. 이 값 하나가 API 주소(`<origin>/api/v1`)와 `net.fetch` grant 를 함께 정해서, staging 빌드는 production에 닿지 않아요. 빌드할 때 값이 앱에 들어가므로 시크릿은 넣지 마세요.

## 구조

세 계층으로 나눠요. 뷰는 데이터 계층을 거쳐서만 서버에 닿아요.

| 계층 | 위치 | 하는 일 | 하지 않는 일 |
|---|---|---|---|
| 뷰 | `app.contract`, `screens/**`, `components/**`, `theme/**` | 화면, 상태 바인딩, 액션 | `fetch`, 저장소, 업무 규칙 |
| 도메인 | `domain/**/*.ts` | 순수 함수와 타입: 세션 만료, 입장 상태, 에러 분류. 채팅 상태·SSE 해석·이어받기는 `domain/chat` | 네트워크, 저장소, Exact API |
| 데이터 | `data/**`, `screens/*/sources.ts`(그 기능이 쓰는 `components/*/sources.ts` 를 펼쳐 넣어요), `app.ts` | API 클라이언트, 세션 저장(`secret.keep`), 토큰 갱신, `exactStream` 어댑터, Contract 소스 연결 | 화면 배치 |

TS 코드는 Rust data crate(`data/Cargo.toml`, `data/src`)로 옮기는 중이에요. 목표는 TS 0줄이고, 소스 단위로 옮겨요. `data/src/lib.rs` 의 `RUST_SOURCES` 에 적은 소스는 Rust 가 답하고, 나머지는 아직 `app.ts` 가 답해요. 옮긴 소스는 `app.ts` 의 `RustSource` 에도 적어서 TS 쪽 타입에서 빼요. 두 목록이 같은지 `tests/rust-sources.test.ts` 가 확인해요.

| Rust 모듈 | 하는 일 | 모르는 것 |
|---|---|---|
| `domain/` | 순수 규칙(I/O 없음). 한글 줄바꿈 `text.rs`, 약관 나누기 `terms/`, 한글 검색 `hangul/`(es-hangul 없이), 날짜 `time.rs`, JS 숫자 규칙 `number.rs`, 자료함 `materials/`, 지원함 `applications/`, 서류 보기 `docs/`, 파일 올리기·공유 `files/`, 설정 문구 `settings/`, 파일 이름 규칙 `names.rs`, Bot 카드 `a2ui/`(프레임 파싱·답·로컬 동작·뷰), 대화 `chat/`(스트림 프레임, reducer, 이어받기, 기록 복원, 답 글 나누기, 찾기 표시, 리뷰 시트, thread 뷰), Bot 목록·만들기·프로필·먼저 보여 주기·오류·예약·알림 `bots/`, 나 화면 `me/`, 결제 `billing/`, 빠른 시작 `quick_start/` | `infra`, Exact 요청 |
| `contract/` | push-be 계약 타입(`data/api/contract` 의 Rust 판). domain 과 기능 모듈이 함께 읽어요 | domain 규칙, I/O |
| `infra/` | I/O 경계. `origin.rs` 서버 주소 정하기, `http.rs` API 호출 상태 기계 `Exchange`(base URL, `X-Client-App`, Bearer, `Idempotency-Key`, 에러 변환은 `domain/errors.rs`, 401이면 갱신 요청 후 한 번 재시도, 세션 읽기·만료는 `domain/session.rs`), `envelope.rs` `{data}` 꺼내기, `secret.rs` secret.keep(세션은 로그인·로그아웃마다 세대가 바뀌고, Keychain 이 아직 잠겨 있으면 로그아웃과 구분해 `read` 가 에러를 내요), `native.rs` 네이티브 모듈 호출(`@exact/purchases`·`push`·`clipboard`) | 화면, 기능 규칙 |
| `auth/` | 로그인·입장·로그아웃·푸시 기기. 규칙은 `domain/` 의 `access.rs`·`bot_access.rs`·`consent.rs`(입장), `phone.rs`(전화 인증 에러), `routing.rs`(링크). `refresher.rs` 토큰 갱신(세대, 단일 비행, 로그아웃 동결), `entry.rs`·`push_devices.rs` 흐름. 흐름마다 `infra/flow.rs` 의 `Flow` 상태 기계이고 `infra/task.rs` 의 `Task` 가 요청·갱신 합류·대기를 맡아요. 대기(`Want::Hold`)는 Exact 에 `Dispatch::Held` 로 넘겨 ordered lane 을 차지하지 않게 하고, 풀릴 때는 `Task::release`(Store 없이) 뒤 `Dispatch::Again` 이 ordered 순서 끝에 정착하면 `Task::again` 으로 재개해요. 토큰 갱신 교환은 `Independent` 라 ordered lane 뒤에 서지 않아요. 갱신을 띄운 task 를 버리면(`Task::cancel`) 비행을 풀고 기다리던 쪽은 401 로 끝나요(`infra/world.rs` 의 lane 모델 테스트) | 화면 |
| `terms/` 같은 기능 모듈 | 그 기능의 소스 답(`sources.rs`), 상수(`constants.rs`). 서버를 부르는 소스는 `infra::flow::Flow` 를 구현하고(`Reply::Answer` 로 shape 값을 돌려줘요), 기능의 메모리 상태는 `app.rs` 의 `App` 에 필드 하나로 둬요. `chat/` 은 예외예요. 흐름은 `owned.rs` 의 `ChatFlow` 를 구현하고, 소스 답 `owned::Started` 는 `owned()`·`now()` 만 만들 수 있어요. 흐름이 시작할 때 `owned()` 가 로그인 세대를 적어 둬요. `bot()` 으로 Bot 을 알려 주는 흐름(Thread·Stop·Clear·Grant·PageBack·QuickStartSend)은 그 Bot 세션의 epoch 도 적어 둬요. 그 뒤에 온 답은 로그인이 바뀌었거나, Bot 을 알려 준 흐름이면 그 Bot 세션이 새로 만들어졌을 때 `step` 대신 `stale` 로 가서 채팅 상태에 쓰이지 않아요. `bot()` 이 없는 흐름은 로그인이 바뀐 것만 막아요. `stale` 의 기본 답은 401 종류의 실패예요. Thread·Stop·Clear 는 지금 화면을, PageBack 은 지금의 이전 대화 답을, Grant·QuickStartSend 는 `ok: false` 를 돌려줘요 | 다른 기능 |

- `data/build.rs` 가 `app.contract` 의 shape 를 Rust 구조체(`contract::build_rust`)로, 계획에 있는 네이티브 모듈 호출을 Rust 함수(`contract::build_module_rust`)로 만들어요. Rust 에서만 부르는 모듈은 `app.json` 의 `rust.data.packages` 에 적어야 런타임이 받아 줘요. 적지 않으면 호출마다 `NotSupportedError` 예요(`data/tests/native.rs` 가 두 경우를 다 확인해요).
- 날짜: Rust data 에는 시간대가 없어서(`Store` 는 epoch 만 줘요) `domain/time.rs` 의 `Zone { offset_min }` 을 받아 RFC 3339/ISO 8601 시각과 날짜만 읽어요: `YYYY-MM-DD`(UTC 자정), 그 뒤에 `T`·`t`·공백과 `HH:MM[:SS[.소수]]`, `Z`·`z`·`±hh:mm`·`±hhmm`(없으면 그 Zone 의 시각). 그 밖의 형식(`2026/11/25`, RFC 1123, 두 자리 연도 등)은 읽지 않아요. 이 범위에서 bun `Date.parse` 와 같은지를 `data/src/domain/fixtures/dates.json`(965건)으로 확인해요. 마감일 같은 `YYYY-MM-DD` 는 `day_of` 가 그 Zone 의 하루로 읽어요(TS `dayOf` 처럼 넘치는 월·일은 넘겨요). `Local` 이 자기 Zone 을 들고 다녀요. 어느 offset 을 쓸지는 소스를 옮기는 PR 에서 정해요.
- 정규식 crate 는 쓰지 않아요. TS 정규식은 손으로 옮기고 경계마다 테스트를 하나 둬요. TS 와 결과를 맞춘 골든 픽스처는 `data/src/domain/fixtures/` 에 있어요: `es_hangul.json`(es-hangul 2.4.0 으로 돌린 `matchHangul` 순위, 텍스트 18 × 쿼리 329), `graphemes.json`(`Intl.Segmenter` 의 글자 경계. U+2060 이 글자 안에 들어가지 않는지 봐요), `dates.json`(bun `Date.parse` 결과).
- 파일명은 snake_case, 주석은 쓰지 않아요. 테스트는 같은 파일의 `#[cfg(test)] mod tests`, Exact 런타임까지 도는 테스트는 `data/tests/`, 가짜 `Store` 는 `data/src/testing.rs` 의 `store(&[(이름, 값)])` 예요.
- 서버 주소: `data/build.rs` 가 빌드할 때 `PUSH_BOT_API_ORIGIN` 을 환경, `.env.local`, `.env` 순서로 찾아 `infra/http.rs` 의 `API_ORIGIN` 에 넣어요. 없으면 개발 빌드는 staging, `EXACT_UPDATE_TRUST=production` 빌드(출시)는 빌드가 멈춰요. `https://host` 꼴이 아니어도 멈춰요. Rust 쪽 grant `net.fetch <origin>` 도 이 값으로 만들어요(`PushBot::grants`). `--release`·`deploy` 같은 출시 명령은 지금처럼 ``bun run xtask exact`` 가 먼저 막아요.
- 운영자 정보(사업자·개인)는 `components/terms/operator.json` 한 곳이에요. TS `LEGAL_OPERATOR`(설정의 사업자 정보)와 Rust 약관 부제·설정 사업자 줄(`domain/settings`)이 같은 파일을 읽어요.
- `bun run test:rust` 가 `bun exact.mjs lock`(`.exact/shells` 생성), `cargo fmt --check`, `cargo test` 를 차례로 돌려요. `bun run check` 와 CI `check` job 이 이걸 포함해요.
- `CARGO_TARGET_DIR` 은 worktree 마다 따로 줘요. Exact 는 같은 이름의 앱 crate(`push-bot-*`)를 가진 다른 앱 경로가 이미 쓰는 target 을 거절해요("each build would overwrite the other's").

```
app.contract            루트: 글꼴, 라우트 선언, 로그인 게이트, 하단 탭, 기능별 화면 묶음 연결
app.ts                  grants, 기능별 sources 를 펼쳐 모으기만 함. Rust 로 옮긴 소스는 RustSource 로 빼요
app.forma               색·간격·그림자 토큰 (`bun run xtask sync tokens` 가 생성)
app.test.contract       게이트·탭 전환·세션 종료 테스트
app.contract.d.ts       Contract 가 만든 소스 타입. 생성물이라 커밋하지 않아요(.gitignore). `bun run types` 가 만들어요
assets/fonts/           Noto Sans KR (fo-mobile 과 같은 파일, OFL)
assets/icon-1024*.png   앱 아이콘 (밝음, 다크, 틴트). Push 앱 아이콘과 같은 파일
docs/release/           출시 문서: 심사 메모, 개인정보 라벨 초안, 체크리스트
docs/exact-issues/      Exact 버그: 원인, 재현 앱, Exact 수정 패치, 이슈 초안, push-bot 우회
screens/<기능>/
  stack.contract        owns<기능>(route) 와 <기능>Screens: 이 기능의 라우트를 화면에 연결
  sources.ts            이 기능의 Contract 소스
  <기능>.test.contract  이 기능의 화면 테스트
  *.contract            화면들
components/             여러 화면이 쓰는 뷰 (chevron.contract 줄 끝 화살표, text.contract keepWords)
  files/                파일 받기·올리기 소스 saveFile, uploadFile. chat·materials·me가 쓰고 screens/materials/sources.ts 가 펼쳐요
  push/                 푸시 기기 등록(PushDevice)과 pushRegister 소스, 화면 테스트
  terms/                약관 본문(documents.json), 운영자 정보(operator.json), TermsDocument·TermsBody 뷰. termsDocument 소스는 Rust(data/src/terms)
  a2ui/                 Bot 카드(A2UI 표면) 렌더러. 채팅의 SurfaceRow 가 그리는 A2uiSurface, 루트 끝 테스트 입구 A2uiTestHarness (components/a2ui/README.md)
theme/tokens.contract   글자·큰 글자·모서리 스타일 (`bun run xtask sync tokens` 가 생성)
domain/                 순수 TS + *.test.ts
data/
  Cargo.toml, build.rs  Rust data crate push-bot-data (workspace ../.exact/shells). app.json rust.data 가 이 crate 의 PushBot 을 가리켜요
  src/lib.rs            PushBot(DataSource), RUST_SOURCES: Rust 가 답하는 소스 목록
  src/app.rs            App: 소스들이 함께 쓰는 메모리 상태(auth, 기능별 캐시)
  src/contract/         push-be 계약 타입(Material, BotRef 등)
  src/domain/           순수 Rust: text.rs(한글 단어 붙이기), terms/(조·문단·목록·표 나누기, 운영자 표기), hangul/(한글 검색),
                        time.rs(Zone·Local), number.rs(Math.round·toFixed·Number), materials/, applications/, docs/, files/, settings/, names.rs,
                        a2ui/(Bot 카드, 테스트는 domain/a2ui/fixtures 의 JSON 을 그대로 읽어요),
                        chat/(답 500개·카드 500개 캐시는 thread_local), bots/, fixtures/(골든 픽스처)
  src/infra/            http.rs(API 호출 Exchange, 401 갱신 후 재시도, domain/errors.rs·session.rs 를 읽어요), envelope.rs, secret.rs, flow.rs·task.rs(await 흐름 상태 기계와 실행기), world.rs(테스트용 스케줄러), origin.rs, native.rs(모듈 바인딩)
  src/auth/             로그인·세션 흐름(refresher, entry, push_devices, 규칙은 domain/access·bot_access·consent·phone·routing)
  src/terms/            termsDocument 소스
  src/chat/             채팅 소스 37개와 App.chat. 세션 소스(chatThread 스트림, chatSend·chatAnswer·chatStop·chatClear·chatGrant·chatOlder·chatMarked 등)는 session.rs·thread.rs, 단순 소스(chatBot, chatQuick, chatMentions 등)는 sources.rs 에 있어요. 모든 채팅 흐름은 owned.rs 의 ChatFlow 로만 만들어요. 늦은 답을 막는 규칙은 위 표의 기능 모듈 줄에 있어요
  src/materials/        자료함·서류 소스(materials, moreMaterials, materialDetail, docView 등 17개)와 App.library(목록 캐시, 첨부 stage). 아직 RUST_SOURCES 에 넣지 않았어요
  src/applications/     지원 현황 소스 applications, moreApplications
  src/files/            saveFile(exactBodyTo 로 받기), uploadFile(고른 파일을 그대로 POST sources?kind=RESUME 본문으로, 이름은 NFC 로 X-File-Name)
  src/*/fixtures/parity/ TS 소스와 같은 요청·답을 하는지 Rust 가 재생하는 픽스처. `TZ=Asia/Seoul bun scripts/parity/sources.ts` 가 다시 써요
  src/testing.rs        테스트용 가짜 Store
  tests/native.rs       purchases·push·clipboard 를 Rust 에서 불러 런타임이 받아 주는지, 인자가 플랫폼까지 가는지 (tests/fixtures/native)
  api/client.ts         base URL, Authorization, JSON, 에러 변환, 401 갱신 후 재시도
  api/envelope.ts       `{data}` 봉투 풀기(unwrap)
  api/contract/         push-fe 계약 타입 복사본 (직접 고치지 않음)
  auth/                 세션 저장, 단일 비행 갱신, refresh 요청
  stream/exact-stream.ts  exactStream 이벤트 → open/data/close 신호
  stream/chat-stream.ts   신호 → domain/chat 액션 (chatActionOf)
  chat-session.ts       봇마다 채팅 상태: 대화 기록, 송신·따라가기·이어받기 스트림, 중지, 지우기 (docs/screens/chat.md)
  upload/               고른 파일을 POST sources 로: multipart 직접 조립, 4 MiB 넘으면 exactBodyFrom (채팅 첨부, 자료함 서류 올리기)
  purchases.ts          앱 내 구매: 스토어 거래를 billing/iap/verify 로 검증하고 끝내기, web 용 가짜 스토어
  exact-store.ts        @exact/purchases 를 purchases.ts 의 StorePort 로
  push-devices.ts       푸시 기기 등록·해제(POST·DELETE me/devices), Expo 토큰 교환은 runtime.ts 가 넘겨요
  files.ts              파일을 exactBodyTo 로 app:/cache/share 에 받기: 아티팩트, 올린 파일, 프로필 PDF, 문서 PDF
  services.ts           데이터 계층 조립
  runtime.ts            API origin(PUSH_BOT_API_ORIGIN) 읽기, 앱 하나에 서비스 하나
scripts/                Exact 고정·갱신, 계약·토큰 동기화, 전환 도구(cutover.ts, docs/rust-cutover.md). `.xtask/`(Rust): `bun run xtask ts-zero`가 남은 TS 수를 세고 `bun run xtask lint`가 배경 레이어 아래로 늦게 붙는 자식(docs/exact-issues)과 화면 테스트 settle을 검사해요
  parity/               fo-mobile 과 디자인 일치 판정: 코드 값 비교 + 시뮬레이터에서 보이는지 점검 (docs/screens/parity).
                        sources.ts 는 TS 데이터 소스를 가짜 push-be 로 돌려 data/src/<기능>/fixtures/parity 를 써요(TS 를 지울 때 같이 지워요)
tests/fakes.ts          단위 테스트용 가짜 저장소·서버
```

### 화면 하나를 추가하는 법

화면 폴더는 기능별로 나눠 두었어요. 병렬로 일하는 worker는 자기 폴더만 고치면 서로 부딪히지 않아요.

| 폴더 | 담당 |
|---|---|
| `screens/auth` | 전화번호 로그인, 약관 동의, 입장 대기 |
| `screens/bots` | Bot 홈, 새 Bot, Bot 프로필 |
| `screens/chat` | 채팅. `chat-sources.ts` 의 `createChatSources` 가 소스를 만들고(서비스·시계·클립보드·업로드·스트림 fetch 를 받아요), `sources.ts` 는 앱의 것을 넣어 조립만 해요 |
| `screens/materials` | 자료함, 서류 보기 |
| `screens/applications` | 지원함 |
| `screens/me` | 나, 설정, 플랜 |

기능 폴더마다 자기 라우트·소스·테스트를 등록하는 파일이 있어요. 루트 파일(`app.contract`, `app.ts`, `app.test.contract`)은 그 목록을 모으기만 해서, 화면을 더해도 루트의 같은 줄을 두 worker가 고치지 않아요.

1. `screens/<기능>/<화면>.contract` 에 컴포넌트를 하나 만들어요. 파일 이름은 kebab-case, 컴포넌트 이름은 PascalCase예요.
2. `screens/<기능>/stack.contract` 의 `<기능>Screens` 에서 `if route == "<라우트>"` 로 그 화면을 그려요. 새 라우트면 같은 파일의 `owns<기능>` 목록에도 넣어요.
3. 라우트가 아직 없으면 `app.contract` 의 `routes nav` 에서 자기 기능 탭 아래에 한 줄 더해요. 라우트(`chat`, `botProfile`, `newBot`, `companies`, `notifications`, `material`, `profileSection`, `plan`, `usage`, `memory`, `settings`)는 이미 있어요. 매개변수 이름은 `botId`, `kind`, `id`, `section` 만 루트가 넘겨요. 다른 매개변수가 필요하면 루트를 고치기 전에 먼저 알려 주세요.
4. 서버 데이터가 필요하면 `data/api/<기능>.ts` 에 요청 함수를, 순수 로직은 `domain/<기능>.ts` (파일이 여럿이면 `domain/<기능>/` 폴더와 `index.ts`)에 두고 같은 이름의 `*.test.ts` 로 테스트해요. Contract가 부를 소스는 `screens/<기능>/sources.ts` 의 객체에 더해요. 소스는 `servicesFor(store)` 로 데이터 함수를 부르기만 해요. `app.ts` 는 고치지 않아요. 단, 쓰기를 답보다 먼저 보여 주려면 `screens/<기능>/sources.ts` 가 `<기능>Overlay` 를 내보내고 `app.ts` 의 `overlay` 가 그것을 이어요(Exact 는 `app.ts` 의 `overlay` 만 읽어요). 기능이 둘 이상 overlay 를 가지면 `app.ts` 에서 source 별로 나눠 불러요.
5. 화면 테스트는 `screens/<기능>/<기능>.test.contract` (또는 같은 폴더의 다른 `*.test.contract`)에 쓰고 `bun run test:web` 으로 돌려요. 한 파일만 돌릴 때는 `bun run xtask exact test web screens/<기능>/<파일>.test.contract` 예요. `app.test.contract` 는 게이트와 탭 전환만 다뤄요. 화면 테스트 파일은 첫 줄에 `fail fetch "https://push-be-staging.youngjoon568.workers.dev/api/v1/"` 를 두어요. `answer fetch` 로 답하지 않은 요청이 실제 네트워크로 나가 부하에 따라 늦게 답하거나 `unarranged` 로 흔들리지 않게, 답이 없는 요청은 늘 같은 거절로 끝나요(`answer fetch` 로 답한 요청은 그대로 답을 받아요). 응답이 아직 오지 않은 상태(로딩)를 보려면 `answer fetch … after 5000` 으로 늦게 오는 답을 줘요. 시트·메뉴·알림·라우트를 여는 탭(`*-more`, `menu-*`, `contextmenu` 롱프레스 등) 바로 뒤에 `clock settle`(또는 `clock +300` 이상) 없이 다음 `tap`·`type` 을 두면 부하에서 '화면 밖'·'전환 중'으로 흔들려요. `clock data` 는 답만 넣고 움직임을 끝내지 않아요. `bun run check` 의 `bun run xtask lint` 가 이 실수를 막아요(열기 탭 목록은 `.xtask/src/lint/settle.rs` 의 `OPENER_*`).
6. fo-mobile의 같은 화면과 나란히 비교한 스크린샷을 PR에 남겨요. 같은 상태(데이터, 라이트·다크)로 두 앱을 찍어 왼쪽에 fo-mobile, 오른쪽에 push-bot을 놓고, 다르게 그린 곳이 있으면 이유를 적어요.

로그인이 필요한 화면을 테스트할 때는 `answer source access with {"kind": "admitted", "step": "", "inviteFailed": false}` 로 입장 상태를 정해요(세 필드가 모두 필요해요).

### 공용 라우트: 지원용 프로필 시트

`docToProfile` (`/docs/:id/to-profile`, `screens/materials/doc-to-profile-sheet.contract`)는 서류 보기와 채팅 A2UI 카드의 `convert` 동작이 함께 써요(fo-mobile `docToProfilePath`). `:id` 는 서류(올린 파일) id예요. 만들기에 성공하면 시트를 닫고 `/materials/view/document/<새 문서 id>` 를 열어요. 다른 탭(채팅)에서는 `open(nav, "/docs/<id>/to-profile")` 으로 열어요. 자료함 탭이 선언한 라우트라 `open` 은 그 탭에서 시트를 열어요. 채팅 PR이 `convert` 를 이어 붙일 때 이 라우트를 쓰면 돼요.

## 스타일 규칙

push-bot은 Push 앱(fo-mobile) 안의 Bot을 바깥 앱으로 옮긴 것이에요. 하단 탭(Bot · 자료함 · 지원함 · 나)만 다르고, 화면, 색, 글꼴, 간격, 말풍선, 글라스, 마스코트, 아이콘, 애니메이션은 fo-mobile과 같게 맞춰요. 새 화면을 만들 때는 fo-mobile(`push-fe/apps/fo-mobile`, 읽기만 해요)에서 같은 화면을 열어 같은 토큰과 같은 구성으로 옮기고, 화면 추가 6단계대로 나란히 비교한 스크린샷을 PR에 남겨요.

- 색은 `app.forma` 의 `push.<이름>` 토큰만 써요. 이름은 push-fe `@push/design-system` 의 `colors` 와 fo-mobile `src/theme/tokens.ts` 의 이름 그대로예요(`push.t1`, `push.acSoft`, `push.bubbleFill`). 예: `color="push.t1" background-color="push.bg"`. 강조색 `AccentColor` 는 Push 보라색이에요. 하단 탭은 fo-mobile `tabColor` 규칙대로 선택한 탭이 `push.acText`(#4A3BDF / #A69CFF), 나머지가 `push.t1` 이에요.
- 글자는 `theme/tokens.contract` 의 스타일을 `use h1 from "../../theme/tokens.contract"` 로 가져와 `class=h1` 로 써요. 이름은 디자인 시스템 `typography` 와 같아요(`h1`, `h2`, `h3`, `b1`, `b2`, `c1`, `c2`, `button`, `tab`, `segLabel`, `mono`).
- 글꼴은 Noto Sans KR이에요. 루트 `main` 에 걸려 있어서 따로 적지 않아도 돼요. 굵기 400·500·600·700·800 파일이 들어 있어요.
- 큰 글씨 모드(fo-mobile `largeType`)는 같은 파일의 `h1Large` … `c2Large` 스타일이에요.
- 모서리는 같은 파일의 `radiusCard`, `radiusSm`, `radiusPill` 같은 스타일을 써요.
- 간격은 `push.sp1` … `push.sp6`(4, 8, 12, 16, 20, 24px) 토큰을 써요. 예: `padding="push.sp4" gap="push.sp2"`.
- 그림자는 `push.shadow.<이름>` 토큰이에요(`pop`, `glass`, `icon`, `panel`, `toast`, `paperRing`, `paperLifted`, `cssSegment` …). 예: `box-shadow="push.shadow.glass"`. 라이트·다크에서 모양이 다른 `popWeb` 만 `popWebLight`·`popWebDark` 둘로 나뉘어 있어요.
- 그 밖의 고정 색: `push.tile.<이름>`, `push.glow.<이름>`, `push.photo.<이름>`, `push.scrimPill`, `push.iosSheetButtonFill`.
- 색이나 크기 숫자를 화면에 직접 쓰지 마세요. 필요한 토큰이 없으면 push-fe 디자인 시스템에 먼저 추가하고 아래 명령으로 다시 생성해요.

```sh
PUSH_FE=<push-fe 경로> bun run xtask sync tokens           # 차이만 확인
PUSH_FE=<push-fe 경로> bun run xtask sync tokens --write   # app.forma, theme/tokens.contract 다시 생성
```

글꼴 파일은 fo-mobile `assets/fonts` 에서 그대로 복사했어요. fo-mobile 글꼴이 바뀌면 같은 파일로 바꿔 주세요.

생성 파일 머리에 원본 push-fe 커밋과 fo-mobile 서브모듈 커밋이 적혀 있어요. 직접 고치지 마세요.

## 데이터 계층

- `data/api/client.ts`: 저장된 access 토큰을 `Authorization: Bearer` 로 붙이고 JSON으로 주고받아요.
- 응답 봉투: push-be 는 `{data: …}` 로 답해요. `api.get` · `post` · `patch` · `put` · `delete` 는 push-fe `unwrap` 처럼 `data` 만 돌려줘요. 204 는 `undefined` 예요(`delete` 는 `Promise<void>`, 본문 없는 `post`·`put` 은 타입 인자 없이 `Promise<void>`). `data` 가 없으면 `INVALID_RESPONSE` 에러예요. 목록처럼 `data` 옆에 `page`·`limit` 이 오는 응답만 `api.envelope<{data; page}>('GET', path)` 로 봉투째 받아요. 이때 204 는 `INVALID_RESPONSE` 예요. 서버 에러 `{error: {code, message, details}}` 는 `DomainError` 로 바뀌고, `failure.kind` 는 상태 코드로 정해요(401 → `unauthorized`, 409 → `conflict`, 네트워크 → `network`).
- 401을 받으면 refresh를 한 번 하고 같은 요청을 한 번 더 보내요. 동시에 401을 받은 요청이 여러 개여도 `POST auth/refresh` 는 1번만 나가요(단일 비행). refresh가 401·400으로 거절되면 세션을 지워 로그인 전 상태로 돌아가요. 네트워크 오류이거나 refresh 응답 형식이 틀리면(`INVALID_RESPONSE`) 세션을 남겨 두고 도메인 에러로 알려요.
- 세션은 `secret.keep session` 한 키에 `{accessToken, refreshToken, accessExpiresAt}` JSON으로 저장해요. iOS에서는 Keychain이에요. web 호스트에서는 localStorage라 보안 저장소가 아니에요.
- 스트림을 열기 전에는 `api.freshToken()` 으로 만료 60초 전이면 먼저 갱신해요. `exactStream` 매퍼 안에서는 `fetch` 가 금지라서예요.

### 세션이 바뀔 때 (로그인, 로그아웃, refresh 거절)

세션이 바뀌는 길은 하나예요.

- 루트 `PushBot` 의 `sessionChanged` 액션이 `access` 를 다시 읽어요. 루트는 이 액션을 모든 `<기능>Screens` 와 `SignedOutScreen`·`WaitingScreen` 에 `sessionChanged` prop 으로 넘겨요.
- 로그인·로그아웃·탈퇴처럼 세션을 바꾸는 mutation 은 `then` 에서 이 prop 을 불러요.

  ```contract
  mutation verified as shape Verified then afterVerify
  action afterVerify
    sessionChanged()
  ```

- refresh 가 거절돼 데이터 계층이 세션을 지운 경우는 화면이 모를 수 있어요. 그래서 루트가 로그인한 동안 5초마다 `access` 를 다시 읽어요(키체인만 읽고 네트워크는 쓰지 않아요).
- `access` 가 `admitted` 가 아니게 되면 탭 화면 전체가 내려가서 화면 상태와 리소스가 모두 사라지고, 내비게이션은 `/` 로 돌아가요. 다시 입장하면 모든 화면이 새로 만들어져 처음부터 다시 읽어요.
- 데이터 계층에 사용자별 캐시를 둔다면 `servicesFor(store).sessions.onSignInOrOut(() => cache.clear())` 로 비워요. 이 알림은 로그인(세션 없음 → 있음)과 로그아웃(있음 → 없음)에만 오고, 토큰 refresh 에는 오지 않아요.

### 로그인과 입장 (`screens/auth`)

루트 `access` 가 `{kind, step, inviteFailed}` 를 돌려줘요(`data/entry.ts`). 화면은 `sessionChanged` 로만 다시 읽혀요.

| 상황 | `access` | 화면 |
|---|---|---|
| 세션 없음 | `signedOut`, step `phone` | 시작 → 번호 입력 → 인증번호 |
| 세션은 있고 약관 동의가 없거나 옛 버전 | `signedOut`, step `terms` | 약관 동의, 약관 상세, 뒤로 가면 로그아웃 |
| 입장 전, 자리 없음 | `waiting` | 입장 대기 |
| 읽기 실패 | (이전 값) | 오류와 다시 시도 |
| 입장 완료 | `admitted` | 탭 |

- `GET me/consents` 로 약관을, `GET me/bot-access` 로 입장을 봐요. 상태가 `NONE` 이면 `POST me/bot-access` 로 신청해요(push-be #490). 입장한 사람은 세션이 바뀔 때까지 다시 묻지 않아서, 5초 감시가 네트워크를 쓰지 않아요.
- 모든 요청에 `X-Client-App: push-bot` 헤더가 붙어요.
- `.../stream` 이 아닌 모든 POST 에는 `data/api/client.ts` 가 새 UUID 를 `Idempotency-Key` 로 붙여요. 없으면 push-be 가 400 으로 거절해요. 401 뒤 토큰을 갱신하고 다시 보낼 때는 같은 키를 써요. 메시지 보내기(`POST bots/:id/messages/stream`)에도 보낼 때마다 새 키를 붙여요. 서버는 키 하나에 작업 하나만 넣어서, 전송 계층이 같은 요청을 그대로 다시 보낸 경우만 막아요. 앱은 같은 키로 다시 보내지 않아서, 사람이 다시 보내면 새 실행이 생겨요.
- Bot 카드가 오는 요청(대화 기록, 두 스트림)에는 `A2UI-Version: 1.0` 을 붙여요. fo-mobile iOS 와 같아요. 헤더가 없으면 서버는 v0.9.1 로 보내요.
- `pushbot://invite/<code>` 로 열면 코드를 `secret.keep invite` 에 저장하고, 다음 `access` 읽기에서 신청보다 먼저 `POST me/bot-access/redeem` 을 해요. 쓸 수 없는 코드는 버리고 대기 화면에 알려요.
- 약관 본문은 `components/terms/documents.json` 에 들어 있어요(`PUSH_FE=<경로> bun run xtask sync legal --write`). 어느 화면에서든 `TermsDocument(kind=…, canAgree=…, close=…, agree=…)`(`canAgree` 가 참이면 본문 위에 떠서 위로 흐려지는 `동의하기` 막대가 있고 `agree` 를 불러요. 본문은 `data/src/domain/terms` 가 조·문단·목록·표로 나누고, 한글 단어 가운데서 줄이 바뀌지 않게 `data/src/domain/text.rs` 가 글자 사이에 U+2060 을 넣어요(TS 화면 소스는 아직 `domain/text.ts` 의 같은 규칙을 써요). 화면에 적은 긴 문장은 `components/text.contract` 의 `keepWords` 로 같은 일을 해요) 로 열어요. 마스코트는 `components/mascot.contract` 예요.

### 앱 내 구매 (`screens/me/billing.contract`)

fo-mobile `features/billing` 과 같은 흐름이에요. 상품은 push-bot 전용(`push.bot.pro.monthly`, `push.bot.ultra.monthly`, `push.bot.credits.topup`, `domain/billing.ts` 의 `PRODUCTS`)이고, push-be #489 가 번들 `app.push.bot` 의 거래로 검증해요.

1. 버튼마다 `MeCheckout` 이 감싸요(플랜 카드, ULTRA로 업그레이드, 크레딧 구매, 사용량의 크레딧 구매, 설정의 구매 복원). `paymentsEnabled: false` 면 누를 때 결제 시트 대신 "지금은 결제할 수 없어요."를 띄워요.
2. iOS 는 먼저 `meAccount` 로 로그인한 계정의 user id 를 읽고, `@exact/purchases` 의 `purchase(itemId, accountToken)`(복원은 `restorePurchases()`)로 App Store 시트를 열어요. user id 는 Apple 의 `appAccountToken` 으로 거래에 남아요. 읽지 못하면 시트를 열지 않고 "결제하지 못했어요."를 띄워요. 취소(`AbortError`)와 승인 대기(`pending`)는 아무것도 띄우지 않아요.
3. 그다음 `meSettle` 이 `data/purchases.ts` 의 `createSettler` 로 스토어가 넘긴 거래(`unfinishedPurchases`, 복원은 `listPurchases` 도)를 하나씩 `POST billing/iap/verify` 에 `{platform: "APP_STORE", productId, signedTransaction}` 로 보내고, 성공한 것은 `acknowledge`(구독)·`consume`(충전)으로 끝내요. 다시 해도 바뀌지 않는 거절만 끝내서 더 오지 않게 해요(`domain/billing.ts` `refusalOf`): 다른 계정의 구매(`409 CONFLICT`)와, 구독 상품의 `400 purchase is not valid`(만료·REPLACED·샌드박스) 예요. `409 ALREADY_SUBSCRIBED` 는 push-be가 이미 반영한 갱신에도 답하므로 `GET billing` 을 다시 읽어서, 같은 플랜이 이 앱(`app.push.bot`)의 App Store 구독으로 들어 있으면 조용히 끝내고 아니면 남겨요. 그 밖의 거절(5xx, `PAYMENTS_DISABLED`, 요청 필드·서명·설정 오류, 충전 상품의 `purchase is not valid`)은 끝내지 않아서 다음 실행 때 Apple 이 다시 넘겨요. 돈을 받고 권한을 못 주는 쪽으로 틀리지 않으려고 모르는 거절은 남겨요. 세션마다 한 번 탭이 열린 뒤(`screens/me/billing.contract` 의 `PurchaseRecovery` 가 자기 `meRecover` 로, fo-mobile `useRecoverPurchases`)와 플랜·사용량 화면을 열 때 다시 검증해요. 탭은 `access` 답만 기다리고 이 검증을 기다리지 않아요. `appAccountToken` 이 지금 계정이 아닌 거래(이 폰에서 먼저 로그인했던 계정이 산 것)는 보내지 않고 남겨요. 정산 도중 계정이 바뀔 수 있어서 계정은 그런 거래마다 `GET me/profile` 로 다시 읽고, 읽지 못하면 그 거래만 남겨요. push-be 는 거래를 먼저 검증한 계정에 붙이므로, 보내면 그 구매가 다음 계정 것이 돼요. 복원에서는 "다른 계정에 연결된 구독이에요."를 띄워요. 정산은 한 번에 하나만 돌고, 도는 중에 들어온 정산은 그 정산이 스토어를 다시 읽은 결과를 같이 받아요.
4. 거절 문구는 fo-mobile 과 같아요: `PAYMENTS_DISABLED` 는 결제 닫힘, `CONFLICT` 는 다른 계정, 나머지는 "결제하지 못했어요.". 다른 앱 안내는 플랜이 FREE 가 아닐 때만 보여요(만료됐는데 ACTIVE 로 남은 행). ULTRA 에서 PRO 를 사면 "다음 결제일부터 PRO로 바뀌어요."예요.
5. `GET billing` 의 `source`·`sourceBundleId` 가 다른 앱(`app.push.mobile`) 의 App Store 구독이면 플랜 구매 버튼 대신 "Push 앱에서 구독 중이에요"와 구독 관리 열기를 보여 줘요. 웹·Google Play 구독이면 링크 없이 안내만 해요. 크레딧 구매는 그대로 둬요.

web 호스트에는 스토어가 없어서(`purchasesStatus().store` 가 `none`) `createFakeStore` 가 대신해요. 가짜 스토어는 데이터 코드가 읽은 상태가 `none` 일 때만 써요. 상태를 읽지 못하면 결제 실패예요. 사면 바로 `fake.<itemId>.<n>` 서명의 거래를 큐에 넣고, 나머지 흐름(`meSettle`, verify, 화면 갱신)은 iOS 와 같아요. 화면 테스트는 `screens/me/purchase.test.contract` 이고 push-be 응답은 `answer fetch` 로 줘요. 가짜 서명은 실제 push-be 가 400 으로 거절해요.

### 푸시 알림 (`components/push`, `data/push-devices.ts`)

fo-mobile `features/notifications` 와 같은 흐름이에요. iOS 에서만 동작하고, web 호스트에서는 `@exact/push` 가 아무것도 주지 않아요.

| 언제 | 하는 일 |
|---|---|
| 입장한 동안 | 루트의 `PushDevice` 가 `pushSubscription()` 을 읽어요. APNs 토큰이 있으면 `pushRegister` 가 `@exact/push/expo` 로 Expo 토큰으로 바꾸고 `POST me/devices {token, platform, app: "push-bot"}` 를 보내요(push-be #488). 토큰은 `secret.keep push-token` 에 두고, 토큰이 바뀌면 옛 행을 지우고 다시 등록해요 |
| 첫 Bot 메시지를 보냈을 때, 설정에서 알림 스위치를 켰을 때 | 권한이 아직 정해지지 않았으면(`prompt`) `subscribePush()` 로 시스템 권한 창을 띄워요. fo-mobile 의 `onBotSend` 와 같은 시점이에요. 권한 창 문구는 iOS 가 정해요. 답하면 권한을 다시 읽어서, 거절하면 설정의 "알림 설정" 줄이 바로 보이고 다시 묻지 않아요 |
| 설정에서 권한이 꺼져 있을 때 | 알림 묶음 끝에 "알림 설정" 줄이 생기고, 누르면 `app-settings:` 를 열어요 |
| 로그아웃(설정, 약관 화면 뒤로) | 두 곳 모두 `entry.signOut` 하나를 불러요. 진행 중인 등록과 토큰 refresh 가 있으면 끝나길 기다리고(각각 최대 5초. Expo 토큰 교환에는 자체 제한 시간이 없어서 등록을 끝까지 기다리지 않아요. 교환 중이던 등록은 기기 행을 올리지 않고, 기기 `POST` 가 나간 뒤라면 로그아웃이 그 토큰을 지우고 `auth/logout` 에 넘겨요. 어느 쪽도 토큰을 남기지 않아요. refresh 는 기다린 뒤로 새로 시작하지 않아서, 읽은 refresh token 이 마지막이에요. 낡은 토큰으로 로그아웃하면 회전된 새 세션이 고아로 남고, 늦은 교환은 revokeAll 로 안전하게 실패해요), `DELETE me/devices/:token` 을 먼저 보내고, `POST auth/logout` 에 `app: "push-bot"` 과 `pushToken` 을 같이 보내요. `DELETE` 가 실패해도 `auth/logout` 이 그 토큰 행을 지워요. push-be 는 `app` 이 없는 로그아웃을 Push 앱 것으로 읽어서 `app` 은 항상 보내요. 푸시 토큰이 없는 로그아웃은 기기 행을 하나도 지우지 않아요(push-be #498). 다른 기기의 알림은 그대로 가요. 그 뒤 세션, 저장한 초대 코드, 푸시 토큰, 공유하려고 받은 파일(`app:/cache/share`)을 지워요. 탈퇴 뒤에는 `entry.accountDeleted` 가 같은 것을 지워요 |
| 알림을 눌렀을 때 | push-be 가 `data.navigate` 에 `/notification/<kind>/<id>` 를 넣어요. 앱이 떠 있으면 루트 `navigate` 이벤트로, 꺼져 있으면 `notificationOpen` 라우트로 시작해서 `openLink` 를 거쳐요. 갈 곳은 `domain/routing.ts` 표가 정해요: `bot` 은 그 채팅, `conversation` 은 Bot 홈, `posting` 은 알림 목록(앱에 공고 화면이 없어요), 나머지(`offer`·`post`·`calendar`·`activity`, Push 앱 전용 화면)는 Bot 홈. 로그인 전에 눌렀으면 입장한 뒤에 열어요 |

빌드 환경 변수(시크릿 아니에요):

- `PUSH_BOT_EAS_PROJECT_ID`: Expo 가 이 앱의 푸시를 보낼 EAS 프로젝트 id. 그 프로젝트에 `app.push.bot` 의 APNs 키를 `eas credentials` 로 넣어 둬야 해요. 비어 있으면 토큰 교환이 실패해서 기기를 등록하지 않아요.
- `APNS_SANDBOX=1`: 시뮬레이터나 development 프로필로 서명한 빌드. TestFlight·App Store 빌드는 비워 둬요. 틀리면 APNs 가 `BadDeviceToken` 으로 거절해요.

### SSE

SSE 프레임 해석과 이어받기 정책의 정본은 `domain/chat` 이에요. `sse.ts` 의 `parseData` 가 프레임 하나를 검증하고, `reducer.ts` 의 `reduce(state, action)` 가 상태를 바꾸고, `resume.ts` 가 끊겼을 때 할 일을 정해요. 데이터 계층에는 해석도 정책도 두지 않아요.

`data/stream/exact-stream.ts` 의 `signalOf` 는 `exactStream` 이벤트를 신호로만 바꿔요. `data/stream/chat-stream.ts` 의 `chatActionOf` 가 그 신호를 `reduce` 에 넣을 액션으로 바꿔요.

| exactStream 이벤트 | 신호 |
|---|---|
| `open` | `{type: 'open'}` |
| 메시지 | `{type: 'data', data}` (문자열 그대로, 해석은 `domain/chat` 의 `parseData`) |
| `error` `Network`·`Timeout`·`Aborted` | `{type: 'close', reason: {kind: 'ended'}}` |
| `error` `Response` 204 | `{kind: 'idle'}` |
| `error` `Response` 401 | `{kind: 'unauthorized'}` |
| `error` `Response` 그 밖, `Refused` | `{kind: 'rejected', error: {code, message}}` |

`reason` 은 `domain/chat` 의 `CloseReason` 타입 그대로예요.

스트림을 여닫는 액션은 여섯 가지예요.

| 액션 | 언제 보내요 |
|---|---|
| `send` | 메시지를 `POST messages/stream` 으로 보낼 때 |
| `resent` | 프레임 전 401로 거절된 메시지를 세션을 갱신한 뒤 같은 `Idempotency-Key` 로 다시 보낼 때 |
| `follow` | `GET stream?after=` 를 열 때. 채팅을 열어 실행 중인 걸 따라갈 때와 이어받기 다시 연결할 때 둘 다예요. 동의 뒤 보류한 메시지를 다시 보낼 때는 `send: true` 로 열어 그 POST도 401 재전송을 받아요 |
| `frame` | `parseData` 가 돌려준 프레임마다 |
| `closed` | 스트림이 닫힐 때(`chatActionOf` 가 만들어 줘요) |
| `stopped` | 중지 요청(`POST stream/cancel`)이 성공했을 때 |

`closed` 뒤에는 `state.link` 를 보고 다음 일을 해요.

- `resend`: 보낸 메시지가 프레임 하나 오기 전에 401을 받았어요. 서버는 인증 전에 거절해 아무것도 실행하지 않았으니, 세션을 갱신하고 같은 본문과 같은 `Idempotency-Key` 로 한 번만 다시 보내요(`resent`). 갱신하는 사이에 중지·대화 지우기·로그아웃이 있었으면 보내지 않아요. 다시 보낸 것도 401이면 `closed` 로 끝나요.
- `resume`: `delayMs` 만큼 기다리고, `refresh` 면 세션을 갱신한 뒤 `follow` 로 `after=seq` 를 다시 열어요. 메시지를 다시 보내지 않아요. 간격은 1·2·4초, 최대 3회이고 401도 횟수에 들어가요(401은 기다리지 않아요). 다시 연 연결에서 새 프레임이 오면 횟수를 0부터 다시 세요.
- `reload`: 이어받기가 204(실행 없음)를 받았어요. 끊긴 사이에 실행이 끝났으니 대화 기록 최신 페이지를 다시 읽어 상태를 맞춰요.
- `closed`: 할 일이 없어요. 실패했으면 `items` 끝에 `error` 항목이 있어요.

### 서버 계약 타입

`data/api/contract/` 는 push-fe `packages/api-client/src` 의 Bot 계약 타입 복사본이에요(`bot-contract.ts`, `a2ui.ts`, `types.ts` 의 필요한 타입만). 파일 머리에 원본 커밋이 있어요.

```sh
# 복사 스크립트(sync-contract)는 없어요. TS를 Rust로 옮기는 중이라 push-fe 와 맞출 때 직접 복사해요
```

`PUSH_FE_REF` 로 비교할 브랜치를 바꿀 수 있어요(기본 `origin/develop`). push-fe는 비공개 저장소라 CI에서는 돌리지 않아요. 서버 계약이 바뀌는 PR을 낼 때 로컬에서 돌려 주세요.

## Exact 고정 커밋

`exact.mjs` 의 `commit` 이 고정 커밋이에요. 지금은 `db0da02c7ebfe55fa6b6e2606b23f9a7aceff863`(2026-12-02)이에요.

고른 이유:
- 스파이크 커밋 `09713ab` 이후 179개 커밋 뒤의 최신 커밋이고, expo/exact CI의 linux·macos 테스트가 둘 다 통과했어요.
- 이 커밋에서 이 저장소의 web 테스트와 `contract build` 가 오류 없이 통과했어요.
- `09713ab` 에서 확인한 SSE·`secret.keep` 동작은 이 커밋에서 다시 확인하지 않았어요. M0(iOS 검증)에서 이 커밋으로 확인해요.

갱신은 2주에 한 번, 갱신만 담은 PR로 해요.

```sh
bun run xtask bump             # origin/main 최신으로
bun run xtask bump <commit>    # 특정 커밋으로
```

`bump` 는 새 커밋 디렉터리를 따로 만들고 이 worktree만 그쪽으로 링크해요. 그다음 `bun exact.mjs update` 와 `contract migrate` 를 실행하고, `exact.mjs` 가 새 커밋을 고정했는지 확인해요. `bun run test:web` 과 `bun run check` 가 통과해야 머지해요. 막히면 `exact.mjs` 를 이전 커밋으로 되돌려요.

## 테스트와 CI

| 무엇 | 어디서 | 명령 |
|---|---|---|
| 도메인·데이터·스크립트 단위 테스트 | 로컬, CI | `bun test` |
| Rust data crate 포맷·단위·런타임 테스트 | 로컬, CI(`check` job) | `bun run test:rust` |
| 타입 검사 (`app.ts`, `screens/*/sources.ts`, `domain`, `data`, `scripts`, `tests`). `app.contract.d.ts` 가 없으면 만드는 법을 알리고 멈춰요 | 로컬, CI | `bun run typecheck` |
| `app.contract.d.ts` 만들기. `check` 와 CI 가 tsc 앞에서 먼저 실행해요 | 로컬, CI | `bun run types` |
| 만든 `app.contract.d.ts` 가 Contract 와 맞는지 | 로컬, CI(`web` job) | `bun run types:check` |
| 린트·포맷 (Biome) | 로컬, CI | `bun run lint` |
| 남은 TS·JS 파일 수(보고만. 3c-6에서 `--strict`로 0이 아니면 실패) | 로컬, CI | `bun run xtask ts-zero [--list]` |
| 전환(3c-6)의 자동 부분 미리보기 | 로컬 | `bun scripts/cutover.ts` (`--write`는 3c-6에서만) |
| 시크릿 검사 (gitleaks) | CI | `.github/workflows/ci.yml` |
| 브랜치·PR 제목 형식 | CI | `.github/workflows/ci.yml` |
| Contract 컴파일, `app.ts` 타입 검사 | 로컬 | `bun exact.mjs contract build app.contract --json --errors-only` |
| 화면 테스트 (`*.test.contract`, `components/*/*.test.contract` 포함) | 로컬, CI(`web` job) | `bun run test:web` |
| A2UI 레벨·픽스처 테스트 생성 파일이 최신인지 | 로컬, CI | `bun run test:rust` (`bun run xtask a2ui-gen --write` 로 다시 만들어요) |

CI에 넣지 않은 것과 이유:
- iOS 빌드는 macOS 러너와 iOS 27.1 SDK(Xcode 27.1 이상)가 필요해요. 지금 GitHub macOS 러너에는 그 SDK가 없어요. 이 맥에는 Xcode 27.2가 있지만 라이선스 동의 전이라 `xcodebuild`·`xcrun` 이 거부돼요. 동의 후 `bun exact.mjs verify ios` 로 확인해요.

### iPhone 빌드 (Exact Build + AppDrop)

로컬 Xcode 없이 iPhone용 IPA를 받는 길은 Exact Build(실험 기능)예요. 앱 소스를 `https://exact.appdrop.app` 에 올려 서명 없는 IPA로 빌드하고, AppDrop 링크로 올려요. 링크를 연 사람의 Apple ID로 서명돼서 설치돼요.

```sh
EXACT_EXPERIMENTAL=1 EXACT_BUILD=1 bun exact.mjs share --json
# 처음이면 Expo 로그인 주소를 알려 줘요. 열어서 승인한 뒤, 화면에 보이는 숫자로:
EXACT_EXPERIMENTAL=1 EXACT_BUILD=1 bun exact.mjs share --login <숫자> --json
```

- 이 맥에는 `/Applications/Xcode.app` 이 있어서 `EXACT_BUILD=1` 이 없으면 로컬 빌드를 시도해요.
- 토큰은 `~/.exact-build-token` 에 저장돼요. 커밋하지 마세요.
- 올리는 파일은 `.gitignore` 와 상관없이 앱 폴더 전체예요(`node_modules`, `.exact`, `.git`, `target`, `dist` 만 빼요). `.env.local` 같은 파일에 시크릿이 있으면 공유 전에 치워요.
- `app.json` 의 `deploy.store.ios` 가 `"0"` 이라 OTA 업데이트를 받지 않는 빌드예요. OTA를 쓰려면 `deploy.signing.keys` 에 검증 키를 적어요.
- 화면 테스트와 `types:check` 는 `web` job(ubuntu-latest)이 돌려요. Exact 체크아웃·cargo target·Playwright Chromium은 `exact.mjs` 해시가 키인 캐시에 저장해서, 캐시가 있으면 약 9분, 없으면 약 15분 걸려요. 실패하면 `web-logs` artifact에 `types-check.log`·`test-web.log` 가 올라가요. 로컬에서는 맥이 달아오르니 바꾼 화면 파일만 `bun run xtask exact test web <파일>` 로 돌려도 돼요.

### 로컬 스모크 (실제 push-be 대상 계약 확인)

단위 테스트는 가짜 fetch로 돌아서, push-be가 실제로 받는 요청과 다른 요청을 보내도 통과해요. `scripts/smoke/smoke-local.ts` 는 push-bot의 실제 데이터 계층 함수(`createServices`, `data/api/*`, 피드)를 진짜 fetch로 불러요. 로그인 → 약관 → 입장 → Bot 목록·만들기·수정·예약·삭제 → 대화 기록 → 메시지 송신 SSE → 자료함 → 지원함 → 나(프로필, 기억, 설정, 결제, 초대) → 푸시 기기 등록·해제 → 로그아웃(기기 해제와 `pushToken`) 순서예요. Expo 토큰 교환만 가짜 값으로 바꿔요. 결제는 샌드박스 거래가 없어서 `GET billing` 의 `sourceBundleId`·`paymentsEnabled` 와 `POST billing/iap/verify` 의 거절(서명 없는 거래, 모르는 상품) 계약까지 확인해요. `push-be-local.ts` 가 wrangler 의 상품·번들 값과 `PAYMENTS_ENABLED=1` 을 넣어요. 실패한 단계마다 엔드포인트, 보낸 것, 받은 것, 요청을 만든 push-bot `파일:줄` 을 적고, 하나라도 실패하면 종료 코드 1이에요.

채팅 스트림은 앱에서 Exact `fetch` 매퍼로 읽어요. 스모크는 같은 요청(`sendRequest`, `followRequest`)을 일반 fetch로 보내고, 프레임은 `domain/chat` 의 `parseData` 로 읽어요. LLM 키가 없으면 실행이 대기 상태로 남을 수 있어서, 프레임을 하나 이상 받으면 통과로 봐요(`SMOKE_STREAM_MS`, 기본 15초).

`scripts/smoke/push-be-local.ts` 는 push-be의 게이트웨이와 코어를 한 포트(8787)에 띄워요. 쿼리는 모두 로컬 Postgres에서 실제로 실행돼요. 바꾼 것은 둘뿐이에요. 문자 발송기는 코드를 기록만 하고(`GET /__smoke/sms?phone=` 으로 읽어요), 게이트웨이가 https로 요구하는 AI 주소는 로컬 uvicorn으로 돌려요. 빈 DB에는 Bot을 만들 공고가 없어서, 시작할 때 공고 하나를 넣어요.

준비물은 Postgres 18과 pgvector(`brew install postgresql@18 pgvector`), uv, push-be 체크아웃이에요. push-bot 전용 API가 아직 push-be `develop` 에 없으면, 그 PR 브랜치를 로컬 worktree에서 합쳐서 써요. push-be에는 push하지 않아요.

```sh
# 1. push-be: 합친 worktree, 의존성, DB
cd <push-be>
git worktree add --detach ../push-be-smoke origin/develop && cd ../push-be-smoke
git merge origin/<push-bot 전용 PR 브랜치> ...        # develop 에 이미 있으면 건너뛰어요
npm ci
initdb -D .pgdata -U push --auth=trust -E UTF8 --locale=C     # postgresql@18 의 initdb
pg_ctl -D .pgdata -o "-p 5488 -k /tmp" -l .pg.log start
createdb -h 127.0.0.1 -p 5488 -U push push && psql -h 127.0.0.1 -p 5488 -U push push -c 'create extension vector'
cd services/ai && uv sync --locked --extra migrate --extra local --extra test --python 3.12
DATABASE_URL=postgres://push@127.0.0.1:5488/push DB_DRIVER=asyncpg uv run --no-sync python scripts/migrate.py

# 2. push-be AI(대화 기록, 실행). 다른 터미널에서
APP_ENV=development DATABASE_URL='postgres://push@127.0.0.1:5488/push?sslmode=disable' DB_DRIVER=asyncpg PG_TRANSPORT=tcp \
  QUEUE_BACKEND=postgres BLOB_STORE=db CHECKPOINTER=memory AI_SHARED_SECRET=local-smoke-secret \
  INTERNAL_API_SECRET=local-smoke-internal PYTHONPATH=src uv run --no-sync uvicorn push_bot.main:app --host 127.0.0.1 --port 8080

# 3. push-be 게이트웨이와 코어. push-bot 폴더의 다른 터미널에서
PUSH_BE=<push-be-smoke 경로> bun scripts/smoke/push-be-local.ts

# 4. 스모크
bun scripts/smoke/smoke-local.ts
```

- `local-smoke-secret`, `local-smoke-internal` 은 로컬에서만 쓰는 값이에요. 실제 시크릿을 넣지 마세요.
- 번호는 실행마다 새로 만들어서(`SMOKE_PHONE` 으로 바꿀 수 있어요) 같은 DB에서 여러 번 돌려도 돼요. 새 번호는 선착순 자리로 입장해요.
- 다른 서버를 보려면 `PUSH_BOT_API_ORIGIN` 을 바꿔요. 이때 인증번호를 읽을 `/__smoke/sms` 가 없으니 로컬 서버에서만 써요.

### 디자인 일치 판정 (`scripts/parity`)

px·색·글꼴 크기·간격은 코드로만 판정하고, 캡처는 요소가 보이는지만 봐요. `bun run parity` 가 둘을 한 번에 돌려 HTML 보고서를 만들어요. 자세한 방법과 이번 결과는 `docs/screens/parity/README.md` 에 있어요.

```sh
PUSH_FE=<push-fe 체크아웃> bun run parity                     # 코드 비교만 (시뮬레이터 없이)
PUSH_FE=<push-fe> PB_SIM=<push-bot 시뮬레이터> PUSH_BOT_API_ORIGIN=http://127.0.0.1:8797 PG_URL=postgres://push@127.0.0.1:5491/push \
  bun run parity --capture --sign-in --summary docs/screens/parity/summary.svg   # 캡처 점검까지
```

## 브랜치와 커밋

- 기본 브랜치는 `develop`, 릴리스는 `main` 이에요.
- 브랜치 `feat|fix|refactor|chore|docs|test/<kebab-summary>`, 커밋과 PR 제목 `type(scope): english summary`.
- 공개 저장소예요. 토큰, 키, 인증서를 커밋하지 마세요.
- `app.contract.d.ts` 는 생성 파일이라 저장소에 없어요(.gitignore). 커밋하지 말고, 충돌도 나지 않아요. `bun run check` 가 먼저 `bun run types` 로 만들어요. `typecheck` 만 따로 돌릴 때는 `bun run types` 를 먼저 실행해요.
- 이 브랜치 전에 만든 브랜치를 rebase 할 때 `app.contract.d.ts` 가 충돌하면 `git rm --cached app.contract.d.ts` 로 추적을 빼고 `git rebase --continue` 해요.
