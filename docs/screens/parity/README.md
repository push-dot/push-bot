# fo-mobile과 push-bot 나란히 비교 (iOS 시뮬레이터)

왼쪽이 fo-mobile, 오른쪽이 push-bot이에요. 파일은 `<light|dark>-<화면>.png` 한 장에 두 앱이 같이 있어요. 고치는 일은 이 PR에 없고, 아래 차이 목록만 남겨요.

## 어떻게 찍었나

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 기기 | iPhone 17 Pro 시뮬레이터, iOS 26.5 (Xcode 27.2) | 같음 |
| 빌드 | `ios/` 를 고치지 않고 `xcodebuild -derivedDataPath /Volumes/Untitled/xcode-derived/fo-mobile-parity` (Debug), Metro는 `EXPO_PUBLIC_API_MOCK=1` | `bun exact.mjs ios --sim parity-pb`, `PUSH_BOT_API_ORIGIN=http://127.0.0.1:8787` |
| 데이터 | fo-mobile 내장 mock(`src/mock`) | 로컬 push-be(`scripts/smoke/push-be-local.ts`, Postgres) 에 mock과 비슷하게 넣은 Bot 6개, 기억 3개, 링크 3개, 서류 4개, 지원 3건 |
| 로그인 | mock 은 아무 번호 | 로컬 SMS 기록기(`/__smoke/sms`) 의 인증번호. staging 계정은 쓰지 않았어요(심사용 번호가 production 전용이고 staging 번호·토큰이 없어요). |
| 해상도 | 시뮬레이터가 화면 없이(headless) 떠서 `simctl io screenshot` 이 멈춰요. XcodeBuildMCP 캡처(368×800)만 쓸 수 있어 해상도가 낮아요. 두 앱 모두 같은 방법이에요. | |

fo-mobile 은 저장소 코드를 읽기만 했고, 캡처 중 `git status` 가 깨끗해요. 화면 아래 `Open debugger to view warnings` 는 개발 빌드의 LogBox 토스트라 앱 디자인이 아니에요.

## 차이 목록

크기: S(문구·간격·색 한두 곳), M(화면의 한 덩어리), L(기능이나 구조).

| 화면 | 차이 | 크기 |
|---|---|---|
| 로그인 | fo는 Google·Apple·GitHub 로 시작하기 + 작은 `휴대폰 번호로 시작하기` 링크. push-bot은 휴대폰 번호 버튼 하나(보라색 큰 버튼). 네이티브 로그인은 iOS 실기기가 필요해요 | L |
| 약관 문서 | 해결(#36, 캡처 `docs/screens/parity-auth/`): 글자 크기·제목·목록 들여쓰기·원형 뒤로 버튼·아래 `동의하기` 고정 버튼을 fo 코드에 맞췄어요. 남은 차이는 줄 바꿈(fo 단어 단위, push-bot 글자 단위) | S |
| 약관 동의 | 해결(#36): 줄 높이 48(fo `TERM_CHECK.minHeight`)과 오른쪽 `›`, 원형 뒤로 버튼. 이 표의 fo 캡처는 줄 간격 44로 찍혀 있어요(fo 코드 값은 48이라 코드를 기준으로 했어요) | S |
| Bot 홈 | 맞췄어요(#39). 행의 상태 점·경고 배지·안 읽음 점·마스코트 표정이 로컬 push-be 실제 실행 상태로 나와요. 목록 아래 폴더 + 검색 알약이 탭 바 위에 늘 보이고, 키보드가 올라오면 키보드 위 8에 붙어요(`light-bot-home-keyboard`). 폴더는 `자료함` 탭을 열어요. 머리 왼쪽 알림 종은 탭 구조 차이라 의도예요. 처음 캡처의 목록이 약 14pt 낮았던 건 머리가 `min-height=60` 에 세로 패딩 8+8 을 더해 76이었기 때문이에요. 이제 fo `bot-home-header.tsx:54-62` 처럼 60(패딩 포함)에 가로 16만이고, 목록이 62 + 60 = 122 에서 시작해요 | - |
| Bot 홈 (빈 상태) | fo 캡처에는 빈 상태가 없어서 비교 못 했어요(push-bot만 `light-bot-home-empty`) | - |
| 새 Bot | 맞췄어요. 마스코트 120과 `이름` 이 남은 공간 가운데, 견본 7 + 4(46 칸, 8 간격, 선택 링 44), 검색 칸과 56 높이 만들기 버튼이 아래에 붙어요 | - |
| 채팅 머리 | 고쳤어요(`light-chat-thread`). 버튼은 fo처럼 44 글라스 원, 화면 끝에서 16, 내비 막대 높이에 놓이고 `⋯` 는 원 없는 점 세 개예요. 가운데 알약(마스코트 + 이름)을 누르면 프로필이에요. 왼쪽은 탭 구조라 fo의 `≡`(Bot 홈) 대신 뒤로(`‹`)를 두고 모양·크기만 맞췄어요 | - |
| 채팅 아래 | 고쳤어요. 채팅과 채팅 위 시트에서는 탭 바를 숨겨 입력창이 fo와 같은 자리(맨 아래, 안전 영역 + 6)에 있어요 | - |
| 채팅 동의 시트 | 고쳤어요(`light-chat-consent`). fo처럼 내용 높이에 맞춘 시트(`fitToContents`)에 손잡이가 있어요. 전에는 화면 전체 높이였어요 | - |
| 채팅 빠른 시작 | 칩과 입력창 사이를 fo의 8로 맞췄어요(전에는 24). 칩 크기·간격은 아래 코드 대조표대로 같아요. fo mock 에는 빈 대화가 없어 그림 비교는 push-bot 쪽만 있어요(`light-chat-empty`) | - |
| Bot 프로필 | 맞췄어요. 머리의 이름 중복을 뺐고, 공고(마감일)·적합도 줄은 push-be `GET bots/:id` 의 `posting`·`fit` 그대로예요(#35 때는 시험 Bot 에 공고가 없었어요). 줄 높이 56(패딩 포함), 알림 스위치는 보라색이에요 | - |
| 색 시트 | 맞췄어요(#39). 내용 높이 시트(`navigationDetent="fit-content"`)에 손잡이, UIKit 글라스 바탕, 가운데 제목, 견본 6 + 5(28 점, `bg` 로 채운 선택 링), `적용` 아래 20(fo `sheet-scale.ts:7` 이 홈 띠를 지우고 20 을 남기는 것과 같게, 홈 띠만큼 아래 여백을 줄여요). 시트를 열 때 프로필이 스택에서 빠지던 문제도 고쳤어요 | - |
| 자료함 | (고침) 머리는 가운데 `자료함`(owner 결정: 탭 이름과 같게, fo는 `자료`) + 오른쪽 `+`(탭 화면이라 왼쪽 `×` 자리는 비워요), 묶음 제목은 `서류 8` 처럼 이름 옆 개수, 행 사이 줄 없음, 행 왼쪽 20. 시험 데이터를 fo mock 처럼 Bot이 만든 파일 8개·북마크 6개로 넣어 부제가 `11월 2일 · 모아페이 Bot이 만듦` 으로 같아요. 남은 차이: fo는 모달, push-bot은 탭 화면(의도) | - |
| 자료 상세 | (고침) 손잡이가 있는 내용 높이 시트, `×`·공유 없음, `종류 2쪽 · 312KB`·`만든 곳`·`수정`·`쓰인 대화` 네 줄. 아래로 끌면 닫히고 같은 행을 다시 누르면 다시 열려요(시뮬레이터에서 확인) | - |
| 서류 보기 | (고침) 종이 미리보기(이름, 연락처, 소개, 경력, 프로젝트 막대, 기술 스택), 머리는 뒤로 원 + 가운데 이름 + 공유·`⋯` 알약, `1 / 2` 쪽 표시, 아래 `Bot한테 보내기`·`지원용 프로필로 전환`. 남은 차이: fo mock 은 경력 설명 두 줄이 있는데 push-be `profile-draft` 는 경력 설명을 주지 않아 막대로 둬요(fo-mobile 실제 API 경로와 같아요). fo 제목 `서류 보기` 는 mock 이 파일 이름을 못 줄 때의 기본값이에요 | - |
| 계정 | fo는 Bot 홈 아바타를 누르면 모달 `계정`(큰 아바타, `PRO`, `이번 달 사용량 64%`). push-bot은 `나` 탭(큰 제목 `나`, `FREE`). 구조는 의도. 줄 이름은 fo가 값(`백엔드 엔지니어`, `4년차`)을, push-bot이 빈 값 이름(`희망 직무`, `연차`)을 보여요(데이터 차이) | S |
| 말투·실행 방식 | fo는 `그대로 ›`·`자동 ›`(이름 없이 값만), push-bot은 `말투 그대로 ⌃⌄` 처럼 이름 + 메뉴 화살표 | S |
| 플랜 | 머리가 fo는 가운데 제목 `플랜` + 두 줄 큰 문구, push-bot은 왼쪽 작은 제목 + 한 줄 문구. 현재 플랜 표시는 데이터 차이(PRO / FREE). 카드·배지·`ULTRA로 업그레이드` 는 같아요 | S |
| 사용량 | fo는 `Bot별`(모아페이 28% 등) 줄이 있고, push-bot은 사용량 0 이라 줄이 없어요(데이터 차이 가능성, 사용량을 넣은 뒤 다시 봐야 해요) | S |
| 기억 | 내용·구조 같음. 제목 위치만 다름(가운데 vs 왼쪽 작게) | S |
| 설정 | fo는 맨 위 계정 줄(`김서준 · Google 계정으로 로그인`)과 `프로필 공개` 스위치가 있고 스위치가 **보라색**(`switch.ios.tsx` `trackColor true = c.ac`). push-bot은 계정 줄이 없고 iOS 기본 **초록** 스위치, 대신 `Bot` 묶음(`내 자료 읽기 허용` 등)이 있어요 | M |
| 화면 머리 전반 | fo는 시트 안 가운데 제목(`사용량`, `기억`, `설정`), push-bot은 뒤로 버튼 아래 왼쪽 작은 제목. 모든 `나` 탭 하위 화면이 같은 차이를 가져요 | M |
| 지원함 | fo는 Bot 흐름에 지원 내역 화면이 없어요(Push 앱 `마이 > 내 활동`). push-bot 쪽만 캡처했어요(`light-applications`) | - |
| 다크 | 위 차이는 모두 다크에서도 같고, 다크에서만 생기는 차이는 못 찾았어요 | - |

## 데이터를 맞추지 못한 화면

로컬 push-be 에는 LLM 키가 없고 대화 기록은 AI 서비스의 자체 저장소라서, 아래는 같은 상태로 만들 수 없었어요.

| 화면 | 이유 |
|---|---|
| 채팅 스트리밍 중, 승인 카드, 첨부 결과(서류 검토·파일) | 모델 답이 없어요. fo-mobile 은 mock 이 줄 대본(`src/mock/bot-scripts`)으로 보여 줘요. push-bot 쪽은 `docs/screens/chat*`, `a2ui-*` 의 웹 캡처가 있어요. `light-chat-card`·`dark-chat-card` 는 fo-mobile 만 있어요 |
| 채팅 대화 기록 | 넣은 `messages` 행은 Bot 홈의 마지막 줄에는 나오지만 채팅 화면 transcript 로는 읽히지 않아 대화가 비어 있어요. Bot 홈의 상태 배지는 실행 상태가 있어야 해서 못 맞췄어요 |
| 사용량 64%, PRO 플랜 | 결제·사용량 기록을 넣지 않았어요 |
| 예약한 일 시트, 허용 사이트 시트 | fo 라이트 캡처가 렌더 지연으로 어긋나 비교 쌍을 못 만들었고(`dark-bot-schedules` 는 fo 만 있어요), push-bot 은 찍지 못했어요 |
| 로그인 다크(push-bot), 약관 라이트(fo-mobile) | 로그아웃 상태를 다시 만들지 못했어요 |

## fo-mobile 코드·토큰 대조

| 항목 | fo-mobile | push-bot | 같은가 |
|---|---|---|---|
| 스위치 켜짐 색 | `shared/components/switch.ios.tsx:18` `trackColor={{ true: c.ac, false: c.fill2 }}` | `settings.contract` `input switch`(iOS 기본 초록) | 다름 |
| 화면 머리 | 시트 `헤더` 가운데 제목 | `nav` 뒤로 + 왼쪽 제목 | 다름 |
| Bot 홈 행 | 마스코트 52, 이름 16/22 `700`, 마지막 줄 14/20 | `docs/screens/bots.md` 표와 같음 | 같음 |
| 색 견본 개수 | 11색 | 11색 | 같음 |
| 플랜 카드 | ULTRA `추천` 배지, 현재 플랜에 `지금 쓰는 중` | 같음 | 같음 |
| 채팅 머리 버튼 | `shared/utils/constants.ts:25` `XL_CHROME.regular.button` 44, `features/chat/constants.ts:512` `chevron.left`, `shared/components/constants.ts:106` `ellipsis` | `screens/chat/chat.contract:454-463` 44 원, `symbol:back`, `symbol:ellipsis` | 같음(아이콘 크기는 fo 코드에 값 없음) |
| 채팅 이름 알약 | `features/chat/constants.ts:508` `HEADER_PILL` 최대 210, 마스코트 32, 왼쪽 6 오른쪽 14 | `screens/chat/chat.contract:457` 같은 값 | 같음 |
| 채팅 탭 바 | `bot-chat-thread.tsx:76-114` 탭 바 없음 | `app.contract:167` `display="none"` (`ownsChat`) | 같음 |
| 동의 시트 높이 | `shared/navigation/sheet-options.ts:9-12` `formSheet`, `fitToContents`, 손잡이 | `screens/chat/stack.contract:11-12` `fit-content`, `visible` | 같음 |
| 빠른 시작 칩 | `features/chat/constants.ts:823,639,641` 52, 30, 그림자 16, 아래 -16; `quick-start-row.tsx:39-41` 12/20/8, 줄 16 | `screens/chat/quick.contract:17-21` 같은 값 | 같음 |

해상도가 낮아 간격은 눈으로 맞춰 봤고, 숫자로 잰 값은 `docs/screens/bots.md` 의 줄 단위 표를 따라요.

## 다시 만들려면

```sh
# fo-mobile (읽기 전용 소스, 산출물은 저장소 밖)
cd <push-fe>/apps/fo-mobile
# Xcode 27.2 는 A2UISchemaGenerator 를 SwiftPM 플러그인 경로에 안 만들어서 먼저 빌드해 둬요:
#   swift build --product A2UISchemaGenerator --scratch-path <tmp>  →  <derived>/Build/Products/Debug/ 에 복사
xcodebuild -workspace ios/Push.xcworkspace -scheme Push -configuration Debug -sdk iphonesimulator \
  -destination "id=<udid>" -derivedDataPath <derived> -skipPackagePluginValidation build
EXPO_PUBLIC_API_MOCK=1 npx expo start --port 8081   # 앱이 localhost:8081 을 봐요
# push-bot
PATH=$HOME/.cargo/bin:$PATH PUSH_BOT_API_ORIGIN=http://127.0.0.1:8787 bun exact.mjs ios --sim <name>
```

## 자료함·자료 상세·서류 보기 다시 찍기 (fix/materials-parity)

`light|dark-materials`, `-material-detail`, `-doc-viewer` 의 오른쪽은 고친 뒤 다시 찍었어요. 왼쪽 fo-mobile 은 위 캡처 그대로예요(fo-mobile 은 다시 빌드하지 않았어요).

- `자료함`·`자료 상세` 는 머리 제목을 `자료함` 으로 바꾼 뒤 `ios --run --rebuild` 빌드를 XcodeBuildMCP 캡처(368×800, 상태 막대 있음)로 다시 찍었어요. `서류 보기` 는 아래 방법이에요.
- 기기: iPhone 17 Pro 시뮬레이터(iOS 26.5) 하나, `bun exact.mjs ios --run` 빌드를 `bun exact.mjs agent ios --chrome platform` 으로 움직여 `screenshot … window`(402×874)로 찍고 368×800 으로 줄였어요. 그래서 오른쪽에는 상태 막대가 없어요.
- 데이터: 로컬 push-be(`scripts/smoke/push-be-local.ts`)에 fo `src/mock/materials.ts` 와 같은 파일 8개(Bot이 만든 것은 그 Bot, `김서준_백엔드_이력서` 는 2쪽 312KB, 도토리증권 대화에 첨부), 북마크 6개, 링크 3개, 프로필 연락처를 넣었어요. 이력서 파일 본문은 `이름:`/`소개:`/`경력:`/`기술:` 줄이라 `GET sources/:id/profile-draft` 가 종이를 그려요.
