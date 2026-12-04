# components/a2ui

Bot 카드(A2UI 표면)를 그리는 Contract 렌더러예요. 채팅 화면이 표면 하나마다 `A2uiSurface` 를 하나씩 그려요. 모양, 간격, 색은 fo-mobile `modules/push-a2ui/ios/PushComponents.swift`(Push 컴포넌트)와 a2ui SwiftUI 기본 카탈로그(Row, Column, Card…)를 따라요.

## 채팅과의 연결

`A2uiSurface` 는 상태도 요청도 없어요. Contract 는 `for` 행마다 자기 resource 를 가진 컴포넌트를 거절해서(`type-child-resource`), 카드의 뷰 모델은 채팅 세션이 만들어 행에 실어 보내요.

```contract
// src/features/chat/components/bubbles.contract SurfaceRow
for c in row.card key=row.id
  A2uiSurface(view=c, answered=answered, edit=edit, local=local)
```

| prop | 타입 | 뜻 |
|---|---|---|
| `view` | `A2uiView` | `domain/a2ui` `surfaceView` 의 결과. `ChatRow.card` 에 들어 있어요(`domain/chat/thread.ts` 가 표면 행마다 만들어요) |
| `answered` | `action` | 답을 누르면 `answered(surfaceId, optionId, optionIds)`. 채팅은 `chatAnswer` 로 보내요 |
| `edit` | `action` | 고르거나 입력하면 `edit(surfaceId, edits)`. 채팅은 `chatCardEdit` 로 세션에 쌓아요(같은 경로는 나중 것이 이겨요) |
| `local` | `action` | 서버로 가지 않는 동작을 `local(effect)` 로 넘겨요 |

답 흐름은 fo-mobile `answerSurface`, `reopen`, `failWith` 와 같아요(`data/chat-session.ts` `answer`, `domain/chat/reducer.ts` `answer`·`answerDone`·`reopen`).

1. 누르는 즉시 표면 메시지에 `/open` false, `/picked` 를 덧붙여 카드를 닫고 실행 중으로 바꿔요.
2. 다음 단계에서 `POST bots/{botId}/approvals/{surfaceId}`. 202 면 마지막 프레임 뒤(`stream?after=`)부터 따라가요. 200 이면 실행을 끝내요.
3. 거절이나 연결 실패면 `/open` true, `/picked` `[]` 로 다시 열고, 그 카드를 다시 기다리고, 오류 항목에 `errorText(code)`(fo-mobile `ERROR_TEXT`)를 보여 줘요. 같은 답을 스스로 다시 보내지 않아요(`VALIDATION_ERROR`, `NOT_FOUND` 도 같아요). 카드 안에는 오류 문구나 재시도 버튼이 없어요.
4. POST 가 나가 있는 동안 중지하거나 대화를 지우면 늦게 온 답은 버려요. 202 여도 따라가지 않고, 지운 대화를 되살리지 않아요(fo-mobile 은 중지할 때 그 실행을 abort 해요).
5. 카드가 기다리는 중에 메시지를 보내면 그 메시지가 자유 답이에요. fo-mobile `send` 처럼 카드를 `/picked` `[]` 로 닫고 보내요.

답을 받는 카드는 실행이 기다리는 카드 하나예요(`ThreadView.answerable`). 다른 카드는 `/open` 이 true 여도 눌러도 아무 일이 없어요.

### `local(effect)` 의 `effect.type`

로컬 액션 6종(`open_review`, `share`, `result_action`, `open_plan`, `change`, `open_posting`)을 `domain/a2ui` 의 `localEffect` 가 아래 효과로 바꿔요. `none` 은 오지 않아요.

| `type` | 채워지는 필드 | 채팅이 할 일 |
|---|---|---|
| `openReview` | `lines` (`{sign, text}`) | 수정 내용 전체 보기 시트 |
| `openDocument` | `documentId` | 서류 열기(`result_action view`, 파일 행) |
| `share` | `documentId`, `name` | 서류 파일 공유 |
| `openPlan` | | 플랜 화면(`/me/plan`) |
| `openPosting` | `postingId` | 공고 열기: Push 앱(`push://postings/:id`), 안 열리면 웹 페이지(`data/links.ts` `postingLinks`) |
| `change` | `text` (바꿀 자료 이름) | `어떤 자료로 바꿀까요?` 시트(`/bots/:botId/change/menu`): 내 서류·북마크한 공고(최근 3개, 전체 보기는 자료 고르기), 파일, 링크 |
| `convert` | `documentId` | `POST documents/{documentId}/profile` 뒤 만든 서류 열기(fo-mobile `useConvertDocument`) |
| `send` | `text` | 이 문장을 채팅 메시지로 보내기(`apply`, `retry_save`) |

채팅(`src/features/chat/components/chat.contract` `onCardEffect`)이 여덟 가지를 모두 처리해요.

## 렌더러가 스스로 하는 것

- 입력: PushChoice 선택, TextField, CheckBox, ChoicePicker, Slider, DateTimeInput 의 값은 데이터 모델 경로(`{path}` / `{@path}`)에 쓰여요. 쓰기(`A2uiEdit`)는 채팅 세션이 카드마다 모아 두고, `surfaceView` 가 서버 모델 위에 순서대로 다시 적용해서 그려요. 바인딩이 없는 입력은 `/_local/<id>` 에 써요.
- PushChoice 의 질문 단계(`1/N`, `다음`)와 PushFit 의 `항목별 점수 보기` 는 컴포넌트 상태예요.

## 구조

| 파일 | 하는 일 |
|---|---|
| `surface.contract` | `A2uiSurface`: 누름을 `answered`·`edit`·`local` 로 나눠요 |
| `levels.contract` | `A2uiLevel1`…`A2uiLevel4`. `bun run xtask a2ui-gen`(`src/features/a2ui/tests/gen.rs`)이 만들어요 |
| `box.contract` | 컨테이너(Row, Column, List, Card, Button, Tabs, Modal) |
| `leaf.contract` | 자식이 없는 노드를 종류별 컴포넌트로 보내요 |
| `basic.contract` | 기본 카탈로그: Text, Image, Icon, Video, AudioPlayer, Divider, TextField, DateTimeInput, CheckBox, ChoicePicker, Slider, 그리고 지원하지 않는 카드 대체 뷰 |
| `push-*.contract` | Push 카탈로그: PushChoice, PushTodo, PushDiff, PushPlan, PushFit, PushDocument, PushJobCard |
| `parts.contract` | 여러 컴포넌트가 같이 쓰는 버튼, 링크, 제목, 캡션 |
| `shapes.contract` | `domain/a2ui/view.ts` 의 뷰 모델과 같은 shape |
| `preview.contract` | `A2uiTestHarness`: 테스트·스크린숏의 입구. 채팅 대신 쓰기를 모으고, 답하면 채팅 reducer 처럼 카드를 닫아요. 라우트가 아니라 루트 `app.contract` 끝에 한 줄로 있고, 앱의 `a2uiPreviewFrame` 은 빈 값이라 아무것도 그리지 않아요. 테스트가 그 소스를 답하면 앱 위에 카드를 그려요. 테스트 전용 contract 로 옮길 수 없어요: `bun exact.mjs test web <파일>` 은 테스트 옆에 다른 `.contract` 가 있어도 앱의 `app.contract`·`app.ts` 를 빌드하고, 앱이 닿지 않는 소스(`a2uiPreviewFrame` 등)는 `Sources` 타입에 없어서 `app.ts` 타입 검사가 실패해요(2026-12-03 확인) |
| `sources.ts` | 테스트 입구가 쓰는 `a2uiView`, `a2uiPreviewFrame`, `a2uiPreviewAnswered`. `screens/chat/sources.ts` 가 펼쳐 등록해요(`components/terms` 와 같은 방식) |

### 트리를 깊이 4까지만 그려요

Contract 는 컴포넌트가 자기 자신을 쓰는 것을 거절해요(`syntax-inline-depth`: "a component cannot recurse (LLP 1017.002)"). shape 도 재귀할 수 없어요. 그래서

1. `domain/a2ui/view.ts` 의 `flatten` 이 트리를 루트부터 목록으로 펴고, 자식은 id 로 가리켜요.
2. `A2uiLevelK` 가 깊이 K 의 노드를 그리고 자식을 `A2uiLevel(K+1)` 에 넘겨요. 깊이 4 에서 자식이 있는 컨테이너는 `flatten` 이 Unsupported 로 바꿔요. 지금 서버 카드는 깊이 2 까지예요.
3. 레벨마다 다음 레벨을 한 곳에서만 불러요. 컴포넌트는 펼쳐서 컴파일되기 때문에, 부르는 곳이 둘이면 그 아래 레벨이 두 배가 돼요(처음 시도에서 컴파일이 3GB·2분을 넘겼어요).

레벨이나 픽스처 테스트를 바꿀 때는 `bun run xtask a2ui-gen --write` 로 다시 만들어요. `bun run test:rust` 가 최신인지 확인해요.

## 테스트

- `fixtures.test.contract`(생성): `src/features/a2ui/fixtures` 23개 × 두 버전(46개)을 `A2uiTestHarness` 로 그리고, 노드마다 testId 와 글자를 확인해요. 열린 카드 5종(× 두 버전)은 누른 뒤 보낸 id 가 `-answered` 픽스처의 `/picked` 와 같은지, 카드가 그 값으로 닫히는지 확인해요. 로컬 액션, 질문 단계, 제출 문구도 있어요.
- 답 흐름은 채팅 쪽에서 확인해요. `src/screens/chat/chat.test.contract` 가 누르는 즉시 닫힘 → 202 따라가기, 거절 → 다시 열림 + 오류 문구를, `data/chat-session.test.ts` 가 200, 거절 코드별 문구, 기다리는 중에 보낸 메시지, POST 중 중지·지우기를 확인해요.
- `bun exact.mjs test web src/screens/a2ui/fixtures.test.contract`
