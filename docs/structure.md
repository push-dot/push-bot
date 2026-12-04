# 폴더 구조

push-bot 은 fo-mobile(`push-fe/apps/fo-mobile/src`)과 같은 `src/` 구조를 써요. 기능 하나의 화면(`.contract`)과 데이터(`.rs`)가 한 폴더에 있어요. 이 문서는 그 구조, Exact 때문에 루트에 남는 파일, 이름·import 규칙, 지금 파일이 옮겨 갈 곳, 규칙을 지키는 lint 를 정해요.

근거 규칙은 coding-hooks `frontend-native`(기능 폴더), `frontend`(파일 이름, 컴포넌트, 상수, utils), `solid-layers`(계층), `git`(브랜치)이에요.

## 목표 트리

```
app.json  app.contract  app.test.contract  Cargo.lock      Exact 가 앱 루트에서 찾는 파일
assets/  strings/                                         Exact 가 앱 루트에서 찾는 폴더
src/
  Cargo.toml  build.rs  rustfmt.toml  lib.rs              data crate push-bot-data. lib.rs 는 PushBot(소스 → 기능 연결)
  app/                                                    앱 전체 상태 App, 루트 레이아웃 조각(.contract)
  screens/<기능>/                                          stack.contract(라우트 → 화면 조합), 화면 테스트 *.test.contract
  features/<기능>/
    index.contract                                        기능 밖에 내보내는 Contract 이름(use 줄만)
    mod.rs                                                기능 밖에 내보내는 Rust 이름(pub use 만)
    api/  mod.rs  fetchers.rs  schemas.rs                  요청 만들기, push-be 요청·응답 타입
    components/  *.contract                               이 기능의 모든 UI
    utils/  mod.rs  <관심사>.rs                             순수 함수(I/O 없음)
    constants.rs  types.rs
    sources.rs                                            소스 답(fo-mobile api/hooks.ts 자리)
    tests.rs  tests/                                      이 기능의 Rust 테스트(fo-mobile __tests__)
    fixtures/                                             이 기능 테스트 픽스처
  shared/
    components/  *.contract                               여러 기능이 쓰는 뷰(chevron, text, toast, mascot, empty_area)
    infra/                                                I/O 경계(http, flow, task, secret, native, expo …)
    api/                                                  모든 기능이 쓰는 서버 타입(에러 봉투, 세션)
    utils/                                                기능과 무관한 순수 함수(한글 단어, 시간, 숫자, 한글 검색)
    testing.rs                                            테스트용 가짜 Store
  theme/  tokens.contract  app.forma                      글자·모서리 스타일, 색·간격 토큰
  tests/                                                  Exact 런타임까지 도는 cargo 통합 테스트
```

기능은 `a2ui`, `applications`, `auth`, `billing`, `bots`, `chat`, `files`, `materials`, `me`, `push`, `terms` 예요. fo-mobile 처럼 사용자가 쓰는 기능 단위로 나눠요(`billing` 은 fo-mobile `features/billing`, `push` 는 `features/notifications` 의 기기 등록이에요). 기능 폴더에는 필요한 파일만 둬요.

### fo-mobile 과 대응

| fo-mobile | push-bot | 다른 점 |
|---|---|---|
| `src/app/`(Expo Router) | 루트 `app.contract` 의 `routes`, `src/app/` | Exact 는 `app.contract` 를 앱 루트에서만 읽어요. 라우트 선언은 거기 남고, 레이아웃 조각은 `src/app/` 에 둬요 |
| `src/screens/` | `src/screens/<기능>/stack.contract` | 라우트마다 기능의 화면 컴포넌트를 그려요 |
| `features/<기능>/api/fetchers.ts` | `api/fetchers.rs` | 서버 경로·본문을 만드는 함수 |
| `api/schemas.ts` | `api/schemas.rs` | push-be 계약 타입(옛 `data/src/contract/`) |
| `api/hooks.ts`(TanStack Query) | `sources.rs` | 서버 상태는 Contract `resource`·`mutation` 이 들고, Rust 가 소스 답(`Flow`)과 먼저 보여 주기(`overlay`)를 해요 |
| `components/*.tsx`, `components/index.ts` | `components/*.contract`, `index.contract` | Contract 에는 `export` 가 없어요. 파일이 `use` 한 이름은 그 파일을 `use` 하는 쪽에 다시 넘어가요(LLP 1091, `contract-for-humans.md` "Each file has its own names"). 그래서 `index.contract` 는 `use` 줄만 둬요 |
| `utils/*.ts`, `utils/index.ts` | `utils/*.rs`, `utils/mod.rs` | 순수 함수만. `mod.rs` 가 `pub use` 로 내보내요 |
| `constants.ts`, `types.ts` | `constants.rs`, `types.rs` | 화면에서만 쓰는 상수는 그 `.contract` 의 `fn` 상수 |
| `stores.ts`(Zustand) | Contract 상태(`state`), `App` 의 기능 필드 | 로컬 UI 상태는 Contract 가 들고, 여러 소스가 함께 보는 메모리 상태만 `src/app` 의 `App` 에 기능별 필드로 둬요 |
| `index.ts`(`export *`) | `index.contract` + `mod.rs` | 기능 밖은 이 두 파일만 봐요 |
| `shared/infrastructure/` | `shared/infra/` | 기기·네트워크 부수효과 |
| `theme/` | `src/theme/` | `app.forma` 는 `app.json` 의 `"forma"` 로 가리켜요 |
| `assets/` | 루트 `assets/` | 아래 "루트에 남는 것" |

해당 없는 규칙: `const` 화살표 함수(Rust·Contract 에 없어요), unistyles·TanStack Query·Zustand(Exact 에 없어요. 같은 역할은 위 표), `frontend-web`(FSD)와 `skill-loading`(웹 앱이 아니에요).

## 루트에 남는 것

Exact 가 앱 디렉터리(app.json 이 있는 곳)에서 찾는 것만 루트에 남겨요.

| 파일 | 이유 |
|---|---|
| `app.json` | 앱 디렉터리를 정하는 매니페스트예요 |
| `app.contract` | `.exact/checkout/scripts/app.mjs:402` 가 앱 디렉터리의 `app.contract` 만 찾아요("no app at … (no app.contract)") |
| `app.test.contract` | `app.mjs:536` 이 앱 테스트를 루트 `*.test.contract` 와 `tests/` 에서 찾아요(`exact verify`). 게이트·탭 테스트라 루트에 둬요. 기능 화면 테스트는 `src/screens/<기능>/` 에 두고 `package.json` 의 `test:web` 이 이름으로 넘겨요 |
| `assets/` | 번들 자산 루트가 `assets` 하나예요(`app.mjs:877` `BUNDLE_ROOT`, `app.mjs:1040` 자산 입력, `agent-ios.mjs:163` 시뮬레이터 자산 루트). 앱 아이콘도 `<앱>/assets` 안이어야 해요(`app-icons.mjs:87`). `image` 의 `assets/icons/…` 와 `font` 경로도 이 루트를 읽어요 |
| `strings/` | 권한 문구 `strings/<locale>.json`(`docs/reference.md` 5329줄) |
| `Cargo.lock` | `bun exact.mjs lock` 이 app.json 옆에 써요(`reference.md` "Rust data sources") |
| `app.contract.d.ts`, `.exact/`, `rust-toolchain.toml`, `.cargo/config.toml`, `exact.mjs` | 생성물. 커밋하지 않거나(`.gitignore`) Exact 가 다시 써요 |
| `package.json`, `bun.lock`, `biome.json`, `.xtask/`, `.github/`, `docs/`, `scripts/` | 앱 코드가 아닌 도구·문서 |

## data crate 를 `src/` 에 두는 법

Exact 는 app.json 옆의 폴더 중 `Cargo.toml` 이 있고 `package.workspace = "../.exact/shells"` 인 것을 앱 crate 로 받아요(`scripts/cargo-check.mjs:298` `appCrates`, 폴더 이름은 보지 않아요). 그래서 `src/Cargo.toml` 이 crate 예요.

```toml
[package]
name = "push-bot-data"
workspace = "../.exact/shells"

[lib]
name = "push_bot_data"
path = "lib.rs"
```

- `bun exact.mjs lock` 이 workspace members 에 `../../src` 를 넣어요(프로토타입에서 확인).
- `build.rs` 의 `contract::build_rust(Path::new("../app.contract"))` 는 그대로예요(`src/` 도 루트 바로 아래).
- Cargo 통합 테스트 폴더는 crate 의 `tests/`, 곧 `src/tests/` 예요.
- `.contract` 와 `.rs` 가 같은 폴더에 있어도 Cargo 는 `mod` 로 이어진 `.rs` 만, Contract 는 `use` 로 이어진 `.contract` 만 읽어요.

## 이름 규칙

- 파일: `.contract` 와 `.rs` 모두 snake_case(owner 결정 2026-12-05). 화면 테스트는 `<이름>.test.contract`.
- 폴더: snake_case. Rust 모듈 이름은 식별자라 `-` 를 쓸 수 없고, 기능 폴더 하나에 `.rs` 와 `.contract` 가 함께 있어서 한 규칙으로 맞춰요. fo-mobile 의 kebab 폴더(`web-detail`)와 다른 점은 여러 단어 이름뿐이에요. 지금 기능 이름은 모두 한 단어라 같아요.
- 픽스처(`fixtures/` 안의 `.json`·`.png`·`.pdf`)는 원본 이름 그대로 둬요(A2UI 픽스처는 서버가 쓰는 이름이에요).
- 이름을 바꿀 때 파일의 줄기(stem)는 `-` 를 `_` 로만 바꿔요. Contract 는 두 파일이 같은 이름의 shape 를 선언하면 생성 Rust 구조체에 파일 이름을 붙여요(`home.contract` 의 `Done` → `shapes::DoneHome`). 줄기를 바꾸면 Rust 이름도 바뀌어서, codemod 가 함께 고쳐요(아래).

## import 규칙

| 어디서 | 무엇을 | 허용 |
|---|---|---|
| 기능 안 | 같은 기능의 파일 | 상대 경로(`./`, `../`), Rust 는 `super::`·`crate::features::<자기>::…` |
| 기능 밖(`app.contract`, `src/app`, `src/screens`, 다른 기능) | 기능 | Contract 는 `src/features/<기능>/index.contract` 만, Rust 는 `crate::features::<기능>::<이름>`(그 기능 `mod.rs` 의 `pub use`)만 |
| 어디서나 | `src/shared/**`, `src/theme/**` | 허용 |
| `src/shared/**` | `src/features/**` | 금지(공용은 기능을 몰라요) |
| 순수 계층(`features/*/utils/**`, `types.rs`, `constants.rs`, `shared/utils/**`, `shared/api/**`) | `shared/infra`, `sources.rs`, Exact `Store` | 금지(solid-layers: domain 은 infra 를 몰라요) |

Rust 의 기능 경계는 컴파일러가 지켜요. 기능 `mod.rs` 는 자식 모듈을 `mod api;` 처럼 비공개로 선언하고 밖에 낼 이름만 `pub use` 해요. 그래서 다른 기능이 `crate::features::bots::utils::x` 를 쓰면 빌드가 실패해요. lint 는 `mod.rs` 에 `pub mod` 가 없는지만 봐요.

계층은 이렇게 흘러요(solid-layers).

```
.contract(뷰)  →  sources.rs(소스 답, 흐름 조합)  →  utils·types(순수 규칙)
                         ↓
                  api/fetchers.rs  →  shared/infra(http, secret, native)
```

## 지금 파일이 옮겨 갈 곳

| 지금 | 새 위치 |
|---|---|
| `data/Cargo.toml`, `build.rs`, `rustfmt.toml`, `src/lib.rs` | `src/` |
| `data/src/app.rs`, `tests.rs` | `src/app/` |
| `data/src/testing.rs` | `src/shared/testing.rs` |
| `data/tests/` | `src/tests/` |
| `data/src/infra/` | `src/shared/infra/` |
| `data/src/domain/{text,time,number,names,constants,push_be,links}.rs`, `hangul/`, `fixtures/` | `src/shared/utils/` |
| `data/src/domain/{errors,session}.rs`, `data/src/contract/read.rs` | `src/shared/api/` |
| `data/src/<기능>/`(`a2ui`, `applications`, `auth`, `bots`, `chat`, `files`, `materials`, `me`, `terms`) | `src/features/<기능>/sources.rs`, `api/` |
| `data/src/domain/<기능>/` | `src/features/<기능>/utils/`, `types.rs`, `constants.rs` |
| `data/src/domain/{access,bot_access,consent,phone,routing}.rs` | `src/features/auth/utils/` |
| `data/src/domain/billing/`, `data/src/me/purchases.rs` | `src/features/billing/` |
| `data/src/domain/{docs,materials}/` | `src/features/materials/` |
| `data/src/domain/{me,settings}/` | `src/features/me/` |
| `data/src/domain/quick_start/` | `src/features/chat/` |
| `data/src/auth/push_devices.rs` | `src/features/push/` |
| `data/src/contract/{bot,a2ui}.rs` | `src/features/bots/api/schemas.rs`, `src/features/a2ui/api/schemas.rs` |
| `screens/<기능>/stack.contract`, `*.test.contract`, `screens/chat/fixtures/` | `src/screens/<기능>/` |
| `screens/<기능>/*.contract`(그 밖) | `src/features/<기능>/components/` |
| `screens/me/billing.contract` | `src/features/billing/components/` |
| `components/{a2ui,files,push,terms}/` | `src/features/<기능>/components/`(`terms/*.json` 은 `src/features/terms/`) |
| `components/materials-list.contract` | `src/features/materials/components/` |
| `components/{chevron,empty-area,mascot,text,toast}.contract` | `src/shared/components/` |
| `domain/a2ui/fixtures/` | `src/features/a2ui/fixtures/` |
| `theme/tokens.contract`, `app.forma` | `src/theme/`(`app.json` 에 `"forma": "src/theme/app.forma"`) |

`fetchers.rs`·`sources.rs`·`utils/` 로 나누는 경계는 기능마다 옮기는 PR 에서 그 기능 코드를 보고 정해요. 원칙은 위 계층 그림이에요.

## 옮기는 순서

1. 이 문서(PR).
2. codemod 와 공용 이동: `xtask restructure <목록>`. 목록(`old → new`)대로 `git mv` 하고, `.contract` 의 `use … from` 경로와 테스트의 파일 경로(`pick … "../chat/fixtures/…"`)를 새 위치 기준으로 다시 계산하고, 파일 줄기가 바뀐 Contract 의 shape 이름을 Rust 에서 바꾸고, `package.json`·`.xtask`·CI·README 의 경로 문자열을 바꿔요. 이 PR 은 crate(`data/` → `src/`), `theme`, `shared`, 화면 테스트 위치만 옮겨요. Rust 모듈 경로(`crate::domain::…`)는 그대로예요.
3. 기능마다 PR 하나: 그 기능의 `.contract` 를 `components/` 로, `index.contract`·`mod.rs` 를 만들고, Rust 모듈을 `crate::features::<기능>` 으로 옮기고 다른 기능의 호출을 고쳐요(principle-migrate-callers-then-delete-legacy-apis: 옛 경로는 같은 PR 에서 지워요). 목록과 행이 한 컴포넌트에 섞여 있으면 나눠요(frontend: 목록은 배치·데이터 읽기, 행은 그 행). 작은 기능부터: `terms`, `applications`, `files`, `push`, `billing`, `me`, `materials`, `bots`, `a2ui`, `auth`, `chat`.
4. 강제(PR): `xtask lint structure`, `xtask lint branch`. 옛 develop 에서 실패하고 이 PR 에서 통과하는 출력을 PR 에 붙여요.

각 PR 의 확인: `bun run check`(types, biome, lint, ts-zero, cargo test), CI `lint`·`check`·`types`·`linux`·`web` 통과, 옮기기 전후 `cargo test` 수가 같은지(지금 `push-bot-data` 649 + 통합 테스트 `native` 7, `send` 2, `time_offset` 2), 화면 테스트 결과가 같은지.

## lint 로 지키는 것

`bun run xtask lint` 에 더해서 `bun run check` 와 CI 가 돌려요(principle-encode-lessons-in-structure: 글로 적은 규칙을 검사로 바꿔요).

| 검사 | 무엇을 거절하나 |
|---|---|
| `structure names` | `src/` 아래 `.contract`·`.rs` 파일과 그 폴더가 snake_case 가 아닌 것(`fixtures/` 안은 제외) |
| `structure placement` | 루트의 `app.contract`·`app.test.contract` 밖의 `.contract`·`.rs`(`.xtask/` 제외), 옛 폴더(`data/`, `screens/`, `components/`, `domain/`, `theme/`), `src/` 바로 아래의 정해진 것(`app`, `screens`, `features`, `shared`, `theme`, `tests`, `Cargo.toml`, `build.rs`, `rustfmt.toml`, `lib.rs`) 밖의 것, 기능 루트에 정해진 것(`index.contract`, `mod.rs`, `constants.rs`, `types.rs`, `sources.rs`, `tests.rs`, `README.md`, `api/`, `components/`, `utils/`, `fixtures/`, `tests/`) 밖의 것, `components/` 의 `.rs`, `api/`·`utils/` 의 `.contract` |
| `structure contract-imports` | 기능 밖에서 그 기능의 `index.contract` 가 아닌 파일을 `use` 하는 것, `shared` 가 기능을 `use` 하는 것 |
| `structure rust-imports` | 기능 `mod.rs` 의 `pub mod`, 다른 기능 내부 경로(`crate::features::<다른 기능>::<모듈>::`), 순수 계층 파일의 `infra`·`Store`·`sources` 참조 |
| `branch` | `feat\|fix\|refactor\|chore\|docs\|test/<kebab>` 가 아닌 PR 브랜치(CI `GITHUB_HEAD_REF`). 지금 CI `naming` job 의 정규식을 xtask 로 옮겨 한 곳에서 테스트해요 |

주석 금지 lint 는 pb-no-comments PR 이 맡아요.

## 프로토타입으로 확인한 것

scratch 복사본에서 develop(`c640ee2`)을 이렇게 바꿔 확인했어요(버린 코드예요).

- `data/` 를 `src/` 로 옮기고 `[lib] path = "lib.rs"`: `bun exact.mjs lock` 이 members 에 `../../src` 를 넣고, `cargo test` 가 649 + 7 + 2 + 2 개 모두 통과.
- `app.forma` 를 `src/theme/` 로, `app.json` 에 `"forma"`: `contract forma check .` 이 `./src/theme/app.forma: 101 tokens … checked`.
- `screens/applications/home.contract` 를 `src/features/applications/components/` 로, `src/features/applications/index.contract`(`use ApplicationsHome from "./components/…"`)를 만들고 `src/screens/applications/stack.contract` 가 그 index 를 `use`: `bun run types` 통과, `app.test.contract` 와 지원함 화면 테스트 11개 통과.
- `assets/` 를 `src/assets/` 로 옮기는 것은 위 "루트에 남는 것" 의 코드 때문에 하지 않았어요.
- 파일 줄기를 `home` 에서 `applications_home` 으로 바꾸자 생성 Rust 의 `DoneHome` 이 `DoneApplicationsHome` 이 되어 web 빌드가 실패했어요. 그래서 줄기는 `-`→`_` 만 바꾸고, codemod 가 바뀐 shape 이름을 Rust 에서 고쳐요.
