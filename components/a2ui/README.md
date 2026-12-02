# components/a2ui

Bot 카드(A2UI 표면)를 그리는 Contract 렌더러예요. 채팅 화면이 표면 하나마다 `A2uiSurface` 를 하나씩 그려요. 모양, 간격, 색은 fo-mobile `modules/push-a2ui/ios/PushComponents.swift`(Push 컴포넌트)와 a2ui SwiftUI 기본 카탈로그(Row, Column, Card…)를 따라요.

## 채팅이 부를 인터페이스

```contract
use A2uiSurface from "../../components/a2ui/surface.contract"
use A2uiEffect from "../../components/a2ui/shapes.contract"

A2uiSurface(botId=botId, surfaceId=r.id, kind=r.surfaceKind, messages=r.text, interactive=(waitingOn == r.id), busy=busy, newestResult=newestResultId, answered=onAnswered, local=onLocal)

action onAnswered(surfaceId: string, picked: string[], resumed: bool)
  // reduce(state, {type: 'answer', ...}) 로 표면을 닫고, resumed 면 GET stream?after= 로 따라가기
action onLocal(effect: A2uiEffect)
  // 아래 표의 effect.type 마다 처리
```

| prop | 타입 | 뜻 |
|---|---|---|
| `botId` | `string` | 답을 보낼 Bot. `POST bots/{botId}/approvals/{surfaceId}` |
| `surfaceId` | `string` | 채팅 `surface` 항목의 `id`(= a2ui 프레임의 `surfaceId`, 답할 카드 id) |
| `kind` | `string` | 프레임의 `kind`(`approval`, `choice`, `plan`, …). 채팅 행의 `surfaceKind` |
| `messages` | `string` | 프레임의 `messages` 를 `JSON.stringify` 한 값. 채팅 행의 `text`(#9 의 `rowsOf` 가 이미 이렇게 만들어요). 같은 표면에 새 스냅숏이 오면 새 문자열을 넘겨요 |
| `interactive` | `bool` | 이 표면이 지금 답을 받는 표면인지. `run.phase == 'awaiting'` 이고 `run.surfaceId` 가 이 표면일 때만 `true`. 다른 표면은 `/open` 이 `true` 여도 누르면 아무 일도 없어요 |
| `busy` | `bool` | 채팅이 실행 중인지. `apply`, `retry_save` 는 실행 중이면 메시지를 보내지 않아요 |
| `newestResult` | `string` | 가장 최근 result 표면의 `surfaceId`(없으면 `""`). `retry_save` 는 가장 최근 결과 카드에서만 동작해요 |
| `answered` | `action` | 서버가 답을 받았을 때(2xx) `answered(surfaceId, picked, resumed)` 로 불러요. `picked` 는 보낸 id(`optionIds`, 없으면 `[optionId]`), `resumed` 는 202(실행 재개) 여부예요. 렌더러는 이미 표면을 닫았어요(`/open` false, `/picked`) |
| `local` | `action` | 서버로 가지 않는 동작을 `local(effect)` 로 넘겨요 |

컴포넌트는 `key=r.id` 로 그려 주세요. #9 의 `SurfaceRow` 자리에 이 한 줄을 넣으면 돼요. 사용자가 고른 값(데이터 모델에 쓴 값)과 오류 문구는 그 인스턴스의 상태예요.

### `local(effect)` 의 `effect.type`

로컬 액션 6종(`open_review`, `share`, `result_action`, `open_plan`, `change`, `open_posting`)을 `domain/a2ui` 의 `localEffect` 가 아래 효과로 바꿔요. `none` 은 오지 않아요.

| `type` | 채워지는 필드 | 채팅이 할 일 |
|---|---|---|
| `openReview` | `documentId`, `lines` (`{sign, text}`) | 수정 내용 전체 보기 시트 |
| `openDocument` | `documentId` | 서류 열기(`result_action view`, 파일 행) |
| `share` | `documentId`, `name` | 서류 파일 공유 |
| `openPlan` | | 플랜 화면(`/me/plan`) |
| `openPosting` | `postingId` | 공고 열기 |
| `change` | `text` (바꿀 자료 이름) | 자료 고르기 |
| `convert` | `documentId` | `POST documents/{documentId}/profile` |
| `send` | `text` | 이 문장을 채팅 메시지로 보내기(`apply`, `retry_save`) |

## 렌더러가 스스로 하는 것

- 입력: PushChoice 선택, TextField, CheckBox, ChoicePicker, Slider, DateTimeInput 의 값은 데이터 모델 경로(`{path}` / `{@path}`)에 쓰여요. 렌더러는 쓰기(`A2uiEdit`)를 모아 두고, `a2uiView` 소스가 서버 모델 위에 순서대로 다시 적용해서 그려요. 바인딩이 없는 입력은 `/_local/<id>` 에 써요.
- 답: `answer` 를 누르면 `a2uiAnswer` 가 `answerRequest` 로 `POST bots/{botId}/approvals/{surfaceId}` 를 보내요. 2xx 면 `/open` false, `/picked` 를 쓰고 `answered` 를 불러요.
- 실패: 카드 아래에 문구와 버튼이 나와요. `APPROVAL_EXPIRED` 는 `다시 요청`(`POST .../approvals/{surfaceId}/retry`, 성공하면 다시 답할 수 있어요), 연결 실패처럼 알 수 없는 오류는 `다시 시도`(같은 답을 다시 보내요), `APPROVAL_ALREADY_RESOLVED`·`APPROVAL_SUPERSEDED` 는 문구만 보여요.
- PushChoice 의 질문 단계(`1/N`, `다음`)와 PushFit 의 `항목별 점수 보기` 는 컴포넌트 상태예요.

## 구조

| 파일 | 하는 일 |
|---|---|
| `surface.contract` | `A2uiSurface`: 소스 `a2uiView`, 답·재요청 mutation, 쓰기 모음, 실패 문구 |
| `levels.contract` | `A2uiLevel1`…`A2uiLevel4`. `scripts/a2ui-gen.ts` 가 만들어요 |
| `box.contract` | 컨테이너(Row, Column, List, Card, Button, Tabs, Modal) |
| `leaf.contract` | 자식이 없는 노드를 종류별 컴포넌트로 보내요 |
| `basic.contract` | 기본 카탈로그: Text, Image, Icon, Video, AudioPlayer, Divider, TextField, DateTimeInput, CheckBox, ChoicePicker, Slider, 그리고 지원하지 않는 카드 대체 뷰 |
| `push-*.contract` | Push 카탈로그: PushChoice, PushTodo, PushDiff, PushPlan, PushFit, PushDocument, PushJobCard |
| `parts.contract` | 여러 컴포넌트가 같이 쓰는 버튼, 링크, 제목, 캡션 |
| `shapes.contract` | `domain/a2ui/view.ts` 의 뷰 모델과 같은 shape |
| `preview.contract` | 테스트·스크린숏용 라우트 `/a2ui-preview/:id`. 앱에서는 아무것도 그리지 않고 테스트가 `a2uiPreviewFrame` 을 답해요 |
| `sources.ts` | `a2uiView`, `a2uiAnswer`, `a2uiRetry`, `a2uiPreviewFrame` |

### 트리를 깊이 4까지만 그려요

Contract 는 컴포넌트가 자기 자신을 쓰는 것을 거절해요(`syntax-inline-depth`: "a component cannot recurse (LLP 1017.002)"). shape 도 재귀할 수 없어요. 그래서

1. `domain/a2ui/view.ts` 의 `flatten` 이 트리를 루트부터 목록으로 펴고, 자식은 id 로 가리켜요.
2. `A2uiLevelK` 가 깊이 K 의 노드를 그리고 자식을 `A2uiLevel(K+1)` 에 넘겨요. 깊이 4 에서 자식이 있는 컨테이너는 `flatten` 이 Unsupported 로 바꿔요. 지금 서버 카드는 깊이 2 까지예요.
3. 레벨마다 다음 레벨을 한 곳에서만 불러요. 컴포넌트는 펼쳐서 컴파일되기 때문에, 부르는 곳이 둘이면 그 아래 레벨이 두 배가 돼요(처음 시도에서 컴파일이 3GB·2분을 넘겼어요).

레벨이나 픽스처 테스트를 바꿀 때는 `bun scripts/a2ui-gen.ts --write` 로 다시 만들어요. `bun test` 가 최신인지 확인해요.

## 테스트

- `fixtures.test.contract`(생성): `domain/a2ui/fixtures` 23개 × 두 버전(46개)을 미리보기 라우트로 그리고, 노드마다 testId 와 글자를 확인해요. 열린 카드 5종(× 두 버전)은 누른 뒤 보낸 id 가 `-answered` 픽스처의 `/picked` 와 같은지, 카드가 그 값으로 닫히는지 확인해요. 로컬 액션, 실패와 재요청, 질문 단계도 있어요.
- `bun exact.mjs test web components/a2ui/fixtures.test.contract`
