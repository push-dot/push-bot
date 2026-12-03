# Exact iOS: 나중에 붙은 자식이 박스 배경 아래로 들어가요

M0 게이트 G8(iOS에서 스트리밍 답의 말풍선 글이 안 그려짐)의 원인이에요. 마크다운, 스트리밍 속도, 텍스트 래스터와는 상관없어요. **배경을 따로 그리는 박스에 자식이 나중에 붙으면, 그 자식이 배경 레이어 아래로 들어가요.**

| 항목 | 값 |
|---|---|
| Exact | `db0da02c7ebfe55fa6b6e2606b23f9a7aceff863`(고정 커밋). `main` `1536e3c14`(2026-12-03)도 같은 코드예요 |
| 환경 | Xcode 27.2, iPhone 17 Pro 시뮬레이터, iOS 26.5 런타임 |
| 재현 앱 | [`fill-covers-late-children/repro/`](fill-covers-late-children/repro/) (Contract만 있고 데이터 소스·네트워크는 없어요) |
| Exact 수정 패치 | [`fill-covers-late-children/exact-fix.patch`](fill-covers-late-children/exact-fix.patch) |
| push-bot 우회 | `screens/chat/bubbles.contract` `BotBubble` |

## 무엇이 깨지는지

1. 모서리 반경이 둘 이상인 박스(`border-radius=20 border-bottom-left-radius=6`)는 배경을 자기 레이어에 칠하지 않아요. 배경만 담은 sublayer(`boxFill`, `BoxCornersIOS.swift` `applyCornerFill`)를 만들어 `insertBoxSublayer` 로 맨 아래에 넣어요.
2. 자식 뷰는 `PresenterIOS.swift` `placeChildren` 이 `container.insertSubview(child, at: i)` 로 넣어요. `i` 는 **서브뷰** 순서예요.
3. UIKit은 이 `i` 를 **sublayer** 순서로 써요. sublayer에는 뷰가 아닌 `boxFill` 도 있어서 순서가 하나씩 밀려요. 배경이 이미 있는 박스에 자식을 넣으면 자식은 매번 `boxFill` 바로 아래로 들어가고, 배경이 맨 위에 남아요.
4. 배경이 불투명하면 자식이 하나도 안 보여요. 크기 계산과 접근성 트리는 정상이라 말풍선 높이는 글만큼 커지고, VoiceOver는 글을 읽어요.

말풍선이 한 번에 만들어지면 자식이 먼저 들어가고 배경이 나중에 0번에 깔려서 정상으로 보여요. 스트리밍에서는 첫 토큰(`## `)이 블록을 만들지 않아 빈 말풍선이 먼저 생기고, 그 뒤 블록이 하나씩 붙어서 모두 배경 아래로 들어가요.

push-bot 계측 로그에서 확인한 말풍선 `#240` 의 sublayer 순서예요.

```
parent=#240 child=#244 i=0 subviews=0 sublayers=1 fillAt=0
parent=#240 child=#247 i=1 subviews=1 sublayers=2 fillAt=1
...
parent=#240 child=#335 i=4 subviews=4 sublayers=5 fillAt=4
ORDER #240: #244,#247,#253,#302,#335,FILL
```

### 게이트 결과와 맞춰 보기

| 게이트에서 본 것 | 설명 |
|---|---|
| 한 프레임이면 보이고, 3글자씩이면 비어요 | 한 프레임이면 블록이 말풍선과 함께 만들어져요. 3글자씩이면 말풍선이 블록보다 먼저 생겨요 |
| 25글자씩이면 보이는데, 이어받은 답은 첫 제목이 비어요 | 첫 프레임에 블록이 있으면 함께 만들어지고, 이어받기에서 다시 그린 말풍선은 블록이 나중에 붙어요 |
| 마크다운 없는 문단, 굵게만 있는 문단은 보여요 | 첫 토큰으로 문단 블록이 바로 생겨요 |
| 우회 셋(표시 기호만 있는 줄 건너뛰기, 블록 key에 모양 넣기, 등장 애니메이션 끄기)이 안 됐어요 | 셋 다 블록을 언제 넣는지를 바꾸지 않아요 |
| `test ios`·`agent` 의 스크린샷에는 글이 보여요 | 그 스크린샷은 뷰를 직접 다시 그려요(`Capture.capturing`). 레이어 순서와 상관없어요 |

표가 보인 이유는 따로 확인하지 않았어요. 표도 `boxFill` 아래에 있었는데(`#302`) 화면에는 보였어요.

## 증명 순서

1. `markup="markdown"` 텍스트 하나를 3글자씩 50ms로 늘리는 앱: 보여요. 마크다운 렌더러는 원인이 아니에요.
2. push-bot의 `splitBotText` 와 블록 뷰를 그대로 옮긴 앱(반경 하나, 반투명 배경): 보여요.
3. push-bot에서 재현(로컬 push-be + 게이트 프록시)하고 Exact 사본에 로그를 넣었어요. 래스터는 매번 만들어지고 마스크에 잉크가 있고 뷰·frame·tint·alpha도 정상이었어요. 그래서 레이어 순서를 봤고, 배경 레이어가 맨 위에 있었어요.
4. 재현 앱: 반경 둘 + 불투명 배경 박스에 300ms마다 줄을 하나씩 붙여요. 반경 하나인 박스는 보이고 반경 둘인 박스만 비어요. 반투명 배경(`-exact-fill`)이면 글이 비쳐 보여서 재현되지 않아요.

| 재현 앱, Exact 그대로 | 재현 앱, 패치 적용 |
|---|---|
| <img src="fill-covers-late-children/03-repro-before.jpg" width="200"> | <img src="fill-covers-late-children/04-repro-exact-fix.jpg" width="200"> |

## Exact 수정

`placeChildren` 이 인덱스 대신 이웃 서브뷰를 기준으로 넣어요(`insertSubview(_:aboveSubview:)`, `belowSubview:`, 첫 자식이면 `addSubview`). 자식끼리는 붙어 있고, 박스 레이어는 처음 넣은 자리(자식 아래)에 남아요. [`exact-fix.patch`](fill-covers-late-children/exact-fix.patch) 는 `db0da02` 에 `git apply` 로 적용돼요. 이 파일을 적용한 Exact로 재현 앱을 다시 빌드해 확인했어요. push-bot 스크린샷은 같은 로직에 로그를 더한 Exact 사본으로 찍었어요. Exact 자체 테스트(`host/apple` Swift 테스트)는 돌리지 않았어요.

```sh
cd <exact 체크아웃>
git apply <push-bot>/docs/exact-issues/fill-covers-late-children/exact-fix.patch
```

같은 방식(`insertSubview(_:at:)` 에 서브뷰 인덱스를 넘김)이 `VibrancyIOS.swift:69`, `GlassGroup.swift:351` 에도 있어요. 그 박스에 배경 레이어가 함께 있을 때만 같은 문제가 생기고, 이번에는 확인하지 않았어요.

| push-bot, Exact 그대로 | push-bot, 패치 적용 |
|---|---|
| <img src="fill-covers-late-children/01-pushbot-before-blank.jpg" width="200"> | <img src="fill-covers-late-children/02-pushbot-exact-fix.jpg" width="200"> |

## push-bot 우회

Exact가 고쳐질 때까지 `BotBubble` 은 블록·되돌리기·출처를 칠이 없는 안쪽 `column` 에 넣어요. 안쪽 `column` 은 말풍선과 함께 만들어지고 배경 레이어가 없어서, 그 안에 나중에 붙는 블록은 순서가 밀리지 않아요. 바깥 말풍선의 배경·반경·테두리 그림자·등장 애니메이션은 그대로예요. 간격(`gap=6`)은 안쪽 `column` 으로 옮겼어요.

먼저 해 본 방법은 안 됐어요. 배경을 맨 앞 절대 배치 자식(`position="absolute" inset=0`)으로 옮기면 자식 없는 박스라 뷰가 아니라 레이어로 그려지고, 같은 이유로 블록이 그 아래로 들어가요.

| 3글자씩 50ms | 중간에 끊긴 뒤 이어받기 |
|---|---|
| <img src="fill-covers-late-children/05-pushbot-workaround.jpg" width="200"> | <img src="fill-covers-late-children/06-pushbot-workaround-resumed.jpg" width="200"> |

같은 조건(반경 둘 + 배경 + 나중에 붙는 자식)인 곳은 push-bot에서 `BotBubble` 뿐이에요. 사용자 말풍선, 안내 말풍선, 서류 받기 말풍선, 파일 카드는 자식이 말풍선과 함께 만들어지고 바뀌지 않아요.

## 다시 돌리는 법

재현 앱:

```sh
mkdir /tmp/fill-repro && cp docs/exact-issues/fill-covers-late-children/repro/* /tmp/fill-repro/ && cp exact.mjs /tmp/fill-repro/
cd /tmp/fill-repro && EXACT=<exact 체크아웃> bun exact.mjs ios --run
```

push-bot 스트리밍(로컬 push-be가 `127.0.0.1:8798` 에 떠 있을 때):

```sh
UPSTREAM=http://127.0.0.1:8798 bun scripts/gate/stream-proxy.ts      # chore/ios-gate(#34)의 게이트 프록시
PUSH_BOT_API_ORIGIN=http://127.0.0.1:4799 bun exact.mjs agent ios "clock data" "tap hero" "clock +2000 real" \
  "type composer 마크다운 테스트" "tap composer-send" "clock +40000 real"
```

`agent` 가 실시간으로 기다리는 동안 `xcrun simctl io booted screenshot` 으로 찍어요. `agent` 의 `screenshot` 은 뷰를 직접 다시 그려서 빈 글도 보이게 찍어요.

## Exact 이슈 초안 (보내기 전 owner 확인)

expo/exact에 올리지 않았어요. 올릴지는 owner가 정해요.

> **iOS: children placed after a box's own fill layer are drawn under it**
>
> Exact `db0da02` (same code on `main` `1536e3c14`), iOS 26.5 simulator, Xcode 27.2.
>
> A box with corners of two radii and an opaque background paints its fill as a sublayer of its own (`applyCornerFill`, inserted at the bottom by `insertBoxSublayer`). `Presenter.placeChildren` then places child views with `container.insertSubview(child, at: i)`, where `i` is a subview index. UIKit applies that index to the layer's sublayers, which also hold the fill, so each child placed after the fill exists lands just below it. The fill ends on top and the children are hidden. Layout and accessibility are unaffected, and agent/test screenshots (`Capture`) still show the text, so tests pass.
>
> Repro (Contract only): two boxes start empty and gain a line every 300 ms. The box with `border-radius=20 border-bottom-left-radius=6` stays blank on iOS; the box with one radius shows four lines. A translucent fill (`-exact-fill`) lets the lines show through.
>
> ```contract
> component FillRepro
>   state shown = 0
>   task grow when shown < 4
>     every(300, tick)
>   action tick
>     shown = shown + 1
>   view
>     main padding=24
>       row gap=12
>         column flex=1 padding=12 border-radius=20 border-bottom-left-radius=6 background-color="light-dark(#eeeeee, #333333)"
>           for l in ["one", "two", "three", "four"].slice(0, shown) key=l
>             text l
>         column flex=1 padding=12 border-radius=20 background-color="light-dark(#eeeeee, #333333)"
>           for l in ["one", "two", "three", "four"].slice(0, shown) key=l
>             text l
> ```
>
> Fix: place each child by its neighbours (`insertSubview(_:aboveSubview:)` the previous child, `belowSubview:` the first, or `addSubview` into an empty container). Patch attached; verified on the simulator with the repro and with a streaming chat bubble. `VibrancyIOS.swift:69` and `GlassGroup.swift:351` use the same index form.
