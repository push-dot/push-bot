# Push Bot

채용 준비를 Bot과의 대화로 하는 iPhone 앱이에요. 공고를 보내면 요구 사항과 준비할 점을 정리해 주고, 그 대화를 이어 서류를 쓰고 다듬고, 지원 현황을 한곳에서 관리해요. 화면은 [Exact](https://github.com/expo/exact)의 `.contract`, 데이터는 Rust data crate가 답해요. 번들 ID는 `app.push.bot`이에요.

> [!NOTE]
> 배포 대상은 iOS예요. web 호스트는 개발과 화면 테스트에만 쓰고, web 배포 설정은 두지 않아요.

## 화면

하단 탭은 5개예요. 채팅 대화와 시트는 탭 바 없이 전체 화면으로 열려요. 모든 화면은 fo-mobile과 같은 네이티브 헤더를 써요. 탭 루트 제목은 왼쪽에, 하위 화면 제목은 가운데에 있고, 헤더 버튼은 네이티브 글래스 아이템이에요.

| 탭 | 라우트 | 구현된 화면 |
|---|---|---|
| 채팅 | `/` | Bot 목록과 검색(Bot·대화 검색), 운영자 안내 배너, 새 Bot, Bot 프로필·색·허용 사이트, 회사 목록, 채팅 |
| 프로젝트 | `/projects` | 빈 상태만 있어요. 목록 API가 아직 없어요 |
| 자료함 | `/materials` | 링크·서류·북마크 목록, 서류 올리기, 자료 상세, 링크 추가, Bot에 보내기, 문서 보기·이름 변경·지원용 프로필 전환 |
| 지원함 | `/applications` | 지원 목록, 단계 배지, 당겨서 새로고침 |
| 마이 | `/my` | 프로필 보기·수정, 플랜(구독·크레딧 구매), 사용량, 기억, 설정, 초대, 회원 탈퇴, 약관 |

로그인 전에는 전화번호 OTP, Google·Apple·GitHub 소셜 로그인, 약관 동의, 전화번호 연결, 입장 대기, 접근 오류 화면이 있어요. 초대·알림 링크는 `pushbot://`로 열고, 공고처럼 Push 앱 화면은 `push://`로 넘겨요.

채팅 화면은 다음을 해요.

- 메시지를 SSE로 스트리밍하고, 끊기면 1·2·4초 간격으로 `GET stream?after=`에서 이어받아요. 중지, 대기열, 대화 지우기, 대화 안 찾기가 있어요.
- 파일·서류·북마크 첨부, `@` 멘션(초성 검색), 빠른 시작 칩과 시트, 자료 선택·교체 시트가 있어요.
- A2UI 카드(선택·승인, 할 일, diff, 플랜, 적합도, 문서, 공고)를 그리고 카드의 답·공고 열기·검토·공유·지원용 프로필 전환을 처리해요.
- 제3자 AI 동의가 필요하면 시트를 띄우고, 동의 뒤 보류한 메시지를 한 번 보내요.

## 요구 사항

- Bun 1.4.2
- rustup (Exact가 고정한 Rust 툴체인을 받아요. Homebrew `cargo`만 있으면 안 돼요)
- git
- iOS 시뮬레이터 빌드: macOS와 Xcode 27.1 이상

## 시작하기

```sh
curl -fsSL https://bun.sh/install | BUN_INSTALL=~/.bun-1.4.2 bash -s bun-v1.4.2
export PATH=~/.bun-1.4.2/bin:$PATH
bun run setup              # 고정 Exact 받기, .exact/checkout 링크, bun install
bun run test:web           # app.test.contract와 src/screens/*/*.test.contract
bun exact.mjs web          # 개발 서버
bun run check              # types, lint, Contract 검사, ts-zero, Rust 테스트
```

`bun install`만 먼저 하면 `@exact/clipboard`를 찾지 못해 멈춰요. `bun run setup`을 쓰세요. Exact 커밋을 받는 위치는 `EXACT_HOME`, 받아 올 저장소는 `EXACT_REPO`, 체크아웃은 `EXACT`로 바꿀 수 있어요.

## 구조

```text
app.contract  app.test.contract   라우트·탭·게이트
app.json                          앱 매니페스트
src/
  lib.rs                          소스 연결
  app/                            상태·흐름 실행
  screens/<기능>/                 라우트와 화면
  features/<기능>/                화면·요청·규칙
  shared/                         공용 코드
  theme/                          토큰
```

| 계층 | 위치 | 하는 일 |
|---|---|---|
| 뷰 | `app.contract`, `src/screens/**`, `src/features/*/components/**`, `src/shared/components/**` | 화면, 상태 바인딩, 액션 |
| 소스 답 | `src/features/*/sources*`, `src/app/` | 소스 답, 흐름 조합, 먼저 보여 주기(`overlay`) |
| 순수 규칙 | `src/features/*/utils/**`, `types.rs`, `constants.rs`, `src/shared/utils/**` | 계산, 문구, 파싱 |
| I/O | `src/features/*/api/**`, `src/shared/infra/**` | push-be 요청·응답, 세션, 네이티브 모듈 |

기능은 `a2ui`, `applications`, `auth`, `billing`, `bots`, `chat`, `files`, `materials`, `my`, `projects`, `terms`예요. 기능 밖에서는 `index.contract`와 `mod.rs`의 `pub use`만 써요. TS·JS는 0줄이고, Contract의 모든 소스는 `src/lib.rs`의 `RUST_SOURCES`대로 Rust가 답해요.

## 테스트와 CI

| 명령 | 확인하는 것 |
|---|---|
| `bun run test:rust` | `exact.mjs lock`, `cargo fmt --check`, `cargo test`(`src`, `.xtask`, `.contract-comments`) |
| `bun run test:web` | web 호스트에서 `app.test.contract`와 `src/screens/*/*.test.contract` |
| `bun run types` / `bun run types:check` | `app.contract.d.ts` 생성 / Contract와 일치하는지 |
| `bun run check` | types, Biome, `xtask lint`, 현재 상태 문서 검사, TS 0줄, Rust 테스트 |

CI는 `.github/workflows/ci.yml`이 맡아요.

- `check`: Ubuntu에서 `bun run setup --frozen-lockfile` 뒤 `bun run check`.
- `web`: 생성 타입 검사와 화면 테스트. web JS 호스트 한계로 실패하는 5개 파일은 기록용이고 `linux`가 막아요.
- `linux`: headless 네이티브 호스트에서 화면 테스트. Rust 세션 갱신·로그아웃·푸시 경로가 여기서 돌아요.
- `ios`: develop·main push, 수동 실행, `ios` 라벨 PR에서만 돌아요. 시뮬레이터 테스트 2개 파일에 32~80분 걸려요.
- `secrets`: gitleaks. `naming`: 브랜치와 PR 제목 형식.
- 화면이나 기능이 바뀌면 같은 PR에서 `docs/current-state.md`의 기준 SHA·날짜와 화면 상태를 갱신해요. `bun run check:docs`가 기준 SHA를 검사해요.
