# Chat 탭

Bot 홈, 알림, 새 Bot, Bot 프로필(색·허용 사이트·예약 시트, 회사 목록). 채팅 화면은 `screens/chat` 몫이고, 이 탭은 `/bots/:id` 라우트로 밀어 넣기만 해요.

| 화면 | 라우트 | 파일 |
|---|---|---|
| Bot 홈(목록, 검색, 행 메뉴, 라이브 폴링) | `/` | `screens/bots/home.contract` |
| 알림(`GET me/notifications?source=bot`) | `/notifications` | `screens/bots/notifications.contract` |
| 새 Bot(공고 검색, 링크 미리보기, 색, 한도) | `/new-bot` (시트) | `screens/bots/new-bot.contract` |
| Bot 프로필, 회사 목록 | `/bots/:botId/profile`, `/companies` | `screens/bots/profile.contract` |
| 색, 허용한 사이트, 예약한 일 | `/bots/:botId/color`, `/allowed`, `/schedules` (시트) | `screens/bots/sheets.contract` |
| 마스코트 | | `screens/bots/mascot.contract` |

데이터는 `data/api/bots.ts`(요청), `screens/bots/sources.ts`(Contract 소스), `domain/bots/*`(순수 함수와 문구)에 있어요. 문구는 fo-mobile `features/bots/constants.ts`(9d2047a4) 그대로예요. 공고 열기는 `data/links.ts` 의 `postingLinks` 하나를 써요.

테스트는 `bun run test:rust`(Rust data crate)와 `bun run test:web` 예요. `chat_home.test.contract` 와 `poll.test.contract` 의 일부는 가짜 `fetch` 로 실제 데이터 계층을 거쳐요(3초 폴링, 프로필에서 삭제한 뒤 홈 행이 사라지는지). 소스가 보내는 요청 본문은 `tests/bots-sources.test.ts` 가 확인해요.

## fo-mobile과 비교

fo-mobile은 네이티브 모듈(unistyles, expo-glass-effect)이 필요한 dev client라 web으로 띄울 수 없어요. 그래서 같은 화면의 코드와 토큰 값을 줄 단위로 맞춰 봤어요. 오른쪽 열이 push-bot이에요.

### Bot 홈

| 항목 | fo-mobile (`features/bots/components/home`) | push-bot |
|---|---|---|
| 머리 높이, 둥근 버튼 | `HOME_CHROME.regular.header` 60, `control` 44, `bot-home-header.tsx:54-62` 가로 16만 | 머리 `min-height=60 box-sizing="border-box"` 가로 16, 버튼 `width=44 height=44` |
| 히어로 | 마스코트 96, 이름 17/24 `700`, 읽지 않음 점 8 | 같음 (`h3` 17/24, 점 8) |
| 행 | 마스코트 52, `rowGap` 14, 가로 20, 세로 10, 최소 높이 76 | 같음 (콘텐츠 56 + 세로 패딩 20 = 76) |
| 이름, 시간 | 16/22 `700`, 12/16 `t3` | 같음 (`1rem`/`1.375rem`, `c2`) |
| 마지막 줄 | 14/20 `t3`, 2줄 | 같음 (`0.875rem`/`1.25rem`, `line-clamp=2`) |
| 색 | `t1`, `t3`, `bg`, `ac` | `push.t1`, `push.t3`, `push.bg`, `push.ac` |
| 마스코트 상태 | help > done > work > think > idle | 같은 순서 (`domain/bots/bot.ts`, 테스트로 고정) |
| 폴링 | 실행 중인 Bot이 있으면 3초 | 같음 (`task poll when active and data.pollMs > 0`) |
| 행 메뉴 | 프로필 · 찾기 · 읽음 · 알림 · 삭제, Push Bot은 찾기·읽음 | 같음, 문구 그대로 |
| 아래 막대 | `BotHomeBar`: 폴더 44 글라스 원(아이콘 22) + 10 + 검색 알약 44, 검색 중에는 폴더가 접히고 닫기 원이 펴져요(350ms) | 같음. 폴더는 `자료함` 탭을 열어요(fo 는 `자료` 모달). 막대는 탭 바 위에 늘 보여요 |

### 다르게 그린 곳과 Exact로 못 하는 것

| 곳 | 이유 |
|---|---|
| 머리 왼쪽이 아바타 대신 알림 종 | 계획서 M3. 계정은 하단 `나` 탭이 맡아요. |
| 글라스는 `backgroundMaterial="glass"` | iOS 26에서는 UIGlassEffect, web에서는 틴트와 블러 근사예요. 그림의 흰 알약이 web 근사예요. fo-mobile 의 `GlassContainer` 병합은 `glassGroup` 으로 같게 했어요. |
| 마스코트 움직임은 CSS 키프레임 | 몸 흔들기·숨 쉬기·눌림, 눈 깜빡임, 점 깜빡임(200ms 간격), 반짝임을 같은 길이와 곡선으로 옮겼어요. 처음 8행만 움직이고 행마다 160ms 어긋나요. 줄이기 모션 설정이면 멈춰요. |
| 생각 중 눈이 위를 보는 300ms 전환 없음 | 처음부터 위를 본 모양으로 그려요. |
| 마스코트 상태가 바뀔 때 300ms 깜빡임 억제(`useSettledState`) 없음 | Contract 에는 상태 변화를 늦추는 훅이 없어요. |
| 검색 막대 모핑 | 닫기 버튼 폭·여백·투명도를 350ms 로 늘려요(`-exact-layout-transition`). 폭은 CSS `transition` 으로 못 움직여서 레이아웃 전환을 써요. |
| 행 메뉴 미리보기 카드 | `contextPreview` 행으로 fo-mobile `BotHomePreview` 카드(마스코트 64, 이름, 시간, 마지막 줄 5줄, 비면 `아직 나눈 대화가 없어요`, 너비 300)를 그려요. UIKit 미리보기는 iOS 실기에서만 보여서 web 은 팝오버 첫 행으로 보여요. 길게 눌러 뜨는 모양은 iOS 실기 확인 전이에요. |
| 시트가 Exact modal 라우트 | fo-mobile 의 `ios-sheet` 대신 플랫폼의 시트예요. |
| Push Bot 마스코트 색이 토큰 | 라이트 `#16191D`, `#D9DDE2`, `#4B525C` 를 `push.t1`, `push.fill2`, `push.t2` 로 맞췄어요. 접힌 모서리 색은 `#E9EBEE`(라이트)로 조금 달라요. |
| 낙관적 갱신은 프로필의 알림 스위치만 | 색 시트는 응답 뒤에 닫혀요. 홈 목록은 화면이 맨 위로 돌아올 때 다시 읽어요(삭제·생성·음소거·읽음이 거기서 반영돼요). |

## 스크린샷

라이트, 다크, 새 Bot 흐름이에요(390×900, Exact web 호스트). 같은 상태의 fo-mobile 스크린샷은 위 사정으로 못 찍었고, 위 표가 대신해요.

| 홈 (라이트) | 홈 (다크) | 프로필 | 알림 |
|---|---|---|---|
| ![](bots/light-home.png) | ![](bots/dark-home.png) | ![](bots/light-profile.png) | ![](bots/light-notifications.png) |

| 새 Bot | 공고 검색 | 한도 | 예약 |
|---|---|---|---|
| ![](bots/new-empty.png) | ![](bots/new-search.png) | ![](bots/new-limit.png) | ![](bots/light-schedules.png) |

| 길게 누르기 미리보기 | 알림 (모두 읽음) | 알림 로딩 |
|---|---|---|
| ![](bots/gap-preview.png) | ![](bots/gap-notifications.png) | ![](bots/gap-loading.png) |

### 작은 차이 맞춘 곳 (fo-mobile 코드와 대조)

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 모두 읽음 | `notifications-screen.tsx:39` `READ_ALL_LABEL` 보조 글라스 버튼, 읽을 게 없으면 비활성, `POST me/notifications/read` | 머리 오른쪽 같은 글라스 알약, `data.unread == 0` 이면 비활성. fo 는 `{all: true}`, 여기는 Bot 알림만 보여서 안 읽은 Bot 알림 id 를 보내요 |
| 예약 켜기·끄기·삭제 실패 | `constants.ts:201-202` 토스트 `바꾸지 못했어요. 잠시 뒤에 다시 해 주세요.` / `삭제하지 못했어요. 잠시 뒤에 다시 해 주세요.` | 같은 문구, 같은 토스트(2.5초). 목록은 낙관적으로 빠졌다가 실패하면 돌아와요 |
| 알림 로딩 | `NOTIFICATION_SKELETON`: 6줄, 앞 44 둥근 15, 줄 35%×12 · 90%×16, 가로 20 세로 12, 간격 12 · 8, 색 `fill2`, 반경 8 | 같은 치수. 자료 목록 스켈레톤처럼 `breathe` 로 깜빡여요(fo `Skeleton` 은 정지) |
| 자료 로딩 | `MATERIALS_SKELETON_LAYOUT` | 이미 스켈레톤이에요(`components/materials-list.contract`) |
| 미리보기 카드 | `bot-home-preview.tsx`, `BOT_HOME_PREVIEW_LAYOUT` 마스코트 64, 폭 300, 안쪽 20, 간격 16 · 12, 반경 xl 28, 이름 `h3` 2줄, 시간 `c1 t3`, 줄 `b2` 5줄 | `contextPreview` 행. 같은 값 |
