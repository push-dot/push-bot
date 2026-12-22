# 출시 체크리스트

체크 상태는 이 PR 기준이에요. 아래 "미완료"는 후속 PR에서 끝내요.

## 1. 앱 기본 정보

- [x] 앱 이름: `Push Bot` (`app.json` `name`, `app.name`)
- [x] 번들 ID: `app.push.bot` (`app.json` `id`, `app.id`)
- [x] 앱 아이콘: Push 앱 아이콘을 그대로 씀. 출처는 push-fe 저장소 `apps/fo-mobile/assets/icons/` 이고, 파일은 `ios-light.png`(밝은 아이콘), `ios-dark.png`(다크), `ios-tinted.png`(틴트)예요. 각각 `assets/icon-1024.png`, `assets/icon-1024-dark.png`, `assets/icon-1024-tinted.png` 로 복사했어요. Bot 전용 아이콘은 Push 앱에 따로 없어요.
  - 밝은 아이콘: `icons` 의 `any maskable`.
  - 다크 아이콘: `color_scheme_dark.icons` 의 `any`.
  - 틴트 아이콘: `icons` 의 `monochrome`. Exact iOS 빌드는 투명한 픽셀이 없는 monochrome PNG 를 거부해요. Push 앱 틴트 파일은 불투명한 회색조 그림이라, 밝기를 알파로 옮긴 흰 그림(`LA`, 배경 투명)으로 바꿔 넣었어요. iOS가 틴트할 때 쓰는 모양은 같아요. 홈 화면 틴트 모드는 실기기에서 눈으로 확인해야 해요(미완료).
- [x] 버전 1.0.0 (app.config.js `EXACT_VERSION`), 빌드 번호는 EAS remote autoIncrement(production)
- [ ] 서버: 출시 빌드 환경에 `PUSH_BOT_API_ORIGIN=https://push-be.youngjoon568.workers.dev` 를 넣어요. 값이 없으면 빌드가 멈춰요(README의 `PUSH_BOT_API_ORIGIN` 설명)

## 2. 권한 문구

- 알림 권한 창 문구는 iOS 고정 문구예요(`purpose.notifications` 는 앱이 둔 목적 문구).
- Face ID는 `device.local-auth purpose.vault` grant로 Exact가 `NSFaceIDUsageDescription` 을 만들어요. 문구는 `strings/ko.json`·`strings/en.json` 의 `purpose.vault` 예요("Bot이 저장한 로그인 정보를 쓰기 전에 Face ID로 본인인지 확인해요."). 사진, 위치, 카메라, 마이크 권한은 요청하지 않아서 그 외 `NS*UsageDescription` 은 없어요.
- Push 앱 `apps/fo-mobile/app.json` 에도 `NS*UsageDescription` 문구가 없어요. Push 앱이 쓰는 expo-image-picker, expo-document-picker, expo-notifications는 플러그인 기본 문구를 써요. 그래서 복사할 원문이 없어요.
- 권한이 필요한 기능 PR이 머지되면 그 PR에서 문구를 함께 넣어요.
  - 파일 첨부: 사진 보관함과 파일 선택.
  - 푸시 알림: 알림 권한.

## 3. 심사와 개인정보

- [x] 심사 메모 초안: `docs/release/app-review-notes.md`
- [x] 개인정보 라벨 초안: `docs/release/privacy-label-draft.md`
- [ ] 심사용 계정: push-dot/push-be#490 (머지 대기). 허용 목록 번호 한 개와 고정 인증번호를 production에만 켜요.
- [x] 개인정보 처리방침 URL (https): https://push.devcyjoon.tech/privacy, 이용약관 https://push.devcyjoon.tech/terms
- [ ] 지원 URL: fo-web에 `/support` 페이지가 필요해요(지금 404). 지원 메일 support@push.devcyjoon.tech
- [ ] 출시 빌드 환경에 `EXACT_NON_EXEMPT_ENCRYPTION=false`
- [ ] 심사용 번호는 App Store Connect 메모에만 적기
- [ ] 계정 삭제 경로 실제 기기 확인
  - 코드 확인: /my → 계정(my-account) → 회원 탈퇴(account-delete) 2탭이면 삭제 화면에 닿아요.
- [ ] 구독 해지 안내 실제 기기 확인
- [x] 결제 화면: 상품명·가격·월간·자동 갱신·약관 3종·구매 복원 표시

## 4. iOS 검증 게이트 G1~G8

웹(Chromium headless) 검증 결과와 iOS 시뮬레이터 결과를 나눠 적어요. iOS 근거와 스크린샷은 `docs/release/ios-gate.md` 에 있어요. 실기기 결과는 아직 없어요.

| # | 확인 항목 | 웹 검증 | iOS |
|---|---|---|---|
| G1 | POST SSE 스트리밍 (Bearer, JSON 본문) | 됨 | 됨 (staging 모델은 `PROVIDER_ERROR`, 토큰 스트림은 게이트 프록시) |
| G2 | `GET stream?after=` 이어받기 | 미검증 | 됨 |
| G3 | `secret.keep` Keychain 왕복 | 됨 (web은 localStorage라 보안 아님) | 됨 (재설치 뒤에도 남음) |
| G4 | 푸시 토큰 (APNs를 Expo 토큰으로 바꿀 수 있는지) | 미검증 | 판정 불가 (게이트 때 EAS 프로젝트 ID 없음, 권한 창은 됨). 지금은 `@cyjoon/push-bot` 프로젝트 ID와 push key 가 있어요(#140). 다시 확인해야 해요 |
| G5 | `@exact/purchases` 샌드박스 구매, JWS 얻기 | 미검증 | 판정 불가 (상품·샌드박스 계정 필요) |
| G6 | `push://postings/<id>` 열기 성공 여부 | 미검증 | 됨 (실패를 알고 웹으로) |
| G7 | multipart 업로드 (`exactBodyFrom`) | 미검증 | 됨 (6.3 MB 원본과 같은 바이트) |
| G8 | 스트리밍 마크다운 (20회/초 갱신, 표 제외) | 됨 (표는 안 됨) | 안 됨 (3글자씩 오면 글이 안 보임) |

G1이 "안 됨"이면 채팅 송신 방식을 바꿔요.

## 5. TestFlight

- [x] App Store Connect에 앱 `Push Bot`, 번들 `app.push.bot` (앱 ID 6843635252)
- [ ] 릴리스 빌드를 만들고 TestFlight에 올려요. 절차는 출시 빌드 PR에서 정해요.
- [ ] 외부 테스트 1회

수동 실행: GitHub Actions에서 `testflight` 워크플로를 `Run workflow`로만 실행해요. EAS 클라우드가 production 빌드를 만들고 `internal` submit 프로필이 TestFlight 내부 테스터에게만 올려요. 외부 베타·App Store 심사 제출은 하지 않아요. 오너가 Push Manager로 허락하기 전에는 실행하지 않아요.

## 6. 상품 등록 (App Store Connect)

가격은 Push 앱과 같게 맞춰요.

- [x] 구독 그룹 1개 (그룹 ID 22711148)
- [x] `push.bot.pro.monthly` (자동 갱신 구독, 월간)
- [x] `push.bot.ultra.monthly` (자동 갱신 구독, 월간)
- [ ] `push.bot.credits.topup` (소모성 충전)
- [ ] App Store Server Notifications URL (push-be 쪽 엔드포인트)
- [ ] push-be #489 머지(`APPLE_BOT_BUNDLE_ID=app.push.bot`, `IAP_BOT_PRODUCT_*`), App Store Server Notifications가 push-bot 번들도 받는지 확인
- [ ] 샌드박스 구매: 나 > 플랜에서 ULTRA로 업그레이드 → 플랜이 ULTRA로 바뀌는지, 크레딧 구매 → 사용량이 늘어나는지, 다른 기기에서 구매 복원

## 7. 제출 직전

- [ ] `bun run check`(먼저 `app.contract.d.ts` 를 만들어요), `bun run test:web`, `bun run types:check` 통과
- [ ] 스크린샷 (Push 앱과 나란히 비교) 최신화
- [ ] 개인정보 라벨을 실제 빌드 기준으로 다시 대조
- [ ] 심사 메모의 전화번호와 인증번호를 App Store Connect 메모 칸에만 입력 (저장소에 적지 않아요)
