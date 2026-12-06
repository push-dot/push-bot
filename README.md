# Push Bot

채용 준비를 Bot과의 대화로 하는 iPhone 앱이에요.

공고마다 요구 사항이 달라 무엇부터 준비할지 판단하기 어려워요. Push Bot은 공고를 보내면 요구 사항과 준비할 점을 정리해 주고, 그 대화로 서류를 쓰고 다듬으며 지원 현황을 관리해요. 화면은 [Exact](https://github.com/expo/exact)의 `.contract`, 데이터는 Rust data crate가 답해요.

## 화면

- 채팅(`/`): Bot 목록, 대화, 검색
- 프로젝트(`/projects`): 진행 중인 프로젝트, 상태와 진행률
- 자료함(`/materials`): 링크·서류·북마크
- 지원함(`/applications`): 지원 목록과 단계
- 마이(`/my`): 프로필, 플랜, 설정

채팅 대화와 시트는 탭 바 없이 전체 화면으로 열려요. 로그인 전에는 전화번호 OTP, Google·Apple·GitHub 로그인, 약관 동의, 입장 대기 화면이 있어요.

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
screens/<기능>/    라우트와 화면
features/<기능>/   화면·요청·규칙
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
