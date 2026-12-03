# 푸시 알림

fo-mobile `src/features/notifications`(push-fe `apps/fo-mobile` 서브모듈 `9d2047a`)를 옮겼어요. 화면이 거의 없는 기능이라 대조는 코드와 문구 위주예요. fo-mobile은 web 호스트가 없어서 나란히 찍지 못했어요.

## 코드 대조

| fo-mobile | push-bot | 같은 점, 다른 점 |
|---|---|---|
| `components/push-device.tsx` `PushDevice` (`app/(app)/_layout.tsx` 에 마운트) | `components/push/push-device.contract` `PushDevice` (루트 `app.contract` 의 입장 분기에 마운트) | 입장한 동안만 살아 있어요 |
| `hooks.ts` `createPushDevice.start`: 권한이 `granted` 면 토큰 받아 등록 | `PushDevice` 가 `pushSubscription()` 을 읽고 토큰이 있으면 `pushRegister` | Exact 는 권한이 있을 때만 토큰을 줘서 권한 검사가 따로 없어요 |
| `readPushToken` = `Notifications.getExpoPushTokenAsync()` | `data/runtime.ts` `exchangePush` = `@exact/push/expo` `getExpoPushTokenAsync(subscription, {extra.eas.projectId}, {development})` | 같은 Expo 엔드포인트(`getExpoPushToken`)예요. 프로젝트 id 와 APNs 환경은 빌드 변수로 받아요 |
| `registerPushDevice(token, platform)` = `POST me/devices {token, platform}` | `data/push-devices.ts` `register` = `POST me/devices {token, platform, app: "push-bot"}` | `app` 만 더했어요(push-be #488) |
| 사용자 바뀜: 남은 토큰을 지우고 다시 등록 | 토큰이 바뀌면(`secret.keep push-token` 과 다르면) 옛 행을 `DELETE` 하고 등록 | 세션별 상태는 `access` 가 `admitted` 를 벗어나면 `PushDevice` 가 내려가며 사라져요 |
| `botJob` = `onBotSend` 때 한 번 `requestPermissionsAsync` | 채팅 `afterSend` 가 `botSent` → 루트 `askPush` 가 권한이 `prompt` 일 때만 `subscribePush()` | 같은 시점이에요. 한 번만 묻는 것은 OS 권한 상태가 보장해요 |
| `signOut` = `DELETE me/devices/:token` | `release` = `DELETE me/devices/:token`, 그다음 `POST auth/logout {refreshToken, pushToken}` | 로그아웃 본문의 `pushToken` 은 push-bot 계획서 5-4 요구예요. Push 앱 기기는 지워지지 않아요 |
| `usePushOpenRoute` = 응답 리스너 + `getLastNotificationResponse`, `notificationHrefFromPush(data)` | Exact 가 `data.navigate` 를 열어요. 떠 있으면 루트 `navigate=arrive`, 꺼져 있으면 `notificationOpen` 라우트로 시작 → `openLink` → `domain/routing.ts` | push-be #491 이 push-bot 기기에만 `navigate=/notification/<kind>/<id>` 를 넣어요 |
| `NOTIFICATION_TARGET_HREF`: `bot` 채팅, `conversation` Bot 홈, `posting` 공고 화면 | `targetDestination`: 같음, 단 `posting` 은 알림 목록(`/notifications`) | push-bot 에는 공고 화면이 없어요(owner 결정: 공고는 Push 앱이나 웹). 목록의 공고 행이 Push 앱 → 웹으로 열어요 |
| `notifications-empty.tsx`: 권한이 꺼져 있으면 `알림 설정` 버튼 → `openSystemSettings` | 설정 알림 묶음 끝에 `알림 설정` 줄(권한 `denied` 일 때만) → `openURL("app-settings:")` | 문구 `알림 설정` 은 fo-mobile `NOTIFICATION_SETTINGS_LABEL` 그대로예요. 설명 줄 "기기 설정에서 알림이 꺼져 있어요"는 새로 썼어요 |
| `NOTIFICATION_CHANNEL = {id: 'default', name: '알림'}` (Android) | 없음 | push-bot 은 iPhone 전용이에요 |
| iOS 권한 창 문구 | iOS 가 정해요. `strings/ko.json` `purpose.notifications` 는 Android 용이고 fo-mobile `notifyAiDone` 설명 "앱을 닫아도 끝나면 알려 드려요" 를 그대로 썼어요 | |

## 토큰 대조 (설정의 `알림 설정` 줄)

fo-mobile 설정에는 이 줄이 없어요(같은 버튼은 알림 목록 빈 화면에 있어요). 그래서 바로 위 스위치 행(설정 PR 에서 fo-mobile `Switch` 행에 맞춘 것)과 같은 토큰을 썼어요.

| 부분 | 이웃 스위치 행 | `알림 설정` 줄 |
|---|---|---|
| 높이 | `min-height=56` | `min-height=56` |
| 제목 | `class=b1` | `class=b1` |
| 설명 | `class=c1 color="push.t3"` | `class=c1 color="push.t3"` |
| 구분선 | `push.line` 1px | `push.line` 1px |

## 스크린샷 (Exact web, 390x844, 라이트)

| 설정: 권한이 꺼져 있을 때 | 알림을 눌러 앱이 시작됐을 때 (`/notification/bot/b1`) |
|---|---|
| ![](settings-push-denied-light.png) | ![](tap-opens-chat-light.png) |
