# push-bot

Push 앱(fo-mobile)의 Bot 기능을 따로 떼어 낸 iOS 앱이에요. [Expo Exact](https://github.com/expo/exact)로 만들고, 번들 ID는 `app.push.bot`, 앱 이름은 "Push Bot"이에요.

지금은 기반만 있어요. 로그인 게이트(로그인 전, 입장 대기, 입장 완료)와 하단 탭 4개(Bot, 자료함, 지원함, 나)가 제목만 보여 주고, 데이터 계층(API 클라이언트, 세션 저장, 토큰 갱신, SSE 매퍼)은 단위 테스트로 검증했어요.

## 시작하기

준비물은 Bun 1.4.2, rustup, git이에요. Exact는 패키지 배포가 없어서 고정한 커밋을 직접 받아요.

```sh
curl -fsSL https://bun.sh/install | BUN_INSTALL=~/.bun-1.4.2 bash -s bun-v1.4.2
export PATH=~/.bun-1.4.2/bin:$PATH
bun install
bun scripts/exact-checkout.ts install   # ~/.cache/push-bot/exact 에 고정 커밋을 받고 web setup, .exact/checkout 링크
bun exact.mjs test web                  # app.test.contract 를 web 호스트에서 실행
bun exact.mjs web                       # 개발 서버 http://127.0.0.1:8765/
bun run check                           # 타입 검사, 린트, 단위 테스트
```

- `EXACT_HOME` 으로 Exact를 받을 위치를 바꿀 수 있어요.
- macOS에서 `contract` 명령이 처음 컴파일러를 빌드할 때 Xcode 라이선스 동의가 없으면 링크 단계에서 멈춰요. `sudo xcodebuild -license accept` 를 한 번 실행하세요.
- staging과 production은 `PUSH_BOT_ENV` 로 고르고, 값이 없으면 staging이에요. `PUSH_BOT_ENV=production bun exact.mjs web` 처럼 쓰거나 `.env.local` 에 적어요. 빌드할 때 값이 앱에 들어가므로 시크릿은 넣지 마세요.

## 구조

계획서 5장의 세 계층을 따라요. 뷰는 데이터 계층을 거쳐서만 서버에 닿아요.

| 계층 | 위치 | 하는 일 | 하지 않는 일 |
|---|---|---|---|
| 뷰 | `app.contract`, `screens/**`, `components/**`, `theme/**` | 화면, 상태 바인딩, 액션 | `fetch`, 저장소, 업무 규칙 |
| 도메인 | `domain/*.ts` | 순수 함수와 타입: 세션 만료, 입장 상태, 에러 분류, 스트림 이어받기 정책 | 네트워크, 저장소, Exact API |
| 데이터 | `data/**`, `app.ts` | API 클라이언트, 세션 저장(`secret.keep`), 토큰 갱신, `exactStream` 매퍼 | 화면 배치 |

```
app.contract            루트: 라우트, 로그인 게이트, 하단 탭
app.ts                  grants, Contract 소스 → 데이터 계층 연결 (조립 지점)
app.forma               색 토큰 (scripts/sync-tokens.ts 가 생성)
app.test.contract       화면 테스트 (web 호스트)
screens/
  auth/                 로그인 전, 입장 대기 화면
  bots/ chat/ materials/ applications/ me/
components/             여러 화면이 쓰는 뷰 (screen-title.contract)
theme/tokens.contract   글자·모서리 스타일 (scripts/sync-tokens.ts 가 생성)
domain/                 순수 TS + *.test.ts
data/
  api/client.ts         base URL, Authorization, JSON, 에러 변환, 401 갱신 후 재시도
  api/config.ts         staging/production 주소
  api/contract/         push-fe 계약 타입 복사본 (직접 고치지 않음)
  auth/                 세션 저장, 단일 비행 갱신, refresh 요청
  stream/               exactStream 매퍼, SSE 프레임 읽기
  services.ts           데이터 계층 조립
scripts/                Exact 고정·갱신, 계약·토큰 동기화
tests/fakes.ts          단위 테스트용 가짜 저장소·서버
```

### 화면 하나를 추가하는 법

화면 폴더는 기능별로 나눠 두었어요. 병렬로 일하는 worker는 자기 폴더만 고치면 서로 부딪히지 않아요.

| 폴더 | 담당 |
|---|---|
| `screens/auth` | 전화번호 로그인, 약관 동의, 입장 대기 |
| `screens/bots` | Bot 홈, 새 Bot, Bot 프로필 |
| `screens/chat` | 채팅 |
| `screens/materials` | 자료함 |
| `screens/applications` | 지원함 |
| `screens/me` | 나, 설정, 플랜 |

1. `screens/<기능>/<화면>.contract` 에 컴포넌트를 하나 만들어요. 파일 이름은 kebab-case, 컴포넌트 이름은 PascalCase예요.
2. 서버 데이터가 필요하면 `data/api/<기능>.ts` 에 요청 함수를 만들고, 순수 로직은 `domain/<기능>.ts` 에 두고 같은 이름의 `*.test.ts` 로 테스트해요.
3. `app.ts` 의 `sources` 에 Contract가 부를 소스를 추가해요. 소스는 데이터 함수를 부르기만 해요.
4. 탭의 첫 화면이면 `app.contract` 의 `if e.name == …` 분기에, 탭 안에서 들어가는 화면이면 `routes nav` 에 라우트를 추가하고 같은 분기에 연결해요. `app.contract` 는 여러 worker가 같이 고치는 파일이라 이 두 곳만 건드려요.
5. 화면 테스트를 `app.test.contract` 또는 `screens/<기능>/<화면>.test.contract` 에 쓰고 `bun exact.mjs test web` 으로 돌려요. 하위 폴더 테스트는 `bun exact.mjs test web screens/<기능>/<화면>.test.contract` 로 실행해요.
6. fo-mobile의 같은 화면과 나란히 비교한 스크린샷을 PR에 남겨요. 같은 상태(데이터, 라이트·다크)로 두 앱을 찍어 왼쪽에 fo-mobile, 오른쪽에 push-bot을 놓고, 다르게 그린 곳이 있으면 이유를 적어요.

로그인이 필요한 화면을 테스트할 때는 `answer source access with {"kind": "admitted"}` 로 입장 상태를 정해요.

## 스타일 규칙

push-bot은 Push 앱(fo-mobile) 안의 Bot을 바깥 앱으로 옮긴 것이에요. 하단 탭(Bot · 자료함 · 지원함 · 나)만 다르고, 화면, 색, 글꼴, 간격, 말풍선, 글라스, 마스코트, 아이콘, 애니메이션은 fo-mobile과 같게 맞춰요. 새 화면을 만들 때는 fo-mobile(`push-fe/apps/fo-mobile`, 읽기만 해요)에서 같은 화면을 열어 같은 토큰과 같은 구성으로 옮기고, 화면 추가 6단계대로 나란히 비교한 스크린샷을 PR에 남겨요.

- 색은 `app.forma` 의 `push.<이름>` 토큰만 써요. 이름은 push-fe `@push/design-system` 의 `colors` 와 fo-mobile `src/theme/tokens.ts` 의 이름 그대로예요(`push.t1`, `push.acSoft`, `push.bubbleFill`). 예: `color="push.t1" background-color="push.bg"`. 강조색 `AccentColor` 는 Push 보라색이라 탭·버튼 기본색도 보라색이에요.
- 글자는 `theme/tokens.contract` 의 스타일을 `use h1 from "../../theme/tokens.contract"` 로 가져와 `class=h1` 로 써요. 이름은 디자인 시스템 `typography` 와 같아요(`h1`, `h2`, `h3`, `b1`, `b2`, `c1`, `c2`, `button`, `tab`, `segLabel`, `mono`).
- 모서리는 같은 파일의 `radiusCard`, `radiusSm`, `radiusPill` 같은 스타일을 써요.
- 간격은 디자인 시스템 `spacing` 의 4px 단위(4, 8, 12, 16, 20, 24)만 써요.
- 색이나 크기 숫자를 화면에 직접 쓰지 마세요. 필요한 토큰이 없으면 push-fe 디자인 시스템에 먼저 추가하고 아래 명령으로 다시 생성해요.

```sh
PUSH_FE=<push-fe 경로> bun scripts/sync-tokens.ts           # 차이만 확인
PUSH_FE=<push-fe 경로> bun scripts/sync-tokens.ts --write   # app.forma, theme/tokens.contract 다시 생성
```

생성 파일 머리에 원본 push-fe 커밋과 fo-mobile 서브모듈 커밋이 적혀 있어요. 직접 고치지 마세요.

## 데이터 계층

- `data/api/client.ts`: 저장된 access 토큰을 `Authorization: Bearer` 로 붙이고 JSON으로 주고받아요. 서버 에러 `{error: {code, message, details}}` 는 `DomainError` 로 바뀌고, `failure.kind` 는 상태 코드로 정해요(401 → `unauthorized`, 409 → `conflict`, 네트워크 → `network`).
- 401을 받으면 refresh를 한 번 하고 같은 요청을 한 번 더 보내요. 동시에 401을 받은 요청이 여러 개여도 `POST auth/refresh` 는 1번만 나가요(단일 비행). refresh가 401·400으로 거절되면 세션을 지워 로그인 전 상태로 돌아가고, 네트워크 오류면 세션을 남겨 둬요.
- 세션은 `secret.keep session` 한 키에 `{accessToken, refreshToken, accessExpiresAt}` JSON으로 저장해요. iOS에서는 Keychain이에요. web 호스트에서는 localStorage라 보안 저장소가 아니에요.
- 스트림을 열기 전에는 `api.freshToken()` 으로 만료 60초 전이면 먼저 갱신해요. `exactStream` 매퍼 안에서는 `fetch` 가 금지라서예요.

### SSE 이어받기 정책

`domain/stream.ts` 가 정책을, `data/stream/mapper.ts` 가 `exactStream` 매퍼를 맡아요. 채팅 화면은 아직 없어요.

| 스트림이 끝난 이유 | 다음 동작 |
|---|---|
| `done`·`cancelled`·`error` 프레임을 받은 뒤 끝남 | 정상 종료 |
| 프레임 없이 끊김(`kind: 'Network'`) 또는 5xx | `GET bots/:id/stream?after=<마지막 seq>` 로 이어받기. 1초, 2초, 4초 뒤 최대 3번 |
| 204 | 실행 중인 것이 없음. 종료 |
| 401 | 갱신 후 이어받기 1번. 송신(POST)은 다시 하지 않아요 |
| 그 밖의 4xx, grant 밖 주소(`Refused`) | 실패 |

### 서버 계약 타입

`data/api/contract/` 는 push-fe `packages/api-client/src` 의 Bot 계약 타입 복사본이에요(`bot-contract.ts`, `a2ui.ts`, `types.ts` 의 필요한 타입만). 파일 머리에 원본 커밋이 있어요.

```sh
PUSH_FE=<push-fe 경로> bun scripts/sync-contract.ts           # 차이가 있으면 종료 코드 1
PUSH_FE=<push-fe 경로> bun scripts/sync-contract.ts --write   # 다시 복사
```

`PUSH_FE_REF` 로 비교할 브랜치를 바꿀 수 있어요(기본 `origin/develop`). push-fe는 비공개 저장소라 CI에서는 돌리지 않아요. 서버 계약이 바뀌는 PR을 낼 때 로컬에서 돌려 주세요.

## Exact 고정 커밋

`exact.mjs` 의 `commit` 이 고정 커밋이에요. 지금은 `db0da02c7ebfe55fa6b6e2606b23f9a7aceff863`(2026-12-02)이에요.

고른 이유:
- 스파이크 커밋 `09713ab` 이후 179개 커밋 뒤의 최신 커밋이고, expo/exact CI의 linux·macos 테스트가 둘 다 통과했어요.
- 이 커밋에서 이 저장소의 web 테스트 3개와 `contract build` 가 오류 없이 통과했어요.
- `09713ab` 에서 확인한 SSE·`secret.keep` 동작은 이 커밋에서 다시 확인하지 않았어요. M0(iOS 검증)에서 이 커밋으로 확인해요.

갱신은 2주에 한 번, 갱신만 담은 PR로 해요.

```sh
bun scripts/exact-checkout.ts bump             # origin/main 최신으로
bun scripts/exact-checkout.ts bump <commit>    # 특정 커밋으로
```

`bump` 는 `bun exact.mjs update` 와 `contract migrate` 를 실행하고 확인할 명령을 알려 줘요. `bun exact.mjs test web` 과 `bun run check` 가 통과해야 머지해요. 막히면 `exact.mjs` 를 이전 커밋으로 되돌려요.

## 테스트와 CI

| 무엇 | 어디서 | 명령 |
|---|---|---|
| 도메인·데이터·스크립트 단위 테스트 | 로컬, CI | `bun test` |
| 타입 검사 (`domain`, `data`, `scripts`, `tests`) | 로컬, CI | `bun run typecheck` |
| 린트·포맷 (Biome) | 로컬, CI | `bun run lint` |
| 시크릿 검사 (gitleaks) | CI | `.github/workflows/ci.yml` |
| 브랜치·PR 제목 형식 | CI | `.github/workflows/ci.yml` |
| Contract 컴파일, `app.ts` 타입 검사 | 로컬 | `bun exact.mjs contract build app.contract --json --errors-only` |
| 화면 테스트 (`*.test.contract`) | 로컬 | `bun exact.mjs test web` |

CI에 넣지 않은 것과 이유:
- iOS 빌드는 macOS 러너와 iOS 27.1 SDK(Xcode 27.1 이상)가 필요해요. 지금 GitHub macOS 러너와 이 맥(Xcode 26.6)에는 그 SDK가 없어요. Xcode 27.x가 생기면 `bun exact.mjs verify ios` 로 확인해요.
- Contract 컴파일과 web 화면 테스트는 Exact 체크아웃과 Rust 툴체인 빌드가 필요해서 처음 한 번에 수 분(이 맥에서 setup 약 6분, 컴파일러 빌드 약 2분)이 걸려요. Exact가 미리 빌드한 도구를 배포하기 시작하면 CI에 넣어요. 그전에는 PR마다 로컬에서 `bun exact.mjs test web` 결과를 PR 본문에 붙여요.

## 브랜치와 커밋

- 기본 브랜치는 `develop`, 릴리스는 `main` 이에요.
- 브랜치 `feat|fix|refactor|chore|docs|test/<kebab-summary>`, 커밋과 PR 제목 `type(scope): english summary`.
- 공개 저장소예요. 토큰, 키, 인증서를 커밋하지 마세요.
