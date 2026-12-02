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
| 열 때 (`step` 0) | `GET bots/:id/transcript` 를 같은 reducer로 다시 그려요. `live` 가 있으면 `GET stream?after=lastSeq` 로 따라가요 | 화면이 열릴 때 |
| 보낼 때 | `chatSend` 가 사용자 말풍선을 바로 넣고 자료함의 `attachmentStage.take(botId)` 를 본문에 붙여요. 다음 `step` 에서 `POST messages/stream` 을 열어요 | `chatSend` 가 끝난 뒤 |
| 끊겼을 때 | `link.phase` 가 `resume` 이에요. `refresh` 면 `renewToken()` 뒤에, 아니면 `freshToken()` 뒤에 `GET stream?after=seq` | 1·2·4초 뒤(401은 바로). 지연은 `task` 넷이 나눠 맡아요(Contract `after` 는 숫자 상수만 받아요) |
| 204를 받았을 때 | `link.phase` 가 `reload` 예요. 대화 기록 첫 페이지를 다시 읽어요 | 1ms 뒤 |
| 중지 | `chatStop` 이 `POST stream/cancel` 뒤 `stopped` 를 넣어요 | 중지가 끝난 뒤(열린 스트림을 놓아요) |
| 지우기 | `DELETE bots/:id/transcript` 뒤 세션을 비워요 | 지운 뒤 |

화면은 스트림 답과 `chatSend`·`chatStop`·`chatClear` 의 답 가운데 `version` 이 큰 것을 그려요. 그래서 보낸 말풍선은 첫 프레임 전에도 보여요.

이전 페이지는 `chatOlder(botId, epoch, pages, want)` 가 따로 읽어요. 스트림을 다시 열지 않으려고 나눴어요. 목록이 위 끝에 닿으면(`reachstart`) `pages` 를 올리고, `want`(찾기의 현재 결과나 `?at=` 의 메시지 id)가 있으면 그 메시지가 나올 때까지 더 읽은 뒤 그 행으로 스크롤해요.

## fo-mobile과 비교

fo-mobile은 네이티브 모듈이 필요한 dev client라 web으로 띄울 수 없어요(Bot 탭 PR과 같은 사정). 그래서 같은 화면의 코드와 토큰 값을 맞춰 봤어요. 기준은 fo-mobile `9d2047a4` 의 `src/features/chat` 이에요.

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 스레드 여백 | `BotChatList` 가로 `spacing[5]` 20, 위 `spacing[4]` 16, 행 사이 `BUBBLE_GAP` 18 | `padding="16px 20px 0"`, 행마다 `margin-bottom=18` |
| 사용자 말풍선 | `bubbleFill`, 패딩 11/15, 모서리 `radius.lg` 20 · 오른쪽 아래 `xs` 6, 글자 `b1` 줄 23, 최대 폭 82% | `push.bubbleFill`, `padding="11px 15px"`, 20 · 6, `b1` `line-height` 23px, `max-width="82%"` |
| Bot 말풍선 | `colors.fill`, 패딩 11/15, 20 · 왼쪽 아래 6, 블록 간격 6, 최대 폭 88% | `push.fill`, 같은 패딩·모서리, `gap=6`, `max-width="88%"` |
| 블록 | `splitBotText`: 제목(`h3` 700 / `b2` 600), 문단 `b1`, 목록 점 6·간격 13, 번호 목록, `>` 보조 줄 14/20 `t3`, 링크 줄 밑줄 | `domain/chat/bot-text.ts` 가 같은 정규식으로 나눠요. 크기·색 같음 |
| 인라인 | `**굵게**` 700, `[이름](/경로)` `ac` 600 | 같음(`text` 안의 `text` 런, 링크는 `href`) |
| 표 | `MdTable`: 머리 `c1` 600 `t3`, 본문 14/20, 행 세로 6, 열 오른쪽 14, 행 사이 `line` 1px, 마지막 행 선 없음 | 같은 값. HTML `table` 로 그려 열 폭은 내용대로예요(fo-mobile `tableColumns` 의 폭 나누기는 옮기지 않았어요) |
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
| A2UI 카드 | `SurfaceRow` 가 `components/a2ui` 의 `A2uiSurface` 로 그려요. 답은 fo-mobile 처럼 누르는 즉시 닫고, 202 면 따라가고, 거절이면 다시 열고 오류 항목을 보여 줘요(`components/a2ui/README.md`). 카드의 로컬 동작은 `send`, `openPlan`, `openDocument` 만 처리해요 |
| 빠른 시작, 파일 올리기, 문서 검토, 결과 받기, @멘션 | 계획서 M6(W6-1, W6-2). `+` 메뉴와 `@` 버튼, "빠른 시작" 줄은 자리만 있어요. `자료함에서 첨부` 는 자료함 탭으로 가요 |
| 머리 불빛(읽지 않음·실패) | 이번 범위 밖이에요 |
| 첨부 칩이 사용자 말풍선에 남는 것 | `ChatItem` 의 `user` 에 첨부가 없어서 입력창 위 칩까지만 보여요 |
| 이어받기 횟수 | fo-mobile은 한 번 다시 붙고 transport가 이어요. 여기는 #4에서 정한 1·2·4초 3회예요 |
| 업로드 실패 문구, A2UI 답하기 | M6·M5 범위예요 |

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
| 말풍선 등장 | `motion.tsx`·`appear.ts`·`APPEAR`: 말풍선 400ms, 아래에서 18, 크기 0.94, 곡선 `BUBBLE` (0.2, 0.9, 0.25, 1.15), 기준점 오른쪽 아래. 다른 줄(카드·파일)은 300ms, 10 위로, `ease-out`. 연 뒤에 온 줄만(`row.live`), 한 번만(`played`) | `bubbleIn`·`rowIn` 키프레임으로 같은 값. 연 뒤에 온 줄만 `live`(`known` 에 없는 id). 가려졌다 다시 그려진 줄은 다시 움직일 수 있어요(가상 목록) |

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

| `+` 메뉴 | 더 보기 메뉴 | 찾기 |
|---|---|---|
| ![](chat/light-attach.png) | ![](chat/light-menu.png) | ![](chat/light-find.png) |

## 빠른 시작과 @멘션

fo-mobile `9d2047a4` 의 `features/chat` 안 `quick-start`(시트·전체 보기)와 `mention-popover` 를 옮겼어요. 빈 채팅의 입력창 위에 칩이 뜨고, 칩을 누르면 시트가 열려요. 입력창의 `@` 는 북마크 공고를 골라 붙여요.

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
| @멘션 | `GET me/bookmarks?limit=20` (30초 동안 다시 쓰고, 로그인이 바뀌면 비워요) | 첨부로 붙어요(`posting`) |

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
| 멘션 목록 | 카드 `bg`·`line` 1·`shadow.pop`·모서리 26, 안쪽 8, 그룹 제목 `c2` 700 `t3` 9/10/5 | 같은 값 |
| 멘션 행 | 안쪽 10, 로고 36(모서리 4, 회사 색), 제목 `b2` 600, 부제 `c2` `t3`, 한 줄 | 같음. 모서리는 `radiusSm` |
| 비었을 때 | “<검색어>”에 맞는 항목이 없어요 | 같은 문구 |
| 고르면 | 글 끝 `@검색어` 를 `@제목 ` 으로 바꿔요 | 같음. 거기에 공고를 첨부 칩(`posting`)으로 올려요 |
| `@` 버튼 | 글 끝에 `@` 를 붙이고(앞이 공백이 아니면 공백도) 목록을 열어요 | 같음 |

### 옮기지 않은 것, 다르게 한 것

| 항목 | 이유 |
|---|---|
| 추천 프로필(코피챗의 "허브 추천" 칸) | owner 결정으로 뺐어요 |
| 멘션의 "마이 › 서류", "내 링크" 묶음 | 이번 범위는 북마크 공고예요. 목록 API(`documents`, `me/links`)는 이미 붙일 수 있어서 이어서 더하기 쉬워요 |
| 한글 초성 검색 | `@push/shared` 의 `searchHangul` 이 없어서 제목·회사를 포함 검색으로 했어요 |
| 첫 항목 강조와 Enter로 고르기 | 입력창 키 이벤트가 아직 없어요 |
| "복사한 링크" 붙여넣기 칩 | 클립보드 grant 를 아직 두지 않았어요 |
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
