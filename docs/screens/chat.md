# 채팅

`/bots/:botId` 채팅 화면이에요. 스레드, 입력창, 대화 기록, 대화 안 찾기, 대화 지우기, 송신·따라가기·이어받기·중지를 한 화면이 맡아요.

| 무엇 | 파일 |
|---|---|
| 화면(머리, 스레드, 상태 줄, 입력창, 메뉴, 지우기 확인) | `screens/chat/chat.contract` |
| 말풍선, 블록, 표, 출처, 알림, 파일, Bot 카드 | `screens/chat/bubbles.contract` |
| 데이터 모양 | `screens/chat/shapes.contract` |
| Contract 소스 | `screens/chat/sources.ts` |
| 채팅 세션(봇마다 상태, 스트림 열기, 대화 기록 페이지) | `data/chat-session.ts` |
| 요청 | `data/api/chat.ts` |
| 대화 기록 → 상태, 말풍선 블록, 화면 행 | `domain/chat/transcript.ts`, `bot-text.ts`, `thread.ts`, `header.ts` |

## 흐름

화면은 `chatThread(botId, step)` 하나로 스트림을 받아요. `step` 이 바뀔 때마다 세션이 마지막 액션이 남긴 일을 해요.

| 언제 | 세션이 하는 일 | 화면이 `step` 을 올리는 때 |
|---|---|---|
| 열 때 (`step` 0) | `GET bots/:id/transcript` 를 같은 reducer로 다시 그려요. 마지막 턴이 실패·중지되지 않았고 열린 카드가 있으면 그 카드에 답할 수 있어요(fo-mobile `restoreBotTurns`). `live` 가 있으면 `GET stream?after=lastSeq` 로 따라가요 | 화면이 열릴 때 |
| 보낼 때 | `chatSend` 가 사용자 말풍선을 바로 넣고 자료함의 `attachmentStage.take(botId)` 를 본문에 붙여요. 다음 `step` 에서 `POST messages/stream` 을 열어요 | `chatSend` 가 끝난 뒤 |
| 끊겼을 때 | `link.phase` 가 `resume` 이에요. `refresh` 면 `renewToken()` 뒤에, 아니면 `freshToken()` 뒤에 `GET stream?after=seq` | 1·2·4초 뒤(401은 바로). 지연은 `task` 넷이 나눠 맡아요(Contract `after` 는 숫자 상수만 받아요). `tests/chat-resume-delays.test.ts` 가 `RESUME_DELAYS_MS` 마다 task 가 있는지 확인해요 |
| 출처 없이 끝났을 때 | push-be 의 실시간 `done` 프레임에는 `sources` 가 없어요. `view.reread` 가 켜지면 다음 `step` 에서 대화 기록 첫 페이지를 읽어 그 턴의 출처만 답에 붙여요 | 1ms 뒤 |
| 204를 받았을 때 | `link.phase` 가 `reload` 예요. 대화 기록 첫 페이지를 다시 읽어요 | 1ms 뒤 |
| 중지 | `chatStop` 이 `POST stream/cancel` 뒤 `stopped` 를 넣어요 | 중지가 끝난 뒤(열린 스트림을 놓아요) |
| 지우기 | `DELETE bots/:id/transcript` 뒤 세션을 비워요 | 지운 뒤 |

화면은 스트림 답과 `chatSend`·`chatStop`·`chatClear` 의 답 가운데 `version` 이 큰 것을 그려요. 그래서 보낸 말풍선은 첫 프레임 전에도 보여요.

이전 페이지는 `chatOlder(botId, epoch, pages, want)` 가 따로 읽어요. 스트림을 다시 열지 않으려고 나눴어요. 목록이 위 끝에 닿으면(`reachstart`) `pages` 를 올리고, `want`(찾기의 현재 결과나 `?at=` 의 메시지 id)가 있으면 그 메시지가 나올 때까지 더 읽은 뒤 그 행으로 스크롤해요. 없는 메시지면 `WANT_PAGES`(20) 쪽을 더 읽고 멈춰요. 대화 기록을 다시 읽으면 이전 페이지도 처음부터 다시 읽어요(fo-mobile `restore`). 찾기의 `n/총` 은 서버가 보낸 결과 수(최대 200)로 세요.

## fo-mobile과 비교

fo-mobile은 네이티브 모듈이 필요한 dev client라 web으로 띄울 수 없어요(Bot 탭 PR과 같은 사정). 그래서 같은 화면의 코드와 토큰 값을 맞춰 봤어요. 기준은 fo-mobile `9d2047a4` 의 `src/features/chat` 이에요.

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 스레드 여백 | `BotChatList` 가로 `spacing[5]` 20, 위 `spacing[4]` 16, 행 사이 `BUBBLE_GAP` 18 | `padding="16px 20px 0"`, 행마다 `margin-bottom=18` |
| 사용자 말풍선 | `bubbleFill`, 패딩 11/15, 모서리 `radius.lg` 20 · 오른쪽 아래 `xs` 6, 글자 `b1` 줄 23, 최대 폭 82% | `push.bubbleFill`, `padding="11px 15px"`, 20 · 6, `b1` `line-height` 23px, `max-width="82%"` |
| Bot 말풍선 | `colors.fill`, 패딩 11/15, 20 · 왼쪽 아래 6, 블록 간격 6, 최대 폭 88% | `push.fill`, 같은 패딩·모서리, `gap=6`, `max-width="88%"` |
| 블록 | `splitBotText`: 제목(`h3` 700 / `b2` 600), 문단 `b1`, 목록 점 6·간격 13, 번호 목록, `>` 보조 줄 14/20 `t3`, 링크 줄 밑줄 | `domain/chat/bot-text.ts` 가 같은 정규식으로 나눠요. 크기·색 같음 |
| 인라인 | `**굵게**` 700, `[이름](/경로)` `ac` 600 | 같음(`text` 안의 `text` 런, 링크는 `href`) |
| 표 | `MdTable`: 머리 `c1` 600 `t3`, 본문 14/20, 행 세로 6, 열 오른쪽 14, 행 사이 `line` 1px, 마지막 행 선 없음 | 같은 값. 열 폭은 fo-mobile `tableColumns` 를 옮긴 `domain/chat/table-columns.ts` 가 나눠요(아래 "크레딧 배너·불빛·자료 읽기·기다림·표 열 폭" 절) |
| 출처 | `출처:` 14/20 `t2`, 제목 14/20 밑줄, 가로 10·세로 6 | 같음. 누르면 `/materials/:kind/:id` |
| 알림·오류 | 중지 문구 `stopResumable`/`stopDropped`, 오류 코드별 문구, 실패한 도구 줄 | 같은 문구(`domain/chat/thread.ts`) |
| 상태 줄 | 마스코트 24, 간격 10, 최소 높이 40, `b2` 600 `t2`(도움 요청은 `orange`), 대기열 `· 앞에 작업 N개` | 같음. 마스코트는 상태(`think`/`work`/`idle`/`help`)대로 움직여요 |
| 머리 | 글라스 둥근 버튼 44(뒤로, 더 보기), 가운데 글라스 알약: 마스코트 32 + 이름 `b1` 700, 최대 폭 210, 왼쪽 6·오른쪽 14 | 같음(`backgroundMaterial="glass"`, `push.shadow.glass`) |
| 더 보기 메뉴 | 프로필 보기 · 채팅에서 찾기 · 대화 지우기(Push Bot), 회사 Bot은 삭제 | 같음. 삭제 확인 `<이름> Bot을 삭제할까요?` |
| 실행 중 보내기 | `enqueue`: 대기 행(시계, 14/20 `t2`, 모서리 14), 실행이 끝나면 `flush` 로 하나씩 | 같음(`chatSend` 가 쌓고, `flushable` 이면 `chatFlush`). 중지 뒤에는 바로 보내지 않아요 |
| 중지 | "중지하는 중", 409는 중지 완료, 403은 `CHAT_STOP_FORBIDDEN`, 누르는 중 다시 누르기 막음 | 같음 |
| 연결 끊김 | 기본 문구 + `연결이 끊겼어요` | `작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?` |
| 지우기 확인 | `Push Bot과 나눈 대화를 지울까요?` 와 본문, 지우기/취소, 실패하면 `잠시 뒤에 다시 해 주세요.` | 같음, `dialog role="alertdialog"` 에 제목을 글자로도 그려요 |
| 찾기 막대 | 글라스 칸 44, 돋보기 18, `b1`, `n/총` `c1` 700 `t3`, 이전·다음, 닫기 | 같음 |
| 입력창 | 글라스 알약(패딩 4, 둥글기 26), 원 36 버튼: `+` · `@` · 보내기(`ac`, 없으면 `fill2`) / 중지(`t1` 원 안 11×11 모서리 3), 글자 `h3` 400 | 같음 |
| 빈 채팅 | 인사 말풍선(`onboardingGreeting`), 빠른 시작 줄 | 같은 인사. 빠른 시작은 자리만 |
| 스크롤 | 열면 맨 아래, 맨 아래에 있으면 새 글을 따라가요, 위 끝에서 이전 페이지 | `scroll-start="end"`, `scrollFollowEnd=true`, `reachstart` |

### 다르게 그린 곳과 이번 범위 밖

| 곳 | 이유 |
|---|---|
| A2UI 카드 | `SurfaceRow` 가 `components/a2ui` 의 `A2uiSurface` 로 그려요. 답은 fo-mobile 처럼 누르는 즉시 닫고, 202 면 따라가고, 거절이면 다시 열고 오류 항목을 보여 줘요(`components/a2ui/README.md`). 카드의 로컬 동작은 `send`, `openPlan`, `openDocument`, `openReview`(검토 시트), `share`(문서 PDF 공유)를 처리해요 |
| 빠른 시작, @멘션 | 계획서 M6(W6-1). `@` 버튼과 "빠른 시작" 줄은 자리만 있어요. 파일·결과 파일·문서 검토·되돌리기는 아래 "파일과 문서 검토" 절이에요 |
| 첨부 칩이 사용자 말풍선에 남는 것 | `ChatItem` 의 `user` 에 첨부가 없어서 입력창 위 칩까지만 보여요 |
| 이어받기 횟수 | fo-mobile은 한 번 다시 붙고 transport가 이어요. 여기는 #4에서 정한 1·2·4초 3회예요 |
| A2UI 답하기 | M5 범위예요 |

### 다듬은 곳: fo-mobile 코드와 토큰 대조

기준은 fo-mobile `9d2047a4` 의 `src/features/chat` 이에요. 같은 번호로 코드를 따라 읽을 수 있게 파일을 적었어요.

| 항목 | fo-mobile (파일) | push-bot |
|---|---|---|
| 동의 시트 열기 | 보낸 글을 서버가 `403 CONSENT_REQUIRED` 로 거절하면 `failRun` 이 그 글을 붙잡고 `askConsent` (`hooks.ts`). 푸시 Bot을 열 때 `me/consents.referenceData == false` 면 방문마다 한 번 물어요 (`components/consent-sheet.tsx`) | 스트림 거절의 본문 코드를 읽고(`data/stream/exact-stream.ts`) 세션이 글을 붙잡아요(`data/chat-session.ts` `consent`). 푸시 Bot은 `chatConsent` 가 `GET me/consents` 를 읽어 한 번 물어요 |
| 동의 시트 모양 | `consent-sheet-screen.tsx`: 제목 `h2`, 본문 `b2` `t2`, `자세히 보기` `c1` 600 밑줄(개인정보 동의, 시트 위에 쌓여요), 필수라서 `나중에` 없음, 버튼 `동의하고 시작하기` | 라우트 시트 `/bots/:botId/consent`(`screens/chat/consent-sheet.contract`): 같은 제목·본문·링크·버튼(`push.ac` 알약, `h3` `push.onFill`). `자세히 보기` 뒤로 가면 시트가 그대로 있어요 |
| 동의하고 시작하기 | `grantReferenceAccess`: `PUT me/consents {referenceData: true}` 뒤 `me/settings {allowAiReadMyFiles: true}`, 되면 붙잡은 글을 다시 보내요(`releaseConsent`). 안 되면 알림 | `data/api/auth.ts grantReference` 가 같은 두 요청. 다시 보낼 때 말풍선을 또 만들지 않아요. 안 되면 시트에 `동의를 바꾸지 못했어요. 잠시 뒤에 다시 해 주세요.` 를 띄우고 글은 붙잡아 둬서 다시 누를 수 있어요 |
| 시트를 닫으면 | `dismissConsent` 는 `open=false` 만 해요. 붙잡은 글은 남고 나중에 동의하면 같이 나가요 | 같음: 글을 버리지 않아요. 닫은 뒤 새로 보내면 글은 대기열에 쌓이고 시트가 다시 열려요 |
| QUEUE_BUSY 문구 | `queue-busy.ts`: 남은 초가 있으면 `지금 요청이 많아요. N초 뒤에 다시 보내 주세요.`, `BILLING_LOCKED` 면 `결제 정보를 정리하고 있어요. …`, 없으면 `지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.`. 초는 `details.retryAfterSec`, 없으면 `Retry-After` 헤더(`client.ts queueBusy`) | `domain/chat/thread.ts errorText` 가 같은 세 문구를 만들어요. 초는 본문의 `details.retryAfterSec`, 없으면 `Retry-After`. 올림해요 |
| 찾기 단어 강조 | `find.ts splitMarks`(대소문자 무시, 글자 사이 `WORD_JOINER` 허용), `marked.tsx`: 일치한 단어 뒤에 `acSoft`, 현재 결과는 `ac` 바탕에 `onAccent` 글자, 모서리 4(`MARK_RADIUS`). 현재 결과는 `hitOf`(서버 목록은 최신순이라 `총수 - 1 - 앞선 수`) | `domain/chat/marks.ts` 가 같은 정규식과 `hitOrdinal` 로 말, 굵은 글, 링크, 표 칸의 글자를 나눠요. 뷰는 `acSoft` / `ac` + `onFill` 글자, 모서리 4. 말풍선 테두리는 그대로 둬서 현재 말풍선을 찾기 쉬워요 |
| 실행 경과 시간 | `status-line.ts formatElapsed`: `12초`, `1분 5초`. `status-line-row.tsx`: 본문 옆 `c1` `t3`, 간격 `spacing[2]` 8, 숫자 폭 고정, 1초(`STATUS_TICK_MS`)마다 갱신. 멈추는 중에는 없어요 | `elapsedText` 가 같은 글자를 만들고 `StatusTail` 이 `c1` `t3`, 간격 8, `tabular-nums`. 1초 `task` 는 이 작은 컴포넌트 안에만 있어서 화면 전체가 다시 그려지지 않아요. 멈추는 중에는 없어요 |
| 새 메시지 알약 | `new-messages-pill.tsx`: 글라스 알약 높이 40, 가로 `spacing[4]` 16, 모서리 pill, 테두리 `line` 1px, 아래 화살표 18 + `c1` 600 14px `새 메시지 N개`, 아래 `spacing[3]` 12. 끝에서 벗어난 동안 온 봇 말풍선만 세요(`useUnseen`: 마지막으로 본 id 뒤만) | `scroll=moved` 의 끝 판정(`scrollHeight - scrollTop - clientHeight > 1`)과 마지막으로 본 행 id 뒤의 봇 행만 세요. 위에 붙는 옛 페이지는 세지 않아요. 누르면 끝으로 가요 |
| 말풍선 등장 | `motion.tsx`·`appear.ts`·`APPEAR`: 말풍선 400ms, 아래에서 18, 크기 0.94, 곡선 `BUBBLE` (0.2, 0.9, 0.25, 1.15), 기준점 오른쪽 아래. 다른 줄(카드·파일)은 300ms, 10 위로, `ease-out`. 연 뒤에 온 줄만(`row.live`), 한 번만(`played`) | `bubbleIn`·`rowIn` 키프레임으로 같은 값. 연 뒤에 온 줄만 `live`(`known` 에 없는 id). `ChatRowView` 가 만들어질 때 `live` 를 `fresh` 로 한 번 읽고, `ChatScreen` 의 `played` 가 바로 그 줄을 적어서, 가상 목록이 내렸다 다시 만든 줄은 움직이지 않아요. 동작 줄이기(`exactViewport().prefersReducedMotion`)면 움직이지 않아요(fo-mobile `playAppear` 의 `reduce`) |

| 스크린샷 | 라이트 | 다크 |
|---|---|---|
| 동의 시트 | ![](chat/light-consent.png) | ![](chat/dark-consent.png) |
| 찾기 단어 강조 (현재 결과 `ac`) | ![](chat/light-find-marks.png) | ![](chat/dark-find-marks.png) |
| 실행 경과 시간(12초) | ![](chat/light-elapsed.png) | |
| QUEUE_BUSY 12초 | ![](chat/light-busy.png) | |
| 새 메시지 알약 | ![](chat/light-new-pill.png) | |
| 말풍선 등장 60ms 지점 | ![](chat/light-appear-60ms.png) | |

## 스크린샷

390×844, Exact web 호스트, 로컬 가짜 push-be(대화 기록과 따라가기 스트림)로 찍었어요.

| 스레드 (라이트) | 스레드 (다크) | 실행 중 | 빈 채팅 |
|---|---|---|---|
| ![](chat/light-thread.png) | ![](chat/dark-thread.png) | ![](chat/light-running.png) | ![](chat/light-empty.png) |

| `+` 자료 고르기 | 더 보기 메뉴 | 찾기 |
|---|---|---|
| ![](chat-materials/light-pick.png) | ![](chat/light-menu.png) | ![](chat/light-find.png) |

## 빠른 시작과 @멘션

fo-mobile `9d2047a4` 의 `features/chat` 안 `quick-start`(시트·전체 보기)와 `mention-popover` 를 옮겼어요. 빈 채팅의 입력창 위에 칩이 뜨고, 칩을 누르면 시트가 열려요. 입력창의 `@` 는 북마크 공고·올린 서류·내 링크를 골라 붙여요.

| 조각 | 위치 |
|---|---|
| 칩·시트·전체 보기 뷰 | `screens/chat/quick.contract` (`QuickChips`, `QuickStartSheet`) |
| 라우트 | `/bots/:botId/quick/:qs` (시트), `/bots/:botId/quick/:qs/all` (전체 보기). 둘 다 `modal` |
| 칩 목록·행·첫 메시지·@ 규칙 | `domain/quick-start` (순수 TS, 단위 테스트) |
| 목록 읽기 | `data/api/quick-start.ts`, `data/quick-start.ts` |
| 소스 | `chatChips`, `chatQuick`, `chatQuickStart`, `chatMentions`, `chatMention` (`screens/chat/sources.ts`) |

흐름은 이래요. 칩을 누르면 `quickStart` 라우트가 열리고 `chatQuick(botId, key)` 가 그 키의 목록을 읽어요. 보내기를 누르면 `chatQuickStart` 가 첫 메시지와 `intent`(와 문서 첨부)를 `chats.send` 로 열린 채팅에 보내고 시트를 닫아요. 채팅은 다시 보이는 순간 `step` 을 올려 그 실행을 이어 받아요(`away` → `comeBack`). 마감 임박 칩만 시트 없이 바로 보내요(fo-mobile `instant`).

| 키 | 읽는 API (survey 20번) | 첫 메시지의 intent |
|---|---|---|
| gap · fit | `GET me/bookmarks`, `me/posting-views` (둘째 칸 "최근 본 공고") | `gaps` · `fit` |
| boost | `GET me/bookmarks`, `sources?kind=UPLOAD&limit=100`(올릴 서류: 올린 파일, fo-mobile `loadChatDocs` 와 같아요), 허브는 `documents?kind=HUB_PROFILE` | `boost` + 문서 첨부 |
| status | `GET applications` (진행 중 / 전체) | `applications` |
| reply | `GET me/offers?box=received` (SENT·READ만) | `offer_reply` |
| coffee | `GET me/follows` | `coffee_chat` |
| hub | `GET me/profile` (경력·기술 개수) | `hub_profile` + 허브 문서 |
| link · match · calendar · exp · post | 읽는 목록 없음 | `match_posting` · `find_postings` · `calendar` · `experience` · `career_post` |
| @멘션 | `GET me/bookmarks?limit=20`, `sources?kind=UPLOAD&limit=100`, `me/links?limit=100` (30초 동안 다시 쓰고, 로그인이 바뀌면 비워요. 하나가 실패하면 그 묶음만 빠지고, 셋 다 실패하면 목록을 닫고 다음 입력에 다시 읽어요) | 제목만 들어가요(공고는 첨부 칩도, #14) |

### fo-mobile과 비교

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 칩 | `GlassPressable` 높이 52, 3D 아이콘 30, 안쪽 왼 12·오른 20, 간격 8, 글자 `b2` 600, 가로 스크롤 | `backgroundMaterial="glass"` 높이 52 알약, 같은 아이콘 30·안쪽·간격, `b2` 600. 아이콘은 design-system `qs-*.svg` 를 `assets/icons` 로 복사 |
| 칩 줄 | 가로 패딩 `spacing[4]` 16, 위아래 그림자 여유 16 | `padding="16px 16px"`, 바깥 `margin="0 -12px"` |
| 시트 머리 | `h2` 제목, `b2` `t3` 설명, 사이 `spacing[1]` 4, 본문 간격 `spacing[3]` 12 | 같음, 닫기 44 버튼은 자료함 시트와 같은 `thin` 재질 |
| 목록 행 | 로고 44(상태 40), 간격 12, 최소 높이 58(상태 56), 위줄 `c1` 600 `t3`, 제목 `b1` 700, 부제 `c1` `t3`, 배지 `c2` 700(최소 높이 22, 가로 7) 오른쪽 | 같은 값. 제안 답장 행은 본문 `b2` `t2` 한 줄과 위아래 12 |
| 고르기 | `PICK_LAYOUT`: 한 개는 동그라미 22(고르면 `ac` 링 7 · 구멍 8), 여러 개는 네모 22 · 모서리 7 · `ac` 채움 + 체크 13 | 같은 값(web은 테두리가 폭 밖이라 폭에서 뺐어요) |
| 칸 나누기 | `SegmentedControl` | `fill` 알약 안 두 칸, 고른 칸은 `bg` |
| 서류·공고 고르기 | `PickerRow`(`bg2`, `radius.card`, `c2` 600 `t3` + `b2` 700) | 같음 |
| 행 수 | `RecentList` 3개 + "전체 보기" `b2` `t3` | 같음. 누르면 `/all` 로 바뀌어 모두 보여요 |
| 조건 칩(match) | `Chip` 알약 + `조건 추가`(`fill`), 스위치 "적합도 7점 이상인 공고만" | 같은 글과 알약. 스위치는 51×31 |
| 캘린더 | 할 일 4개 알약, 높이 48, 고르면 `acSoft` + `ac` 1.5 테두리 | 같음 |
| 읽기 실패 | 닫았다가 다시 열라는 문구 | "불러오지 못했어요." 와 "다시 시도" 버튼(홈·사용 내역과 같게). 닫았다가 다시 여는 안내는 뺐어요 |
| 보내기 버튼 | 시트 아래 `Button`(`ac`) | `ac` 알약 `h3`, 못 보낼 때 `fill2` |
| 멘션 목록 | 카드 `bg`·`line` 1·`shadow.pop`·모서리 26, 안쪽 8, 묶음 `북마크 공고`·`마이 › 서류`·`내 링크`, 그룹 제목 `c2` 700 `t3` 9/10/5, 빈 묶음은 숨겨요 | 같은 값 |
| 멘션 행 | 안쪽 10, 공고만 로고 36(모서리 4, 회사 색), 제목 `b2` 600, 부제 `c2` `t3`, 한 줄. 서류 부제 `<n분 전> · <n>KB`(Bot이 만든 건 `Bot으로 만듦 · <n분 전>`), 링크 부제 `<종류> · <주소>` | 같음. 모서리는 `radiusSm` |
| 검색 | `searchHangul`: 같음·앞부분·포함, 초성(`ㅋㅋㅇ`), 자모(`칵`), 영문 자판(`zkzkdh`) 순 | 같은 순서(`domain/hangul-search.ts`, `es-hangul` 2.4.0) |
| 첫 항목 | 검색어가 있으면 첫 행을 `fill` 로 칠하고 부제를 700으로 | 같음 |
| 비었을 때 | “<검색어>”에 맞는 항목이 없어요 | 같은 문구 |
| 고르면 | 글 끝 `@검색어` 를 `@제목 ` 으로 바꿔요 | 같음. 공고만 #14 대로 첨부 칩(`posting`)으로도 올려요 |
| `@` 버튼 | 글 끝에 `@` 를 붙이고(앞이 공백이 아니면 공백도) 목록을 열어요 | 같음 |

### 옮기지 않은 것, 다르게 한 것

| 항목 | 이유 |
|---|---|
| 추천 프로필(코피챗의 "허브 추천" 칸) | owner 결정으로 뺐어요 |
| 캘린더 일정 목록 | fo-mobile 도 `QS_DATA.calendar` 가 빈 목록이라 머리글은 "이번 주 0건" 이에요. 같은 값을 그려요 |
| 시트 모양 | fo-mobile 은 네이티브 시트예요. 여기는 자료함 시트와 같은 `modal` 라우트예요 |
| 새 채팅 열기 | fo-mobile 은 `useStartChat` 으로 채팅을 열어 보내요. 여기는 이미 열린 채팅에 보내요 |
| 칩이 뜨는 때 | 빈 채팅이고 입력이 없을 때만이에요(이전 PR이 정한 자리) |

### 스크린샷

390×844, Exact web 호스트, 테스트의 가짜 push-be(`screenshot` 단계)로 찍었어요. fo-mobile은 네이티브 모듈 dev client라 web으로 띄울 수 없어서 위 표처럼 코드·토큰으로 맞춰 봤어요.

| 칩 (라이트) | 시트 (라이트) | 전체 보기 | 지원 현황 |
|---|---|---|---|
| ![](chat/light-quick-chips.png) | ![](chat/light-quick-sheet.png) | ![](chat/light-quick-all.png) | ![](chat/light-quick-status.png) |

| 칩 (다크) | 시트 (다크) | @멘션 (라이트) | @멘션 (다크) |
|---|---|---|---|
| ![](chat/dark-quick-chips.png) | ![](chat/dark-quick-sheet.png) | ![](chat/light-mention.png) | ![](chat/dark-mention.png) |

## 자료 고르기, 카드의 바꾸기·공고·프로필 전환 (차이 조사 7·8·10)

fo-mobile `9d2047a4` 의 `screens/chat/material-picker-screen.tsx`, `features/chat/hooks.ts` `useMaterialChange`·`useSurfaceActions`·`useCopiedLink`, `utils/mention-groups.ts`·`mentions.ts` 를 옮겼어요.

| 무엇 | 동작 | 파일 |
|---|---|---|
| `+` 자료 고르기 | `/bots/:botId/pick` 시트. 서류(올린 파일)·북마크 두 묶음을 `선택`/`선택됨` 으로 여러 개 고르고 `n개 추가` 하면 제목들이 `, ` 로 이어져 입력창 끝에 붙어요. `다른 곳에서` 의 `파일에서 고르기` 는 초안의 파일 하나로 두고, `링크 붙여넣기` 는 주소 칸으로 바뀌어 `넣기` 로 붙여요 | `screens/chat/material-pick.contract`, `domain/quick-start/picker.ts` |
| 카드의 `변경`(`change`) | `/bots/:botId/change/:step` 시트. `어떤 자료로 바꿀까요?` 아래 자료 이름, `내 서류에서`·`북마크한 공고에서`(최근 3개, 넘으면 `전체 보기` → 자료 고르기), `파일에서 고르기`, `링크 붙여넣기`(`링크를 붙여넣어 주세요`, `넣기`). 고른 이름이 입력창 끝에 붙어요 | `screens/chat/change.contract`, `changeView` |
| 카드의 공고(`open_posting`) | Push 앱 `push://postings/:id`, 안 열리면 웹 페이지(`data/links.ts` `postingLinks`, 봇 프로필의 공고 행과 같아요) | `chat.contract` `afterPostingLink` |
| 카드의 `지원용 프로필로`(`convert`) | fo-mobile처럼 시트 없이 `POST documents/:id/profile` 을 보내고, 만든 서류를 열어요. 실패하면 `지원용 프로필을 만들지 못했어요` / `잠시 뒤에 다시 해 주세요.` | `chat.contract` `afterConvert`, `data/api/chat.ts` `convertToProfile` |
| 링크 시트의 `복사한 링크` | 칩을 누르는 순간 클립보드를 읽어 주소 하나면 `acSoft` 카드로 보여 주고, 누르면 칸에 넣어요. 칸이 비어 있으면 보낼 때 그 주소를 써요(fo-mobile `startLink`) | `data/clipboard.ts`, `quick.contract` |

시트가 고른 글은 `draftInbox` 에 두고, 채팅이 다시 보일 때(`afterSheet`) `chatDraftTake` 가 입력창 끝에 이어 붙여요(fo-mobile `appendDraftText`, 앞 글과 공백 하나).

### fo-mobile 코드·토큰 대조 (9d2047a4)

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 자료 고르기 머리 | `Sheet` 제목 `자료 고르기` `h3` 가운데, 아래 `Button` 액션 | `h3` 600 가운데, 닫기 44 `thin`, 아래 `ac` 알약 `h3`(못 누를 때 `fill2` · `t4`) |
| 묶음 제목 | `GroupTitle`: `c1` 700 `t3` + 개수, 간격 6, 위 18 · 아래 6 · 가로 20 | 같은 값 |
| 고르기 행 | `MaterialPickRow`: 최소 높이 68, 위아래 10 · 왼 20 · 오른 16, 간격 12, 제목 `b1` 600(줄 높이 21), 메타 `c1` `t3`, 글 간격 2 | 같은 값 |
| `선택` 알약 | 최소 높이 34, 모서리 `chip` 17, 가로 13, `fill`, 고르면 `fill2` + `c1` 700 `ac` `선택됨` | 같은 값 |
| `다른 곳에서` 행 | `MaterialNavRow`: 최소 높이 56, 위아래 10 · 왼 20 · 오른 16, `b1` 600, 꺾쇠 16 `t3` | 같은 값(`symbol:forward-chevron`) |
| 서류 메타 | `docMeta`: `<n>KB`(1MB 넘으면 `<n.n>MB`) · `<월> <일>` | 같음 |
| 공고 메타 | `postingMeta`: 지역 · `경력 3–5년`(신입은 `신입`) · `D-n`(당일 `D-Day`, 지나면 `마감`) | 같음 |
| 바꾸기 시트 | `ChoiceSheet`: 제목 `h3` 600 가운데(머리 52), 메시지 `b2` `t2` 가로 4 · 아래 2, 행 최소 높이 50 · 가로 4 · 사이 6 · 아래 `line` 1(마지막 빼고), 글 `h3` 400, 부제 `c1` `t3`, 꺾쇠 `›` `b2` `t3` | 같은 값 |
| 바꾸기 목록 | `MATERIAL_RECENT` 3개 + `전체 보기`(꺾쇠) → 자료 고르기, 비면 `올린 서류가 아직 없어요` / `북마크한 공고가 아직 없어요` | 같음 |
| 복사한 링크 | `LinkInput`: `acSoft`, 모서리 `md` 16, 위아래 12 · 가로 16, 간격 12, 복사 아이콘 18 `t1`, `c2` 700 `복사한 링크` + `b2` 주소 한 줄(스킴 뺌), 오른쪽 `b2` 700 `붙여넣기`. 칸과 같은 주소면 숨겨요 | 같은 값(`symbol:copy`) |

### 다르게 한 것

| 곳 | 이유 |
|---|---|
| 클립보드 읽는 때 | fo-mobile 은 링크 시트가 열릴 때 읽어요. Exact 는 사람이 누른 동작에서만 클립보드를 읽게 해서(`person-required`), 시트를 여는 `공고 링크` 칩 누름에서 읽어요. iOS 붙여넣기 허용 묻기는 같은 때 떠요 |
| `+` 메뉴 | 이전 PR 의 `자료함에서 첨부`·`파일에서 고르기` 메뉴를 fo-mobile 처럼 자료 고르기 시트로 바꿨어요. 자료함에서 서류를 보내는 길(`보내기` → Bot 고르기)은 그대로예요 |
| 시트 모양 | fo-mobile 은 내용 높이의 네이티브 시트예요. 여기는 다른 채팅 시트와 같은 `modal` 라우트라 화면 높이를 다 써요 |
| 바꾸기를 띄우는 때 | fo-mobile 은 기다리는 카드에 자료 행이 있을 때만 목록을 미리 읽어요. 여기는 시트를 열 때 그 칸의 목록만 읽어요 |

### 스크린샷

390×844, Exact web 호스트, 가짜 push-be 로 찍었어요(시계가 테스트 시계라 `방금`, `D-14` 로 보여요). fo-mobile 은 네이티브 dev client 라 web 으로 띄울 수 없어 위 표처럼 코드·토큰으로 맞췄어요.

| @멘션 묶음 | 초성 검색, 첫 항목 | 자료 고르기 | 링크 붙여넣기 |
|---|---|---|---|
| ![](chat-materials/light-mention.png) | ![](chat-materials/light-mention-search.png) | ![](chat-materials/light-pick.png) | ![](chat-materials/light-pick-paste.png) |
| ![](chat-materials/dark-mention.png) | ![](chat-materials/dark-mention-search.png) | ![](chat-materials/dark-pick.png) | ![](chat-materials/dark-pick-paste.png) |

| 카드의 `변경` | 어떤 자료로 바꿀까요? | 내 서류 | 링크를 붙여넣어 주세요 | 복사한 링크 |
|---|---|---|---|---|
| ![](chat-materials/light-change-card.png) | ![](chat-materials/light-change.png) | ![](chat-materials/light-change-docs.png) | ![](chat-materials/light-change-link.png) | ![](chat-materials/light-link-clip.png) |
| ![](chat-materials/dark-change-card.png) | ![](chat-materials/dark-change.png) | ![](chat-materials/dark-change-docs.png) | ![](chat-materials/dark-change-link.png) | ![](chat-materials/dark-link-clip.png) |

### iOS에서 확인할 것

- [ ] `공고 링크` 칩을 누르면 iOS 붙여넣기 허용을 묻고, 허용하면 `복사한 링크` 카드가 떠요
- [ ] 카드의 공고가 Push 앱을 열고, 앱이 없으면 웹 페이지를 열어요

## 파일과 문서 검토 (W6-2)

| 무엇 | 파일 |
|---|---|
| 고른 파일을 `POST sources` 로(multipart 직접 조립, 4 MiB 넘으면 `exactBodyFrom`) | `data/upload/multipart.ts`, `data/upload/source.ts` |
| 파일을 받아 공유 시트로(아티팩트, 올린 파일, 프로필 PDF, 문서 PDF, 모두 `exactBodyTo`) | `data/files.ts`, 소스 `saveFile`·`uploadFile` (`components/files/sources.ts`, `screens/materials/sources.ts` 가 펼쳐요) |
| 올릴 수 있는 파일, 크기, 문구 | `domain/files.ts` |
| 프로필 변경 되돌리기 | `data/api/profile-changes.ts`, `domain/chat/reducer.ts`(`update_my_profile` → 되돌리기 줄), `ProfileUndo` |
| 문서 검토 시트 `/bots/:botId/review` | `screens/chat/review.contract`, `domain/chat/review.ts` |

- **파일에서 고르기**: `+` → 자료 고르기 → `파일에서 고르기` → `chatAttach` 가 이름·크기만 보고 입력창 위 칩(초안의 파일 하나)으로 둬요. fo-mobile `attachDraftFile` 처럼 파일을 고르면 다른 칩이 빠지고, 자료함 칩을 붙이면 파일이 빠져요. 파일은 메시지를 보낼 때 세션이 `POST sources` 로 올리고 `attachments: [{kind: 'file', id}]` 로 보내요(fo-mobile `withUpload`). 칩을 빼거나 보내지 않으면 아무것도 올라가지 않아 자료함에 남지 않아요. 올리기가 실패하면 실행이 끝나고 스레드에 `파일을 올리지 못했어요. 네트워크를 확인하고 다시 올려 주세요.`(400·415·422는 `올릴 수 없는 파일이에요…`, 413은 `16MB까지…`)가 남아요. 이름이 `.pdf/.docx/.txt/.md` 가 아니면 고를 때 `올릴 수 없는 파일이에요`, 16MB를 넘으면 `16MB까지 올릴 수 있어요` 알림이에요. 보내는 형식은 확장자에서 정해요(iOS가 `.md` 에 `text/x-markdown` 을 붙여도 push-be가 받는 `text/markdown` 으로).
- **본문 조립**: Exact에는 `FormData` 가 없어서 `kind=RESUME` 필드와 `file` 파트를 직접 써요. 머리·꼬리 사이에 파일 바이트가 들어가요. 합쳐서 4 MiB(URL·헤더 여유 64 KiB 뺌) 이하면 바이트로 보내고, 넘으면 `app:/tmp/upload/<id>.multipart` 에 머리 → 파일 → 꼬리 순서로 쓴 뒤 `exactBodyFrom` 으로 보내고 지워요. 4 MiB가 넘는 파일도 보낼 때만 디스크에서 스트리밍하고, 그 전에 `readFile` 로 한 번 JS에 읽어 본문 파일에 붙여요(최대 16 MiB, Hermes 힙 64 MiB 안).
- **크기 상한 16MB (owner 확인 필요)**: fo-mobile·push-be는 20MB예요. Exact `readFile` 이 16 MiB까지만 돌려주고 `copyFile` 로는 이어 붙일 수 없어서, 본문 파일을 만들 수 있는 16 MiB까지로 낮췄어요. 같은 계정이어도 Push 앱에서 올라가던 16~20MB 파일이 push-bot에서는 `16MB까지 올릴 수 있어요 / 크기를 줄여서 다시 올려 주세요.` 로 막혀요. Exact에 "읽지 않고 이어 붙이기"나 `exactBodyFrom` 여러 조각이 생기면 20MB로 올려요(피드백 노트로 남겼어요).
- **결과 파일**: 실행이 만든 파일(`file` 프레임) 카드에 `미리보기` 와 공유 버튼이 있어요. 둘 다 `saveFile("artifact", downloadUrl, name)` 로 `app:/cache/share/<id>/<이름>` 에 받고 `share(files=[path])` 를 열어요. `downloadUrl` 은 `/api/v1` 아래만 받아요(앱 grant가 API 주소만 열려 있어요).
- **문서 PDF·프로필 PDF·올린 파일**: 자료함 상세 시트의 공유 버튼(올린 파일은 그대로, Push 문서는 PDF), 나 › 허브 프로필의 `내보내기`(`GET me/profile/pdf`). A2UI 카드의 `share` 효과가 `ChatScreen` 의 `shareDocument(documentId, name)` 를 불러요.
- **문서 검토**: A2UI 카드의 `openReview` 효과가 `ChatScreen` 의 `review(lines)` 를 불러요. 줄을 봇마다 담아 두고 `/bots/:botId/review` 시트를 열어요. fo-mobile처럼 채팅에서 연 검토 시트에는 적용·되돌리기 버튼이 없어요.
- **되돌리기**: `update_my_profile` 도구가 `changeId` 와 함께 끝나면 `프로필을 고쳤어요.` 줄 아래 `되돌리기` 가 붙어요. `GET me/profile/changes/:id` 로 상태를 읽고(404면 숨김, `undone` 이면 `되돌렸어요`, 읽는 중이나 읽기 실패면 fo-mobile처럼 버튼을 그대로 보여요), 누르면 `POST …/undo`. 409면 상태를 다시 읽고, 다른 실패는 `되돌리지 못했어요` 알림이에요.

### fo-mobile 대조 (9d2047a4)

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 파일 카드 | `FileCard`: `fill`, 패딩 14, 모서리 `lg` 20 · 왼쪽 아래 `xs` 6, 이름 `b2` 700 한 줄, `미리보기` Button secondary sm(높이 40, 가로 14, `c1` 14 700), 공유 아이콘 20 `t2` 44×44 | `push.fill`, `padding=14`, 20 · 6, `b2` 700, 높이 40 · 가로 14 · `radiusButtonSmIos`, `symbol:share` 20 `push.t2` 44×44 |
| 되돌리기 | `ProfileUndo`: `b2` 600 `acText`, hitSlop 10, 끝나면 `되돌렸어요` `b2` `t3`, 실패 `되돌리지 못했어요` / `잠시 뒤에 다시 해 주세요.` | 같음(패딩 10으로 누르는 영역), 실패는 알림 대화상자 |
| 검토 시트 틀 | PageModal sheet: `iosSheetFill`, 머리 닫기 글라스 44(filled), 제목 `h3` 가운데 `Push 프로필` | `push.iosSheetFill`, 닫기 44 `push.iosSheetButtonFill`, `h3` 가운데 |
| 검토 카드 | 가로 16, 위 4, 안 20/18/60, 모서리 14, 간격 4, 라이트 `card` · 다크 `iosMaterial.dark` | 같은 값, `push.card`(다크도 `push.card`, 아래 참고) |
| 검토 줄 | 제목 `h2` 22, 헤드라인 `c1` `t3` 위 -2 아래 4, 섹션 `c2` 600 `t3` 위 12, 역할 `b2` 600 14/21 + 날짜 `c2` `t3`, 본문 14/21 위아래 2 | 같은 값 |
| 바뀐 줄 | 가로 -8, 세로 3, 왼쪽 24, 오른쪽 8, `radius.xs`, 뺀 줄 `redSoft` 취소선, 더한 줄 `acSoft` + 왼쪽 막대 3 `ac`, 부호 14/21 700 (9, 3), 굵게 `acText` 700, 바로 위가 뺀 줄이면 위 -2 | 같은 값 |
| 업로드 문구 | `ATTACH_REJECTED`, `SIZE_LIMIT`, `UPLOAD_ERROR_TEXT` | 같은 문구(크기만 16MB), 자료함용 `PDF, Word 파일만 올릴 수 있어요.` 를 더했어요 |
| 공유 실패 | `FILE_SHARE_FAILED`, 마무리 안 된 서류 `FILE_SHARE_NOT_FINALIZED`, 아티팩트 `OPEN_FILE_FAILED` 알림 | 같은 문구 |

다르게 그린 곳:

| 곳 | 이유 |
|---|---|
| 검토 카드 다크 배경 | fo-mobile은 다크에서 `iosMaterial.dark`(#2C2C2E), 라이트에서 `card`(#FFF)예요. 두 값을 한 토큰으로 가진 게 없어 `push.card`(다크 #1C1E22)를 썼어요 |
| 취소선 색 | fo-mobile은 빨간 줄이에요. Contract `text` 에 `text-decoration-color` 가 없어 글자색(`t3`)으로 그어요 |
| 업로드 진행 | fo-mobile 자료함은 목록에 진행 막대 행을 그려요. 여기서는 `<이름> 올리는 중` 알림 줄이에요(Exact `exactUploadProgress` 는 iOS 검증 뒤에). 채팅은 fo-mobile처럼 보낼 때 올려서 따로 그리지 않아요 |
| 자료함 `서류 올리기` | fo-mobile처럼 빈 목록 버튼과 `+` 메뉴 둘 다 `서류 가져오기`(파일에서 고르기 / Bot 채팅에서 새로 만들기)를 열어요. fo-mobile은 액션 시트, 여기서는 대화상자예요 |
| 선택기 형식 거르기 | fo-mobile은 선택기가 PDF·Word·텍스트만 보여 줘요. Exact `accept` 에 문서 형식을 쓰려면 app.json `file_handlers` 로 앱을 그 파일의 "열기" 대상으로 등록해야 해서, 모든 파일을 보여 주고 이름으로 막아요 |
| 채팅 `+` | fo-mobile 처럼 자료 고르기 시트예요(아래 "자료 고르기" 절). `문서 검토`·`결과 받기` 자리는 없어요(둘 다 카드와 파일 카드에서 열려요) |

| 파일 카드 · 되돌리기 · 첨부 칩 (라이트) | 다크 | 받을 수 없는 파일 | 검토 시트 (라이트) | 검토 시트 (다크) |
|---|---|---|---|---|
| ![](chat-files/light-files.png) | ![](chat-files/dark-files.png) | ![](chat-files/light-refused.png) | ![](chat-files/light-review.png) | ![](chat-files/dark-review.png) |

### iOS에서만 확인할 수 있는 것

web 화면 테스트는 `pick` 으로 파일 선택을 대신하고, 공유 시트와 `exactBodyTo` 는 web 테스트가 흉내 내지 못해서 소스 답(`answer source saveFile`)으로 대신했어요. iOS 빌드(Xcode 27.1)가 생기면 확인해요.

- [ ] `+` → 자료 고르기 → 파일에서 고르기가 문서 선택기를 열고, 고른 PDF가 칩이 되고, 보낼 때 `POST sources` 201 뒤 메시지가 나가요
- [ ] 4 MiB 아래 파일이 바이트 본문으로, 4 MiB~16 MiB 파일이 `exactBodyFrom` 으로 `POST sources` 201을 받아요(staging). 한글 파일 이름이 서버에 그대로 저장돼요
- [ ] 16 MiB 넘는 파일은 올리기 전에 `16MB까지 올릴 수 있어요` 알림이에요
- [ ] 결과 파일 카드 `미리보기`·공유가 `exactBodyTo` 로 받고 공유 시트에 파일 이름 그대로 떠요(파일 앱 저장, 메일 첨부)
- [ ] 자료함 상세 공유(올린 파일, Push 문서 PDF), 나 › 허브 프로필 `내보내기`(프로필 PDF)
- [ ] 마무리 안 된 문서 공유가 `아직 마무리되지 않은 서류라 공유할 수 없어요.` 를 보여요
- [ ] 자료함 빈 목록 버튼과 `+` → `서류 올리기` → `서류 가져오기` → 파일에서 고르기 → 올린 뒤 목록에 나타나요
- [ ] diff 카드의 전체 보기가 검토 시트를 모달로 열고 닫기로 채팅에 돌아와요
- [ ] 되돌리기 → 허브 프로필이 바뀐 값에서 이전 값으로 돌아와요

## 크레딧 배너·불빛·자료 읽기·기다림·표 열 폭

fo-mobile `9d2047a4` 의 `features/chat` 에서 옮겼어요(차이 조사 표 2·6·12·20번).

| 항목 | fo-mobile (파일) | push-bot |
|---|---|---|
| 배너가 뜨는 때 | `hooks.ts useChatLimit`: 마지막 항목이 `FEATURE_DISABLED`·`INSUFFICIENT_CREDITS` 오류거나 `credits.used >= credits.total` | `threadOf` 의 `creditsOut`(마지막 항목) 또는 `chatCredits` 가 읽은 `GET billing` 의 `spentMicroCredits >= monthlyMicroCredits`. 채팅이 다시 보이거나 거절될 때 다시 읽어요. 거절로 잠긴 입력창은 그 뒤 읽은 billing 의 플랜·월 한도·쓴 양이 나아졌을 때(`refusalCleared`) 풀려요. fo-mobile 은 새 항목이 올 때까지 잠겨 있어요 |
| 배너 문구 | `header-state.ts creditBanner`: `사용량을 모두 썼어요`, 플랜이 FREE·PRO면 둘째 줄 `n월 n일에 채워져요`, 플랜을 모르면 첫 줄만 | `domain/chat/credits.ts creditBanner` 가 같은 규칙. `GET billing` 이 실패하면 리소스가 실패하고 마지막 배너를 그대로 둬요(삼키지 않아요). 처음부터 읽지 못하면 거절일 때만 첫 줄 배너 |
| 배너 버튼 | FREE·PRO `플랜 업그레이드` → 플랜 화면, ULTRA `크레딧 구매` → 결제. `paymentsEnabled === false` 면 버튼 없음 | 같은 글자와 조건. 둘 다 `/me/plan` 으로 가요(앱 안 결제가 아직 없어서, 아래 "다른 곳") |
| 배너 모양 | `CREDIT_BANNER_LAYOUT`: 가로 여백 16, 아래 7, `bg2`, 모서리 18, 패딩 10/10/14, 간격 10, `alert` 20 `t2`, 글자 `c1` 14/20, 버튼 높이 36·가로 14·모서리 18·`t1` 바탕에 `bg` 글자 700 | `CreditBannerView` 가 같은 값, `role="alert"` |
| 배너가 있을 때 입력창 | `ComposerArea disabled`: 입력 막음, @ 목록 닫음 | `textarea disabled`, 보내기 막음, @ 목록 닫음 |
| 사용량 오류 줄 | `errorView` 가 `hidden`: 스레드에 그리지 않아요 | 같음(`rowOf` 가 그 오류에 줄을 만들지 않아요) |
| 머리 불빛 | `headerLightOf`: 크레딧 소진 `limit`, 실패한 턴이나 카드를 기다림 `error`, 끝에서 벗어난 동안 온 봇 말 `new`. `HeaderLamp`: 마스코트 오른쪽 위 -5, `bg` 링 15, 불빛 11, `new` 는 `green`, 나머지 `red`, 빛 8 | `lightOf` 가 같은 순서. `turnFailed` 는 마지막 사용자 말 뒤의 오류(업로드·`QUEUE_BUSY` 빼고)·실패한 도구·멈춤이 아닌 알림. 기다림은 실행 중 `waitingOn`, 카드에서 끝난 `awaiting`. 모양 값 같음 |
| `FILES_READ_OFF` | `entries/read-off.tsx`: 봇 말풍선 안에 `READ_OFF_TEXT`(b1), 위 12 띄워 `Button sm secondary` 둘(`bg` 바탕), 간격 8. `서류 첨부` → 자료 고르기, `설정 열기` → 설정 | `ReadOffBubble`: 같은 글자와 값(버튼 높이 40·가로 14·`c1` 14 700, `radiusButtonSmIos`). `서류 첨부` → 이 채팅의 자료 고르기(`/bots/:botId/pick`, 입력창 `+` 와 같아요), `설정 열기` → `/me/settings` |
| 기다리는 카드 줄 | `bot-chat-above.tsx`: `awaiting` 이면 입력창 위에 `확인을 기다리고 있어요`(approval)·`답을 기다리고 있어요`(choice), 마스코트 `help`, 글자 `orange`, 줄이 뜬 때부터 초 | `statusOf` 가 같은 글자, 상태 줄이 `awaiting` 일 때도 떠요. 꼬리 초는 0부터 세요 |
| 표 열 폭 | `table-columns.ts tableColumns` + `textWidth`(글꼴 폭 표, 넓은 글자 0.92em, 자간 -0.02em): 들어가면 내용 폭과 마지막 열이 나머지, 넘치면 비율로 나누되 가장 긴 낱말보다 좁히지 않아요 | `domain/chat/table-columns.ts` 가 같은 표와 계산. Contract 에는 글자 폭을 재는 수단이 없어서 390pt 화면의 표 폭 278pt 로 계산한 비율(%)을 `th`·`td` `width` 로 줘요 |

### 다른 곳

| 곳 | 이유 |
|---|---|
| `크레딧 구매` | fo-mobile 은 앱 안 결제(`purchase.buyCredits`)예요. push-bot 은 결제가 없어서 플랜 화면으로 보내요(작업 지시) |
| 플랜·설정이 열리는 탭 | `open(path(...))` 는 채팅 위에 화면을 쌓아요. fo-mobile `router.push` 처럼 뒤로 가면 채팅으로 돌아와요 |
| `설정 열기` | 나 › 설정에 `내 자료 읽기 허용` 행이 아직 없어요(차이 4번, 다른 작업). 그 행이 생기면 같은 `/me/settings` 에서 보여요 |
| 표 열 폭 비율 | 390pt 보다 넓거나 좁은 화면에서는 fo-mobile 처럼 다시 재지 않고 같은 비율을 써요 |

| 스크린샷 | 라이트 | 다크 |
|---|---|---|
| 크레딧 배너·불빛 `limit` | ![](chat/light-credit-banner.png) | ![](chat/dark-credit-banner.png) |
| 자료 읽기 꺼짐·불빛 `error` | ![](chat/light-read-off.png) | ![](chat/dark-read-off.png) |
| 기다리는 카드 줄, 표 열 폭 | ![](chat/light-awaiting-table.png) | ![](chat/dark-awaiting-table.png) |
