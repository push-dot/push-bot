# Push Bot

채용 준비를 Bot과의 대화로 하는 iPhone 앱이에요.

<p align="center"><img src="docs/screens/promo/home.png" alt="홈" width="220"> <img src="docs/screens/promo/analysis.png" alt="공고 정리" width="220"> <img src="docs/screens/promo/resume.png" alt="자기소개서 첨삭" width="220"></p>

공고마다 요구 사항이 달라 무엇부터 준비할지 판단하기 어려워요. Push Bot은 공고를 보내면 요구 사항과 준비할 점을 정리해 주고, 그 대화로 서류를 쓰고 다듬으며 지원 현황을 관리해요. 화면은 [Exact](https://github.com/expo/exact)의 `.contract`, 데이터는 Rust data crate가 답해요.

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

`bun install` 대신 `bun run setup`을 쓰세요. Exact 체크아웃이 없으면 설치가 멈춰요. Exact를 받는 위치는 `EXACT_HOME`, 받아 올 저장소는 `EXACT_REPO`로 바꿀 수 있어요. `PUSH_BOT_API_ORIGIN`은 접속할 서버예요. `PUSH_BOT_LEGAL_DRAFT_HOST`는 개발 빌드에서 약관 초안 페이지의 호스트로만 쓰이고, 출시 빌드에서는 비워요.

iOS 시뮬레이터에서 실행하려면:

```sh
bun .exact/checkout/scripts/exact.mjs setup
bun run xtask exact ios --run
```

## 구조

```text
src/app/            흐름 실행과 공용 상태 처리
src/screens/        탭별 라우트와 화면 연결
src/features/
  a2ui/             A2UI 카드 렌더링과 편집
  applications/     지원 목록과 단계
  auth/             로그인, 약관, 입장, 푸시
  billing/          App Store 결제와 영수증 검증
  bots/             Bot 목록, 만들기, 프로필
  chat/             채팅, 스트림, 빠른 시작 시트
  files/            서류 업로드와 다운로드
  materials/        자료함과 서류 관리
  my/               마이, 프로필, 설정, 결제 화면
  projects/         프로젝트 목록, 상태와 진행률
  terms/            약관 본문 파싱과 동의 막대
src/shared/         공용 컴포넌트와 API, 인프라
src/theme/          디자인 토큰과 앱 테마
src/tests/          Exact 런타임까지 도는 통합 테스트
assets/             앱 아이콘과 글꼴 파일
strings/            권한 문구 영어·한국어 JSON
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

## 관련 링크

- [Exact](https://github.com/expo/exact): 화면과 데이터 계약을 만드는 도구
- [docs/structure.md](docs/structure.md): 폴더 구조와 이름 규칙
- [docs/current-state.md](docs/current-state.md): 화면과 기능의 현재 상태
- [docs/release](docs/release): 출시 문서와 심사 메모
- [docs/exact-issues](docs/exact-issues): Exact 버그 기록과 우회
