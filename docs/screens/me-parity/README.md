# 나 탭 하위 화면: fo-mobile과 나란히 (iOS 시뮬레이터)

왼쪽이 fo-mobile(develop의 `docs/screens/parity` 캡처), 오른쪽이 이 브랜치의 push-bot이에요. iPhone 17 Pro 시뮬레이터(iOS 26.5), 로컬 push-be + Postgres에 Bot 7개, 기억 3개와 Bot별 사용량(모아페이 28%, Push Bot 18%, 도토리증권 10%, 파도AI 8%)을 넣어 찍었어요. 플랜 표시는 데이터 차이(fo PRO, push-bot FREE)예요.

| 화면 | 라이트 | 다크 |
|---|---|---|
| 나 (말투·실행 방식) | ![](light-account.png) | ![](dark-account.png) |
| 플랜 | ![](light-plan.png) | ![](dark-plan.png) |
| 사용량 | ![](light-usage.png) | ![](dark-usage.png) |
| 기억 | ![](light-memories.png) | ![](dark-memories.png) |
| 설정 위 | ![](light-settings.png) | ![](dark-settings.png) |
| 설정 아래 (push-bot만) | ![](light-settings-lower.png) | ![](dark-settings-lower.png) |

## 코드·토큰 대조

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 화면 머리 | `PageModalHeader`: `GlassButton` 뒤로, `Text v="h3"` `flex:1 textAlign:'center'`, 오른쪽 `rightSpacer` | `MePage`: 44 유리 원형 뒤로(`symbol:back`), `class=h3` `text-align=center`, 오른쪽 `width=44`. 하위 화면은 `navigationBar="none"`(`hasOwnHeader`), 나 탭 홈은 큰 제목 `나` 그대로 |
| 플랜 머리 | `PLAN_HEADER` `'플랜마다\n쓸 수 있는 양이 달라요'`, `Text v="h2"` | 같은 문구, `white-space="pre-line"`으로 두 줄 |
| 말투 줄 | `AccountRow label={toneLabel(tone)}` (`그대로`, `친근한 말투`) + `chev` | `MePick(label=toneText, chevron=true)` |
| 실행 방식 줄 | `AccountRow label=실행 방식 value=자동` + `chev` | `MePick(label="실행 방식", shown=…, chevron=true)` |
| 설정 맨 위 | `SettingsProfileRow`: `Avatar` 44, 이름 `b1` 700, 로그인 `c1 t3`, `chev 18 t1`, `minHeight 76` | 같은 값, 로그인 줄은 `전화번호로 로그인`(push-bot은 전화번호만). 누르면 기본 정보 수정 |
| 프로필 공개 | `허브 공개` 묶음 `SettingsToggle field="profilePublic"` | `허브 공개` 묶음 스위치, `me/settings`의 `profilePublic` |
| 스위치 켜짐 색 | `switch.ios.tsx:18` `trackColor true = c.ac` | `MePage`의 `accent-color="push.ac"` (iOS UISwitch가 보라로 그려져요) |
| 사용량 Bot별 | `UsagePage` `usageByBot` | 같은 줄, 시뮬레이터 데이터로 비교 |

## 다르게 둔 곳

- 아바타는 fo의 `givenName`(이름 두 글자) 대신 첫 글자 하나예요.
- 허브 공개의 경력·연락처·차단 줄, 설정의 `Bot` 묶음은 이 PR 범위 밖이라 그대로예요(Bot 묶음은 push-bot에만 있어요).
- fo 시트의 둥근 위쪽과 탭 바 없음은 구조 차이(push-bot은 하단 탭)라 맞추지 않았어요.
