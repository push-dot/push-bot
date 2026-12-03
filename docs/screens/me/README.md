# 나: 플랜, 사용량, 구매 복원

fo-mobile은 web 호스트가 없고 이 맥은 iOS 빌드를 못 해서 같은 화면을 나란히 찍지 못했어요. fo-mobile `seanettle` 9d2047a4(develop)의 코드와 디자인 토큰으로 맞췄고, push-bot 스크린샷은 Exact web 호스트(390x844)예요.

| | 라이트 | 다크 |
|---|---|---|
| 플랜 (FREE) | ![](plan-free-light.png) | ![](plan-free-dark.png) |
| 플랜 (ULTRA) | ![](plan-ultra-light.png) | ![](plan-ultra-dark.png) |
| 다른 앱에서 구독 | ![](plan-other-app-light.png) | ![](plan-other-app-dark.png) |
| 결제 오류 | ![](plan-error-light.png) | ![](plan-error-dark.png) |
| 사용량 크레딧 구매 | ![](usage-credits-light.png) | ![](usage-credits-dark.png) |
| 설정 구매 복원 | ![](settings-restore-light.png) | |

## 코드·토큰 대조

| 무엇 | fo-mobile | push-bot |
|---|---|---|
| 머리 | `PLAN_HEADER`, `Text v="h2"`, padding `10 / spacing[6] / spacing[4]` | `class=h2 padding="10px 24px 16px 24px"` |
| 카드 묶음 | `paddingHorizontal: spacing[5]`, `gap: spacing[2]` | `padding="0 20px" gap=8` |
| 카드 | `PlanCard`: `radius.card`, `bg2`, `padding: spacing[4] - ringWidth`, `gap: spacing[2]`, 현재 플랜은 `selectedRing` | `MePlanCardView`: `radiusCard`, `push.bg2`, `padding 14px`, `gap=8`, 테두리 2 `push.ac` |
| 카드 줄 | `h3` 이름, `Badge`, `b2` 700 가격 오른쪽 정렬 | `h3`, `push.acSoft`/`push.acText` 배지, `b2` 700 `flex=1 text-align=right` |
| 기능 | `Icon check 14 t1`, `c1 t2`, `gap: spacing[1]` | `symbol:checkmark 14 push.t1`, `c1 push.t2`, `gap=4` |
| 배지 | `planBadge`: 현재 `지금 쓰는 중`, 아니면 ULTRA `추천` | `planBadge` (`domain/billing.ts`) |
| 카드 누름 | `planCardDisabled`: 진행 중, FREE, 현재 플랜이면 못 누름 | `buyable` + `MeCheckout` 진행 중이면 못 누름 |
| 크레딧 구매 | `LinkRow`: `minHeight 56`, `marginTop spacing[3]`, `marginHorizontal spacing[5]`, `paddingHorizontal spacing[4]`, `radius.card`, `bg2`, `b2` 700, `chev 18 t3` | 같은 값 (`margin="12px 20px 0 20px"`, `min-height=56`, `padding="0 16px"`) |
| 바닥 버튼 | `PageModal footer`: 스크롤 밖 고정, 위 14·옆 16·아래 6(iOS). ULTRA면 `지금 ULTRA를 쓰고 있어요` 비활성, 아니면 `ULTRA로 업그레이드` | 스크롤 밖 고정 칸 `padding="14px 16px 6px 16px"`, `push.ac` 52px 버튼, ULTRA면 0.4 불투명도 |
| 결제 닫힘 | `usePaidAction`: `paymentGate` 가 `closed` 면 `Alert.alert(PAYMENTS_CLOSED_MESSAGE)` | `MeCheckout.press`: `open` 이 false면 같은 문구의 알림 |
| 오류 알림 | `Alert.alert(message, undefined, [닫기])` | `dialog role="alertdialog"` 와 `닫기` 하나 |
| 오류 문구 | `IAP_FAILED_MESSAGE`, `PAYMENTS_CLOSED_MESSAGE`, `IAP_OTHER_ACCOUNT_MESSAGE`, `IAP_DEFERRED_PRO_MESSAGE` (`IAP_ALREADY_OWNED_MESSAGE` 는 Play의 `already owned` 오류에만 나와요) | `BILLING_COPY` (`domain/billing.ts`) 같은 4개. StoreKit 은 이미 가진 구독을 다시 사도 오류를 내지 않아서 `alreadyOwned` 는 두지 않았어요 |
| 검증 오류 | `VERIFY_ERROR_MESSAGES`: `PAYMENTS_DISABLED`, `CONFLICT` | `verifyFailureText` |
| 영구 거절 | 거절된 거래는 끝내지 않아요(`settlePurchase` 는 verify 성공 뒤에만 `finishTransaction`). `ALREADY_SUBSCRIBED` 는 `IAP_FAILED_MESSAGE` | `refusalOf` 가 `final` 인 거절(`CONFLICT`, 구독의 `purchase is not valid`)은 끝내요. `ALREADY_SUBSCRIBED` 는 `GET billing` 이 같은 플랜·`app.push.bot` App Store 구독이면 조용히 끝내고, 아니면 남기고 `IAP_FAILED_MESSAGE` 와 같은 문구. 문구는 fo-mobile과 같아요 |
| 세션 시작 회수 | `useRecoverPurchases`: 화면이 뜬 뒤 effect 로, 조용히 | `PurchaseRecovery`: 탭이 뜬 뒤 자기 `meRecover` 로, 조용히 |
| 계정 전환 뒤 회수 | `appAccountToken` 없이 사서, 다음에 로그인한 계정 세션으로 앞 계정의 미검증 거래도 verify 해요 | 살 때 `accountToken` 에 user id 를 넣고, 지금 계정이 아닌 거래는 남겨요. push-be 는 먼저 verify 한 계정에 거래를 붙여서, fo-mobile 처럼 보내면 앞 계정의 구매가 다음 계정 것이 돼요(2차 감사 P1) |
| 사용량 크레딧 구매 | `UsagePage`: `Button variant="secondary"`, `paddingHorizontal spacing[5]`, `paddingTop spacing[4]` | `push.fill` 52px 버튼, `padding="16px 20px 0 20px"` |
| 구매 복원 | 설정 `기타` 묶음, `약관 및 정책` 다음, 오른쪽 비움 | 같은 자리, 화살표 없음 |
| 채팅 크레딧 배너 | `onUsage`: `plan` 은 플랜 화면, `credits` 는 바로 구매 | 둘 다 플랜 화면(과제 범위대로), 거기서 크레딧 구매 |

## 다르게 그린 곳

- 바닥 버튼 위의 흐림(`PageModalFade`)은 없고 `push.bg` 바탕이에요.
- 알림은 제목 없이 본문만 있어요. Exact의 한 버튼 알림은 설명 `text` 가 있어야 해서, 제목과 본문에 같은 문구가 두 번 나오지 않게 본문만 썼어요. fo-mobile은 제목만 있어요.
- 다른 앱 구독 안내(`Push 앱에서 구독 중이에요`)는 fo-mobile에 없는 push-bot 화면이에요.
- 오른쪽 화살표(`symbol:forward-chevron`)는 web 호스트에서 그려지지 않아요(설정의 `회원 탈퇴` 도 같아요). iOS에서는 SF Symbol이에요.
