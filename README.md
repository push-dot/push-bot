# Push Bot

채용 준비를 Bot과의 대화로 하는 iPhone 앱이에요.

공고마다 요구 사항이 달라 무엇부터 준비할지 판단하기 어려워요. Push Bot은 공고를 보내면 요구 사항과 준비할 점을 정리해 주고, 그 대화로 서류를 쓰고 다듬으며 지원 현황을 관리해요. 화면은 [Exact](https://github.com/expo/exact)의 `.contract`, 데이터는 Rust data crate가 답해요.

## 화면

| 탭 | 라우트 | 구현된 화면 |
|---|---|---|
| 채팅 | `/` | Bot 목록과 검색(Bot·대화 검색), 운영자 안내 배너, 새 Bot, Bot 프로필·색·허용 사이트, 회사 목록, 채팅 |
| 프로젝트 | `/projects` | 빈 상태만 있어요. 목록 API가 아직 없어요 |
| 자료함 | `/materials` | 링크·서류·북마크 목록, 서류 올리기, 자료 상세, 링크 추가, Bot에 보내기, 문서 보기·이름 변경·지원용 프로필 전환 |
| 지원함 | `/applications` | 지원 목록, 단계 배지, 당겨서 새로고침 |
| 마이 | `/my` | 프로필 보기·수정, 플랜(구독·크레딧 구매), 사용량, 기억, 설정, 초대, 회원 탈퇴, 약관 |

## 기능

`src/features/` 아래 기능 모듈이에요. 기능마다 화면(`components/`), 요청(`api/`), 순수 규칙(`utils/`)을 같이 둬요.

| 모듈 | 하는 일 |
|---|---|
| `a2ui` | Bot 답에 오는 A2UI 카드(문서·플랜·할 일·공고·적합도·선택 등)를 레벨별로 그리고 편집·효과를 다뤄요 |
| `applications` | 지원한 공고 목록과 단계, 페이지 더 불러오기 |
| `auth` | Google·Apple·GitHub·휴대폰 로그인, 약관 동의, 입장 대기·초대, 푸시 기기 등록, 알림 이동 |
| `billing` | App Store 상품 정의, 영수증 검증·정산, 구매 복원 |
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
