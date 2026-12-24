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
| 설정 맨 위 | `SettingsProfileRow`: `Avatar` 44, 이름 `b1` 700, 로그인 `c1 t3`, `chev 18 t1`, `minHeight 76` | 같은 값. push-bot은 API가 로그인 수단을 주지 않아 로그인 줄을 숨겨요. 누르면 계정 화면 |
| 프로필 공개 | `허브 공개` 묶음 `SettingsToggle field="profilePublic"` | `허브 공개` 묶음 스위치, `me/settings`의 `profilePublic` |
| 스위치 켜짐 색 | `switch.ios.tsx:18` `trackColor true = c.ac` | `MePage`의 `accent-color="push.ac"` (iOS UISwitch가 보라로 그려져요) |
| 사용량 Bot별 | `UsagePage` `usageByBot` | 같은 줄, 시뮬레이터 데이터로 비교 |

## 다르게 둔 곳

- 아바타는 fo의 `givenName`(이름 두 글자) 대신 첫 글자 하나예요.
- 허브 공개의 경력·연락처·차단 줄, 설정의 `Bot` 묶음은 이 PR 범위 밖이라 그대로예요(Bot 묶음은 push-bot에만 있어요).
- fo 시트의 둥근 위쪽과 탭 바 없음은 구조 차이(push-bot은 하단 탭)라 맞추지 않았어요.

## 후속: 설정 재조회·낙관적 갱신·약관 머리·목록 화살표

fo-mobile은 `push-fe/apps/fo-mobile/src` 기준이에요.

| 항목 | fo-mobile | push-bot |
|---|---|---|
| 설정 쓰기 | `features/my/api/hooks.ts:215-234` `useSettingsQuery`: `onMutate` 에서 `setQueryData({...prev, ...patch})`, `onError` 에서 `prev` 로 되돌림, `onSuccess` 에서 응답으로 교체 | `screens/me/overlay.ts` `meOverlay`(`screens/me/sources.ts` 가 내보내고 `app.ts` 가 Bot overlay 뒤에 이어요): 쓰기를 보내면 `meSettings` 에 바로 반영(알림·프로필 공개·내 자료 읽기·언어·말투·참고 데이터·혜택 알림), 거절된 쓰기는 반영을 멈춰 서버 값으로 돌아가요. 스위치끼리 쓰기가 서로 덮어쓰지 않게 `queue`. 거절 문구는 다음 쓰기가 통과해도 4초 남아요 |
| 설정 재조회 | `providers/query-client.ts:10` `staleTime 30_000`: 30초 안에 돌아오면 다시 읽지 않아요 | `MeSettingsScreen` 이 맨 위 화면이 될 때마다 `refresh settings`. fo보다 자주 읽어요(30초 규칙 없음). 기본 정보를 고치고 돌아오면 계정 줄 이름이 새로 읽혀요 |
| 약관 및 정책 머리 | `screens/my/legal-screen.tsx:11` `NativeTopBar title="약관 및 정책"`, 설정과 같은 `SettingsShell` 머리 | `MeLegalScreen` 이 `MePage` 를 써서 다른 나 하위 화면과 같은 유리 뒤로 + 가운데 `h3` 제목. `terms` 경로를 `hasOwnHeader` 에 넣었어요. 같은 경로의 `TermsDocument`(동의 시트에서 여는 약관)는 자기 머리(유리 뒤로 버튼, 제목은 본문 안)를 그려서 네이티브 바와 겹치지 않지만 머리 모양은 `MePage` 와 달라요(fo `TermsViewScreen` 을 따른 것) |
| 설정 줄 화살표 | `shared/components/settings-row.tsx:33`: 줄에 `onPress` 만 있으면 `chev` 를 그리고 색은 `mutedChevron`·값이 없으면 `t1`. `settings-screen.tsx:116-117` 고객센터·약관 및 정책은 화살표 `t1`, `:118-120` 구매 복원·로그아웃·회원 탈퇴는 `right={<View />}` 라서 없음 | 같은 줄에 같은 값: 고객센터·약관 및 정책 `MeChevron(size=16, color="push.t1")`, 구매 복원·로그아웃·회원 탈퇴 없음 |
| 화살표 크기 | `SETTINGS_ROW_ICON.chevron 16`(`shared/components/constants.ts:134`), 계정 줄 18(`features/my/constants.ts:1024`), 크레딧 구매 18(`features/chat/constants.ts:819`), 계정 줄 `:753` 16 | `MeChevron`(`parts.contract`) 크기를 같은 값으로 |
| 화살표 굵기 | `packages/design-system/src/icons.ts:30` `chev`: `stroke-width 2.2`, `viewBox 24`. 계산하면 2.2/24 = 0.092배(16칸 약 1.47, 18칸 약 1.65) | `font-weight=300`. **추정이에요**: SF Symbol regular 의 선 굵기는 측정하지 않았고, fo 선이 regular 보다 가늘다는 것도 확인하지 못했어요. 가는 쪽이라는 방향만 근거가 있고 값은 iOS 에서 보고 정해요 |

iOS 확인 필요: 화살표 굵기(300 이 fo 선과 같은 느낌인지), 약관 화면 머리가 네이티브 바와 겹치지 않는지, 설정 스위치가 바로 바뀌고 거절 시 되돌아오는지. web 호스트는 `forward-chevron` 을 그리지 않고 스택 아래 화면을 만들어 두지 않아서 이 셋을 볼 수 없어요. fo 와 나란히 찍은 캡처는 iOS 시뮬레이터가 있어야 해서 이 PR 에는 없어요.
