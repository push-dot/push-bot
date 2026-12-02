# Bot 탭

Bot 홈, 알림, 새 Bot, Bot 프로필(색·허용 사이트·예약 시트, 회사 목록). 채팅 화면은 `screens/chat` 몫이고, 이 탭은 `/bots/:id` 라우트로 밀어 넣기만 해요.

| 화면 | 라우트 | 파일 |
|---|---|---|
| Bot 홈(목록, 검색, 행 메뉴, 라이브 폴링) | `/` | `screens/bots/home.contract` |
| 알림(`GET me/notifications?source=bot`) | `/notifications` | `screens/bots/notifications.contract` |
| 새 Bot(공고 검색, 링크 미리보기, 색, 한도) | `/new` (시트) | `screens/bots/new-bot.contract` |
| Bot 프로필, 회사 목록 | `/bots/:id/profile`, `/bots/:id/companies` | `screens/bots/profile.contract` |
| 색, 허용한 사이트, 예약한 일 | `/bots/:id/color`, `/allowed`, `/schedules` (시트) | `screens/bots/sheets.contract` |
| 마스코트 | | `screens/bots/mascot.contract` |

데이터는 `data/api/bots.ts`(요청), `data/bots-sources.ts`(Contract 소스), `domain/bots/*`(순수 함수와 문구)에 있어요. 문구는 fo-mobile `features/bots/constants.ts`(9d2047a4) 그대로예요. 공고 열기는 `data/links.ts` 의 `postingLinks` 하나를 써요.

테스트는 `bun test`(domain, data)와 `bun exact.mjs test web screens/bots/<home|profile|new-bot|poll>.test.contract` 예요. `poll` 은 가짜 `fetch` 로 실제 데이터 계층을 거쳐 3초 폴링을 확인해요.

## fo-mobile과 비교

fo-mobile은 네이티브 모듈(unistyles, expo-glass-effect)이 필요한 dev client라 web으로 띄울 수 없어요. 그래서 같은 화면의 코드와 토큰 값을 줄 단위로 맞춰 봤어요. 오른쪽 열이 push-bot이에요.

### Bot 홈

| 항목 | fo-mobile (`features/bots/components/home`) | push-bot |
|---|---|---|
| 머리 높이, 둥근 버튼 | `HOME_CHROME.regular.header` 60, `control` 44 | 머리 `min-height=60`, 버튼 `padding=10` + 24 아이콘 = 44 |
| 히어로 | 마스코트 96, 이름 17/24 `700`, 읽지 않음 점 8 | 같음 (`h3` 17/24, 점 8) |
| 행 | 마스코트 52, `rowGap` 14, 가로 20, 세로 10, 최소 높이 76 | 같음 (콘텐츠 56 + 세로 패딩 20 = 76) |
| 이름, 시간 | 16/22 `700`, 12/16 `t3` | 같음 (`1rem`/`1.375rem`, `c2`) |
| 마지막 줄 | 14/20 `t3`, 2줄 | 같음 (`0.875rem`/`1.25rem`, `line-clamp=2`) |
| 색 | `t1`, `t3`, `bg`, `ac` | `push.t1`, `push.t3`, `push.bg`, `push.ac` |
| 마스코트 상태 | help > done > work > think > idle | 같은 순서 (`domain/bots/bot.ts`, 테스트로 고정) |
| 폴링 | 실행 중인 Bot이 있으면 3초 | 같음 (`task poll when active and data.pollMs > 0`) |
| 행 메뉴 | 프로필 · 찾기 · 읽음 · 알림 · 삭제, Push Bot은 찾기·읽음 | 같음, 문구 그대로 |

### 다르게 그린 곳

| 곳 | 이유 |
|---|---|
| 머리 왼쪽이 아바타 대신 알림 종 | 계획서 M3. 계정은 하단 `나` 탭이 맡아요. |
| 폴더(자료) 버튼 없음 | `자료함` 이 하단 탭이에요. |
| 글라스 대신 `push.fill` | Exact 에는 iOS 글라스가 없어요. 라이트·다크에서 둘 다 보이는 가장 가까운 토큰이에요. |
| 마스코트가 움직이지 않음 | 정적 SVG 로 옮겼어요. 몸 흔들기, 눈 깜빡임, 점 깜빡임, 반짝임은 아직 안 옮겼어요. |
| 검색 막대 늘어나는 애니메이션 없음 | 누르면 바로 입력창으로 바뀌어요. |
| 행 메뉴가 UIMenu 미리보기 없이 팝오버 | Exact `contextmenu` 가 팝오버를 그려요. |
| 시트가 Exact modal 라우트 | fo-mobile 의 `ios-sheet` 대신 플랫폼의 시트예요. |
| Push Bot 마스코트 색이 토큰 | 라이트 `#16191D`, `#D9DDE2`, `#4B525C` 를 `push.t1`, `push.fill2`, `push.t2` 로 맞췄어요. 접힌 모서리 색은 `#E9EBEE`(라이트)로 조금 달라요. |
| 낙관적 갱신은 프로필의 알림 스위치와 색 시트 | 홈 목록은 쓰기가 끝나면 다시 읽어요(보통 한 번의 왕복). |

## 스크린샷

라이트, 다크, 새 Bot 흐름이에요(390×900, Exact web 호스트). 같은 상태의 fo-mobile 스크린샷은 위 사정으로 못 찍었고, 위 표가 대신해요.

| 홈 (라이트) | 홈 (다크) | 프로필 | 알림 |
|---|---|---|---|
| ![](bots/light-home.png) | ![](bots/dark-home.png) | ![](bots/light-profile.png) | ![](bots/light-notifications.png) |

| 새 Bot | 공고 검색 | 한도 | 예약 |
|---|---|---|---|
| ![](bots/new-empty.png) | ![](bots/new-search.png) | ![](bots/new-limit.png) | ![](bots/light-schedules.png) |
