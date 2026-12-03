# iOS 검증 게이트 G1~G8 (M0)

계획서 3장 M0의 G1~G8을 iOS 시뮬레이터에서 돌린 결과예요. 판정은 **됨**, **우회로**(다른 길로 됨), **안 됨**, **판정 불가**(이 환경에서 확인할 수 없음) 넷이에요.

## 환경

| 항목 | 값 |
|---|---|
| 날짜 | 2026-12-03 |
| Xcode | 27.2 (27B52), iOS SDK 27.2 |
| 시뮬레이터 | iPhone 17 Pro, iOS 26.5 런타임(이 맥에 있는 유일한 런타임). 27.x 런타임 없이 빌드·실행됐어요 |
| Exact | `db0da02c7ebfe55fa6b6e2606b23f9a7aceff863` (`scripts/exact-checkout.ts` 고정 커밋) |
| push-bot | `develop` `f519ea9` + 틴트 아이콘 수정(아래 "첫 빌드") |
| 서버 | staging `https://push-be-staging.youngjoon568.workers.dev` |

## 한눈에 보기

| # | 확인 항목 | iOS 판정 | 한 줄 근거 |
|---|---|---|---|
| G1 | `POST bots/:id/messages/stream` 을 `exactStream` 으로 읽기 | **됨** (staging 모델은 고장) | Bearer·JSON 본문으로 staging에 닿고, 프레임이 점진 도착하고, 401은 `unauthorized` 로 분류돼요. staging 모델이 매번 `PROVIDER_ERROR` 라 토큰 스트림은 게이트 프록시로 확인했어요 |
| G2 | `GET bots/:id/stream?after=` 이어받기 | **됨** | 끊긴 지 1.5초 뒤 `after=1004` 로 다시 붙어 나머지 5프레임을 받고 답이 끝까지 이어졌어요 |
| G3 | `secret.keep` Keychain 왕복 | **됨** | 앱을 다시 켜도, 지우고 다시 깔아도 로그인이 남아요. Keychain 접근 그룹 `SIMULATORX.app.push.bot` 에 항목 2개 |
| G4 | 푸시 토큰 | **판정 불가** (권한 창은 됨) | 첫 송신 뒤 알림 권한 창이 떠요. push-bot 전용 EAS 프로젝트 ID가 없어(`PUSH_BOT_EAS_PROJECT_ID` 비어 있음) Expo 토큰 교환과 `POST me/devices` 는 일어나지 않아요 |
| G5 | `@exact/purchases` 샌드박스 구매, JWS 얻기 | **판정 불가** | App Store Connect 상품이 없고 Exact 빌드는 StoreKit 구성 파일을 붙일 수 없어서 구매가 거절돼요. 거절 알림(본문만, 버튼 하나)은 확인했어요 |
| G6 | `push://postings/<id>` 열기 성공 여부 | **됨** | Push 앱이 없는 시뮬레이터에서 `openURL(…, "opener")` 가 `failed` 를 돌려주고 웹으로 열었어요 |
| G7 | multipart 업로드 (`exactBodyFrom`) | **됨** | 6,292,121바이트 PDF가 `exactBodyFrom` 으로 `POST sources` 201, 서버에서 받은 바이트가 원본과 같아요. 586바이트 파일은 바이트 본문으로 201 |
| G8 | 스트리밍 마크다운 | **안 됨** | 3글자씩 50ms 간격으로 오는 답(모델 토큰과 비슷한 크기)은 끝나고 나면 말풍선 글이 보이지 않아요. 표는 보여요. 한 번에 오거나 25글자씩 오면 보여요 |

G1이 "됨"이라 채팅 송신 방식은 바꾸지 않아도 돼요. G8은 출시 전에 고쳐야 해요(아래 "G8").

## 로그인

- staging에는 심사용 고정 번호를 쓸 수 없어요. push-be `bot-access.ts` 의 `reviewLogin` 은 `APP_ENV=production` 에서만 켜지는데 staging은 `APP_ENV=development` 예요(`services/core-api/wrangler.jsonc` `env.staging`). 그래서 심사용 번호로는 **판정 불가**예요.
- 대신 staging의 `PHONE_SMS_MODE=log` 를 썼어요. staging은 인증번호를 문자로 보내지 않고 Worker 로그에 `[sms] <번호> <코드>` 로 적어요. `wrangler tail push-be-core-staging --format json` 으로 코드를 읽어 앱에 입력했어요(Cloudflare 계정 권한이 있어야 해요). 로컬 push-be로 바꿀 필요가 없어서 모든 판정이 staging 대상이에요.
- 시험용 번호는 `+8210555012xx` 대역이에요. staging의 선착순 자리 1개를 썼어요.

## 첫 빌드

`bun exact.mjs ios --run` 첫 시도가 아이콘에서 멈췄어요.

```
host/apple: push-bot: icons[1]: assets/icon-1024-tinted.png is "monochrome" but has no transparent pixels,
so iOS's tinted icon would be a solid square; draw the glyph on a transparent background
```

Push 앱의 틴트 아이콘은 불투명한 회색조 그림이에요. 밝기를 알파로 옮긴 흰 그림으로 바꾸니 빌드가 지나갔어요(별도 PR). 그 밖에 준비에서 막힌 곳은 README에 적었어요. Homebrew `cargo` 가 PATH 앞에 있으면 `setup --check` 가 Rust를 `MISSING` 으로 보고, iOS 타깃과 Hermes 번들은 `setup --platform ios` 가 아니라 `exact.mjs setup` 이 받아요.

첫 빌드는 약 5분(cargo 186초, swift 68초)이고, 그 뒤 Contract·TS만 바뀌면 10초 안팎이에요. `target/` 은 5.5 GB예요.

## 게이트 프록시

staging의 모델이 매번 실패해서(아래 G1) 토큰 스트림, 이어받기, 마크다운은 `scripts/gate/stream-proxy.ts` 로 확인했어요. 앱을 `PUSH_BOT_API_ORIGIN=http://127.0.0.1:4799` 로 빌드하면 모든 요청이 그대로 staging으로 가고, 채팅 스트림 두 곳만 프록시가 push-be 모양의 프레임으로 답해요.

- `POST bots/:id/messages/stream`: `status`(queued, thinking) → `token` 여러 개 → `done`. 글자 수는 `STEP`(기본 3), 간격은 `TICK_MS`(기본 50ms, 초당 20회), 내용은 `TEXT`(기본은 제목·굵게·인라인 코드·목록·표·인용이 든 답)로 바꿔요.
- `GET bots/:id/stream?after=`: 그 턴의 `after` 다음 프레임부터 보내고, 남은 게 없으면 204.
- `curl 127.0.0.1:4799/__gate/next/drop` 은 다음 송신을 절반에서 끊고, `.../401` 은 다음 송신에 401을 돌려줘요.

```sh
bun scripts/gate/stream-proxy.ts                          # 4799, staging 으로 전달
PUSH_BOT_API_ORIGIN=http://127.0.0.1:4799 bun exact.mjs ios --run
```

## G1. POST SSE

**판정: 됨.** staging의 모델은 고장이라 따로 적어요.

1. staging 그대로: 앱이 `POST bots/<id>/messages/stream` 을 보냈고(Worker 로그에 기록), `생각 중 6초 … 10초` 상태 줄이 점진적으로 바뀐 뒤 `error` 프레임으로 끝났어요. 같은 요청을 curl로 보내도 `queued → thinking → error {code: PROVIDER_ERROR, "AI provider request failed"}` 예요. staging의 AI 공급자 문제라 앱 문제가 아니에요. [17](ios-gate/17-g1-staging-provider-error.jpg)
2. 게이트 프록시: 프록시 로그에 `POST … auth=bearer type=application/json body={"text":"마크다운 테스트"}` 가 찍혔고, 말풍선이 0.3초마다 커졌어요. 끝은 `done` 뒤 스트림 종료(`error`, `kind: Network`)로 오고, 상태 줄이 사라지고 보내기 버튼이 돌아와요. [18](ios-gate/18-g8-stream-frames.jpg)
3. 401: `__gate/next/401` 뒤 보낸 메시지는 `kind: Response, status: 401` 로 와서 `unauthorized` 로 분류되고, `seq` 가 없으니 이어받지 않고 `작업을 이어가지 못했어요. 다시 보내 주세요.` 로 끝나요. [05](ios-gate/05-g1-401.jpg)

남은 것: 송신 401은 토큰을 갱신해서 다시 보내지 않아요. 송신 전에 토큰을 갱신하는 구조라 평소엔 생기지 않지만, 서버가 세션을 끊으면 메시지 하나가 실패로 남아요.

## G2. 이어받기

**판정: 됨.** `__gate/next/drop` 뒤 보낸 메시지의 스트림을 seq 1004에서 끊었어요.

```
05:53:41.891Z POST /api/v1/bots/…/messages/stream auth=bearer … mode=drop
  drop after seq 1004
05:53:43.409Z GET /api/v1/bots/…/stream?after=1004 auth=bearer -> 5 frames
```

1.5초 뒤(`RESUME_DELAYS_MS` 첫 값 1초 + 연결) 끊긴 곳부터 다시 받아 답이 끝까지 그려졌어요. 같은 메시지를 다시 보내지 않았어요. [06](ios-gate/06-g2-resumed.jpg)

남은 것: 204로 끝나는 경우는 프록시가 지원하지만 이번 실행에서는 `done` 이 먼저 와서 쓰이지 않았어요. 단위 테스트(`domain/chat/resume.test.ts`)와 web 테스트가 덮어요.

## G3. Keychain

**판정: 됨.**

- 로그인 → 앱 종료 → 다시 실행: Bot 홈이 바로 떠요. [02](ios-gate/02-home-staging.jpg)
- 앱 삭제 → 다시 설치 → 실행: 로그인이 그대로예요. 삭제 뒤에도 시뮬레이터 Keychain(`keychain-2-debug.db`)에 `agrp = SIMULATORX.app.push.bot` 항목 2개가 남아 있었어요. iOS가 앱 삭제 때 Keychain을 지우지 않는 동작 그대로예요. [03](ios-gate/03-g3-after-reinstall.jpg)

남은 것(내가 정한 것): 재설치 뒤 로그인이 남는 것은 그대로 둬요. fo-mobile이 어떻게 하는지는 확인하지 않았어요. 지우고 싶다면 첫 실행 표시를 `secret.keep` 밖(앱 저장소)에 두고 없으면 세션을 지우는 방식이 필요해요.

## G4. 푸시 토큰

**판정: 판정 불가.** 확인한 것과 못 한 것을 나눠요.

- 됨: 첫 Bot 송신 뒤 `'Push Bot'에서 알림을 보내고자 합니다.` 시스템 창이 떠요(#29 첫 항목). [17](ios-gate/17-g1-staging-provider-error.jpg)
- 못 함: `PUSH_BOT_EAS_PROJECT_ID` 가 비어 있어서 `getExpoPushTokenAsync` 가 보낼 프로젝트가 없어요. `POST me/devices` 는 staging 로그에도 프록시 로그에도 없어요. Push 앱의 EAS 프로젝트로 교환해 보는 것은 다른 앱의 프로젝트에 토큰을 남기는 일이라 하지 않았어요.
- Exact 문서(`reference.md` "getExpoPushTokenAsync")는 APNs 토큰을 Expo 토큰으로 바꾸는 길을 공식으로 제공해요. 시뮬레이터 토큰은 sandbox라 `APNS_SANDBOX=1` 로 빌드해야 해요.

다음 단계: push-bot 전용 EAS 프로젝트를 만들어 ID를 `.env.local` 에 넣고, 시뮬레이터(`APNS_SANDBOX=1`)와 실기기 development 빌드에서 `POST me/devices` 와 `xcrun simctl push` 수신을 확인해요.

## G5. 구매

**판정: 판정 불가.**

- `나 › 플랜 › ULTRA로 업그레이드` 를 누르면 StoreKit이 상품을 찾지 못해 `결제하지 못했어요. 잠시 후 다시 시도해 주세요.` 알림이 떠요. 본문만 있고 버튼은 `닫기` 하나예요(#28 마지막 항목). [15](ios-gate/15-g5-refused.jpg)
- StoreKit 구성 파일(`.storekit`)은 Xcode 스킴에 붙여야 쓰여요. Exact는 Xcode 스킴 없이 빌드하고, Exact 자신의 구매 체크리스트(`packages/purchases/test/checklist.md` "The StoreKit configuration suite")도 ad hoc 서명에서는 StoreKit 서비스가 거부해서 못 했다고 적어요.
- 그래서 `apple.jwsRepresentation` 이 push-be가 받는 `signedTransaction` 인지는 App Store Connect 상품과 샌드박스 계정이 있는 실기기에서 확인해야 해요.

## G6. 다른 앱 열기

**판정: 됨.** `지원함 › 채용공고 보기` 는 `openURL("push://jobs", "opener")` 를 불러요. 시뮬레이터에는 Push 앱이 없어서 `opener` 가 `failed` 를 받고 `https://push-fo-web.youngjoon568.workers.dev/jobs` 를 Safari로 열었어요. 앱이 열기 실패를 알 수 있으니 계획서의 "열기 시도 → 실패 시 웹"을 그대로 써요. [11](ios-gate/11-g6-web-fallback.jpg)

남은 것: Push 앱이 깔린 기기에서 성공 쪽(앱이 열리고 웹은 안 열림)은 실기기에서 봐야 해요.

## G7. 첨부 업로드

**판정: 됨.** `자료함 › 서류 올리기 › 파일에서 고르기` 로 시뮬레이터 `나의 iPhone` 의 PDF를 골랐어요.

| 파일 | 크기 | 경로 | 결과 |
|---|---|---|---|
| `게이트 큰 이력서.pdf` | 6,292,121 B | `app:/tmp/upload/<id>.multipart` → `exactBodyFrom` | 201, `GET sources/:id/content` 가 같은 6,292,121 B를 돌려줌 |
| `게이트 이력서.pdf` | 586 B | 바이트 본문 | 201 |

[12](ios-gate/12-g7-6mb-uploaded.jpg)

이때 깨진 것 두 개를 찾아 고쳤어요(별도 PR).

1. 한글 파일 이름이 풀어쓴 자모(NFD)로 저장됐어요. iOS 파일 앱이 이름을 NFD로 주고 push-bot이 그대로 보냈어요. staging에 `'게이트 큰 이력서.pdf' NFD` 로 남았어요. 이제 올릴 때 NFC로 바꿔요. 고친 뒤 올린 `게이트 이력서.pdf` 는 NFC로 저장됐어요.
2. 자료함 시트의 공유가 올린 파일을 확장자 없는 이름(화면 제목)으로 받아서, 공유 시트가 종류 없는 `파일` 로 보였어요. 이제 파일 자신의 이름으로 받아서 `PDF 문서 · 586바이트`, 미리보기와 함께 떠요. [13 고치기 전](ios-gate/13-share-before.jpg) · [14 고친 뒤](ios-gate/14-share-after.jpg)

## G8. 스트리밍 마크다운

**판정: 안 됨.** 출시 전에 고쳐야 해요.

| 프레임 크기·간격 | 결과 |
|---|---|
| 답 전체를 한 프레임 | 제목·굵게·목록이 모두 보여요 [08](ios-gate/08-g8-one-frame.jpg) |
| 25글자씩 50ms | 보여요 [07](ios-gate/07-g8-25-chars.jpg). 같은 크기라도 중간에 끊겨 이어받은 답은 첫 제목이 비었어요 [06](ios-gate/06-g2-resumed.jpg) |
| 25글자씩 700ms | 보여요 |
| 3글자씩 50ms, 마크다운 없는 문단 | 보여요 |
| 3글자씩 50ms, 굵게만 있는 문단 | 보여요 |
| 3글자씩 50ms, 문단 + 목록 | 문단이 비고 목록은 보여요 [10](ios-gate/10-g8-list-blank.jpg) |
| 3글자씩 50ms, 제목·문단·목록·표 | 글이 모두 비고 표(`scroll` 안)만 보여요 [09](ios-gate/09-g8-3-chars-blank.jpg) |

- 글이 비어도 접근성 트리에는 글이 그대로 있어요(`마크다운 확인`, `첫째 항목` …). 그리지 않는 것만 문제예요. 말풍선 높이는 글만큼 커져요.
- 목록을 스크롤해서 행을 다시 그려도, 앱을 다시 그려도(다른 메시지가 와도) 돌아오지 않아요.
- `test ios`(가상 시계)로는 같은 프레임을 넣어도 재현되지 않아요. 실제 시간으로 갱신될 때만 생겨요.
- 해 본 우회 셋은 모두 안 됐어요. (1) 표시 기호만 있는 줄(`-`, `##`)을 블록으로 만들지 않기, (2) 블록 `key` 에 모양(종류·줄 수)을 넣어 매번 새로 만들기, (3) 말풍선 등장 애니메이션 끄기. 그래서 코드는 바꾸지 않았어요.
- Exact 쪽 문제로 보고 `bun exact.mjs feedback note` 로 남겼어요(보내기는 owner 확인 뒤).

다음 단계(추천): 스트리밍 중 말풍선 갱신을 줄 단위(또는 250ms)로 묶어서 갱신 횟수를 줄이는 방법을 시험해요. 25글자 묶음은 보였어요. 그래도 이어받기 뒤 빈 제목이 나왔으니, Exact에 최소 재현을 보내 원인을 확인하는 것이 먼저예요.

## PR별 "iOS 확인 필요"

#1~#31 본문에서 iOS 확인이 필요하다고 적은 곳은 #13, #26, #28, #29, 그리고 `docs/screens/chat.md` "iOS에서 확인할 것" 이에요. 나머지 PR은 "verify ios 못 함"만 적었어요.

| PR | 항목 | 결과 |
|---|---|---|
| #13 | `+` → 파일에서 고르기 → 문서 선택기 | 됨(자료함 경로로 확인) |
| #13 | 4 MiB 아래 바이트 본문, 4~16 MiB `exactBodyFrom`, 한글 이름 그대로 | 됨. 한글 이름은 NFD로 깨져서 고쳤어요 |
| #13 | 16 MiB 넘는 파일 거절 | 안 봄 |
| #13 | 자료함 상세 공유(올린 파일) | 고쳐서 됨(확장자). 첫 시도는 토큰 만료 401 → 갱신 → staging 500으로 실패, 다시 누르면 200 |
| #13 | 결과 파일 미리보기·공유, 프로필 PDF, 문서 PDF, 마무리 안 된 문서 | 판정 불가(staging 모델 고장으로 결과 파일·문서가 없음) |
| #13 | diff 카드 검토 시트, 되돌리기 | 판정 불가(같은 이유) |
| #26 | `share` 빌드, AppDrop 설치 | 안 봄(Expo 로그인 필요) |
| #28 | `purchasesStatus()` 가 `app-store`, 구매 시트 | 업그레이드 버튼이 보여요. 구매는 판정 불가(G5) |
| #28 | 한 버튼 알림(본문만) | 됨 |
| #28 | 구독 관리 열기, 구매 복원, Ask to Buy, 화살표 SF Symbol | 안 봄 |
| #29 | 첫 송신 뒤 권한 창 | 됨 |
| #29 | Expo 토큰, `POST me/devices`, 푸시 탭, 로그아웃 해제 | 판정 불가(G4) |
| chat.md | `공고 링크` 칩 붙여넣기 허용, 카드 공고 열기 | 안 봄 |

## 그 밖에 본 것

- 동의 시트(`Bot을 쓰려면 동의가 필요해요`)가 화면 거의 전체 높이로 떠요. #12는 iOS에서 내용 높이 시트로 뜬다고 적었어요. fo-mobile과 나란히 비교해야 해요. [16](ios-gate/16-consent-sheet.jpg)
- `pushbot://bots/<id>` 를 처음 열 때 시스템이 `'Push Bot'에서 열겠습니까?` 를 물어요. 두 번째부터는 묻지 않아요(iOS 동작).
- 자동화 메모: Bot 홈의 Push Bot 카드, 머리의 종·`+`, 나 탭의 행은 `link` 라 XCUITest 스냅샷이 누를 대상으로 잡지 않아요. 좌표로 누르거나 `pushbot://` 링크로 열었어요. 한글은 시뮬레이터 키보드가 한국어일 때 두벌식 자판 글자(`es-hangul` `convertHangulToQwerty`)로 쳤어요.

## 다시 돌리는 법

```sh
export PATH=~/.cargo/bin:~/.bun-1.4.2/bin:$PATH
bun run setup && bun .exact/checkout/scripts/exact.mjs setup
bun .exact/checkout/scripts/exact.mjs setup --check --platform ios
bun exact.mjs ios --run                                        # staging (G3, G5, G6, G7)
wrangler tail push-be-core-staging --format json | grep sms    # 인증번호 (push-be services/core-api 에서)
bun scripts/gate/stream-proxy.ts &                             # G1, G2, G8
PUSH_BOT_API_ORIGIN=http://127.0.0.1:4799 bun exact.mjs ios --run
```
