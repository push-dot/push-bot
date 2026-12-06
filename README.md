# Push Bot

채용 준비를 Bot과의 대화로 하는 iPhone 앱이에요.

공고마다 요구 사항이 달라 무엇부터 준비할지 판단하기 어려워요. Push Bot은 공고를 보내면 요구 사항과 준비할 점을 정리해 주고, 그 대화로 서류를 쓰고 다듬으며 지원 현황을 관리해요. 화면은 [Exact](https://github.com/expo/exact)의 `.contract`, 데이터는 Rust data crate가 답해요.

## 화면

하단 탭은 채팅(`/`), 자료함(`/materials`), 지원함(`/applications`), 프로젝트(`/projects`), 마이(`/my`) 다섯 개예요. 채팅과 시트는 탭 바 없이 전체 화면으로 열려요. 라우트는 `app.contract` 의 `routes nav` 와 `src/screens/` 아래 각 기능의 `stack.contract` 가 정해요.

### 로그인 게이트

| 화면 | 라우트 | 설명 |
|---|---|---|
| 시작 | — | Google·Apple·GitHub 로그인과 휴대폰 번호 로그인을 골라요 |
| 약관 동의 | — | 만 14세·이용약관·개인정보 수집에 동의해요. 선택 알림 동의와 약관 본문 보기가 있어요 |
| 휴대폰 번호 | — | +82 번호를 입력해 인증번호를 받아요 |
| 인증번호 | — | 문자로 받은 6자리를 확인해요. 5번 틀리면 잠기고 다시 받을 수 있어요 |
| 입장 대기 | — | 초대 승인을 기다려요. 초대 링크를 다시 확인하거나 다른 계정으로 로그인해요 |
| 연결 오류 | — | 입장 상태를 읽지 못했을 때 다시 시도해요 |

### 채팅 탭

| 화면 | 라우트 | 설명 |
|---|---|---|
| 채팅 홈 | `/` | Bot 목록·검색, Push Bot 바로가기, 새 Bot 만들기 |
| Bot 만들기 | `/new-bot` | 공고 링크나 회사로 새 Bot을 만들어요. 한도에 걸리면 플랜 업그레이드나 Bot 삭제를 안내해요 |
| Bot 만들기 동의 | `/new-bot/:postingId/:color/consent` | Bot이 내 정보를 AI로 처리하는 데 동의해요 |
| Bot 프로필 | `/bots/:botId/profile` | Bot 정보, 알림 끄기, 색·허용 사이트·회사·공고 줄, Bot 삭제 |
| Bot 색 | `/bots/:botId/color` | Bot 색을 고르고 적용해요 |
| 허용한 사이트 | `/bots/:botId/allowed` | Bot이 읽을 수 있는 사이트를 보고 허용을 해제해요 |
| 회사 | `/companies` | 대화한 회사 목록을 봐요 |

### 채팅

| 화면 | 라우트 | 설명 |
|---|---|---|
| 채팅 | `/bots/:botId` | Bot과 대화해요. 스트림으로 답이 오고, 검색·지우기·프로필 메뉴가 있어요 |
| 채팅 동의 | `/bots/:botId/consent` | Bot이 내 정보를 AI로 처리하는 데 동의해요 |
| 빠른 시작 | `/bots/:botId/quick/:qs` | 공고 링크와 조건으로 Bot에게 일을 시켜요 |
| 빠른 시작 전체 | `/bots/:botId/quick/:qs/all` | 빠른 시작 항목을 전부 펼쳐 봐요 |
| 검토 | `/bots/:botId/review` | Bot이 만들거나 바꾼 내용을 비교해 확인해요 |
| 자료 고르기 | `/bots/:botId/pick` | 보낼 자료를 고르거나 링크를 붙여 넣어요 |
| 조건 변경 | `/bots/:botId/change/:qs` | 빠른 시작 조건을 바꾸거나 링크를 넣어요 |

### 자료함 탭

| 화면 | 라우트 | 설명 |
|---|---|---|
| 자료함 | `/materials` | 자료 목록·검색, 링크 추가·서류 올리기 |
| 자료 | `/materials/:kind/:id` | 자료 상세를 보고 Bot에게 보내요 |
| 링크 추가 | `/materials/link` | 링크 주소를 자료로 저장해요 |
| Bot 고르기 | `/materials/send/:kind/:id` | 자료를 보낼 Bot을 골라요 |
| Bot 만들기 | `/materials/create-bot` | 자료로 새 Bot을 만들어요 |
| 서류 보기 | `/materials/view/:kind/:id` | 서류 미리보기, 이름 변경·내보내기·Bot 전송 |
| 서류 이름 바꾸기 | `/materials/rename/:kind/:id` | 서류 이름을 바꿔요 |
| 지원용 프로필 | `/docs/:id/to-profile` | 서류로 지원용 프로필을 만들어요 |

### 지원함·프로젝트 탭

| 화면 | 라우트 | 설명 |
|---|---|---|
| 지원함 | `/applications` | 지원한 공고와 단계를 보고 더 불러와요 |
| 프로젝트 | `/projects` | 진행 중인 프로젝트와 진행률 자리예요. 지금은 빈 상태만 보여 줘요 |

### 마이 탭

| 화면 | 라우트 | 설명 |
|---|---|---|
| 마이 | `/my` | 내 정보, 말투·실행 방식, 기억, 초대·설정으로 가는 홈 |
| 프로필 | `/my/profile/:section` | 프로필을 보고 소개·경력·기술 스택 같은 섹션을 고쳐요 |
| 플랜 | `/my/plan` | 현재 플랜, 업그레이드, 크레딧 구매, 구매 복원 |
| 사용량 | `/my/usage` | 크레딧 사용량을 보고 충전해요 |
| 기억 | `/my/memory` | Bot이 기억한 내용을 보고 지워요 |
| 설정 | `/my/settings` | 알림·프로필 공개·AI 처리·로그아웃·약관 |
| 초대 | `/my/invite` | 한 번만 쓸 수 있는 초대 링크를 만들어 공유해요 |
| 탈퇴 | `/my/delete` | 본인 확인 후 계정을 지워요. 구독 해지는 따로 안내해요 |
| 약관 | `/my/terms/:section` | 서비스 이용약관·개인정보 처리방침을 봐요 |

### 딥링크

| 화면 | 라우트 | 설명 |
|---|---|---|
| 초대 링크 | `/invite/:code` | `pushbot://invite/<code>` 로 열면 코드를 저장하고 입장을 신청해요 |
| 알림 열기 | `/notification/:kind/:id` | 알림을 눌러 Bot 채팅·홈 등 알맞은 화면으로 이동해요 |

## 기능

`src/features/` 아래 기능 모듈이에요. 기능마다 화면(`components/`), 요청(`api/`), 순수 규칙(`utils/`)을 같이 둬요.

| 기능 | 하는 일 |
|---|---|
| `a2ui` | Bot 답에 오는 A2UI 카드(문서·플랜·할 일·공고·적합도·선택 등)를 레벨별로 그려요 |
| `applications` | 지원한 공고 목록과 단계, 페이지 더 불러오기 |
| `auth` | Google·Apple·GitHub·휴대폰 로그인, 약관 동의, 입장 대기·초대, 푸시 기기 등록, 알림 이동 |
| `billing` | App Store 상품 정의, 결제 시트, 영수증 검증·정산, 구매 복원 |
| `bots` | Bot 목록·검색, 만들기, 프로필, 색·허용 사이트, 회사, AI 처리 동의 |
| `chat` | Bot 채팅, SSE 스트림 해석·이어받기, 빠른 시작·자료 고르기·검토·조건 변경 시트 |
| `files` | 서류 파일 업로드·다운로드와 경로·이름 규칙 |
| `materials` | 자료함 목록·검색, 링크·파일 추가, 서류 보기·이름 변경, Bot 전송, 지원용 프로필 |
| `my` | 마이 홈, 프로필 보기·편집, 기억, 설정, 초대, 탈퇴, 플랜·사용량 결제 화면 |
| `projects` | 프로젝트 탭의 빈 상태 화면. 데이터 계층은 아직 없어요 |
| `terms` | 약관 본문 파싱과 동의 막대 |

## 요구 사항

- Bun 1.4.2
- rustup (Exact가 고정한 Rust 툴체인을 받아요)
- macOS와 Xcode 27.1 이상 (iOS 시뮬레이터 빌드)
- git

## 시작하기

```sh
curl -fsSL https://bun.sh/install | BUN_INSTALL=~/.bun-1.4.2 bash -s bun-v1.4.2
export PATH=~/.bun-1.4.2/bin:$PATH
bun run setup
bun run test:web
bun exact.mjs web
bun run check
```

`bun install` 대신 `bun run setup`을 쓰세요. Exact 체크아웃이 없으면 설치가 멈춰요. Exact를 받는 위치는 `EXACT_HOME`, 받아 올 저장소는 `EXACT_REPO`로 바꿀 수 있어요.

iOS 시뮬레이터에서 실행하려면:

```sh
bun .exact/checkout/scripts/exact.mjs setup
bun run xtask exact ios --run
```

## 구조

```text
app.contract       라우트·탭·게이트
app.test.contract  화면 테스트
app.json           앱 매니페스트
lib.rs             소스 연결
app/               상태·흐름 실행
screens/           라우트와 화면: a2ui applications auth bots chat materials my projects shared
features/          화면·요청·규칙: a2ui applications auth billing bots chat files materials my projects terms
shared/            공용 코드
theme/             토큰
```

계층은 뷰, 소스 답, 순수 규칙, I/O로 나뉘어요.

## 테스트와 CI

| 명령 | 확인하는 것 |
|---|---|
| `bun run test:rust` | `cargo fmt --check`, `cargo test` |
| `bun run test:web` | web 호스트의 화면 테스트 |
| `bun run types` / `bun run types:check` | `app.contract.d.ts` 생성 / 일치 여부 |
| `bun run check` | types, lint, Contract 검사, TS 0줄, Rust 테스트 |

CI는 `.github/workflows/ci.yml`이 맡고, `check`, `web`, `linux`, `ios`, `secrets`, `naming` job이 있어요. 화면이나 기능이 바뀌면 `docs/current-state.md`도 함께 갱신해요.
