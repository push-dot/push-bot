# 채팅

`/bots/:botId` 채팅 화면이에요. 스레드, 입력창, 대화 기록, 대화 안 찾기, 대화 지우기, 송신·따라가기·이어받기·중지를 한 화면이 맡아요.

| 무엇 | 파일 |
|---|---|
| 화면(머리, 스레드, 상태 줄, 입력창, 메뉴, 지우기 확인) | `screens/chat/chat.contract` |
| 말풍선, 블록, 표, 출처, 알림, 파일, A2UI 자리 | `screens/chat/bubbles.contract` |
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
| A2UI 카드 | `components/a2ui` 는 다른 PR이에요. `SurfaceRow` 가 자리이고, 지금은 모든 카드가 `Unsupported` 대체 뷰예요. 루트 렌더러가 오면 `row.surfaceKind` 와 `row.text`(메시지 JSON)를 넘기면 돼요 |
| 빠른 시작, 파일 올리기, 문서 검토, 결과 받기, @멘션 | 계획서 M6(W6-1, W6-2). `+` 메뉴와 `@` 버튼, "빠른 시작" 줄은 자리만 있어요. `자료함에서 첨부` 는 자료함 탭으로 가요 |
| 찾기 강조 | fo-mobile은 글자 위에 표시를 그려요. 여기서는 현재 결과의 말풍선에 테두리를 둘러요 |
| 상태 줄 경과 시간(`12초`) | 1초 `task` 가 화면 전체를 다시 그려서 넣지 않았어요 |
| 새 메시지 알약, 머리 불빛(읽지 않음·실패) | 이번 범위 밖이에요 |
| 첨부 칩이 사용자 말풍선에 남는 것 | `ChatItem` 의 `user` 에 첨부가 없어서 입력창 위 칩까지만 보여요 |
| 말풍선 등장 애니메이션(`Appear`) | 아직 옮기지 않았어요 |
| 이어받기 횟수 | fo-mobile은 한 번 다시 붙고 transport가 이어요. 여기는 #4에서 정한 1·2·4초 3회예요 |
| 동의 필요 시트, `QUEUE_BUSY` 의 남은 시간 문구, 업로드 실패 문구, A2UI 답하기 | M6·M5 범위예요 |

## 스크린샷

390×844, Exact web 호스트, 로컬 가짜 push-be(대화 기록과 따라가기 스트림)로 찍었어요.

| 스레드 (라이트) | 스레드 (다크) | 실행 중 | 빈 채팅 |
|---|---|---|---|
| ![](chat/light-thread.png) | ![](chat/dark-thread.png) | ![](chat/light-running.png) | ![](chat/light-empty.png) |

| `+` 메뉴 | 더 보기 메뉴 | 찾기 |
|---|---|---|
| ![](chat/light-attach.png) | ![](chat/light-menu.png) | ![](chat/light-find.png) |
