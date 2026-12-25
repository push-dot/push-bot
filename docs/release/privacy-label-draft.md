# 개인정보 라벨 (초안)

App Store Connect "앱 개인정보 보호" 칸에 옮겨 적을 초안이에요. 근거는 push-dot/push-be 저장소의 DB 마이그레이션(`db/migrations`)과 `services/core-api/src` 의 라우트이고, push-bot이 호출하는 API 기준이에요. 앱이 실제로 보내는 데이터만 적었어요.

## 추적

- 추적(tracking) 없음. 광고 식별자, ATT 요청, 제3자 광고 SDK가 없어요.

## 수집하는 데이터

| Apple 범주 | 항목 | 쓰는 곳 (근거) | 사용자와 연결 | 목적 |
|---|---|---|---|---|
| 연락처 정보 > 전화번호 | 휴대폰 번호 | 로그인, 인증번호 발송 (`phone_codes`, `users`) | 예 | 앱 기능, 계정 관리 |
| 연락처 정보 > 이메일 주소 | 소셜 로그인 이메일 | Apple·Google·GitHub 로그인 (`apple-auth.ts` 등) | 예 | 앱 기능, 계정 관리, 개발자의 광고 또는 마케팅(혜택·이벤트 알림을 켠 사람에게만) |
| 연락처 정보 > 이름 | 프로필 이름, 소셜 계정이 알려 주는 이름 | 나 > 프로필, Apple `fullName` (`profiles`, `GET me/profile`) | 예 | 앱 기능 |
| 식별자 > 사용자 ID | 계정 ID | 모든 API 요청의 계정 식별 (`users`) | 예 | 앱 기능, 계정 관리 |
| 사용자 콘텐츠 > 기타 사용자 콘텐츠 | Bot 대화 내용 | 채팅 (`conversations`, `messages`, `chat_events`) | 예 | 앱 기능, 제품 개인 맞춤 |
| 사용자 콘텐츠 > 기타 사용자 콘텐츠 | 업로드한 서류, 첨부 파일(Apple 범주에 "파일"이 없어 기타로 적어요) | 자료함, 첨부 (`documents`, `conversation_attachments`, `material_bin`) | 예 | 앱 기능, 제품 개인 맞춤 |
| 사용자 콘텐츠 > 기타 사용자 콘텐츠 | 저장한 링크, Bot 기억 | 자료함 링크, 나 > 기억 (`me/links`, `user_memories`) | 예 | 앱 기능, 제품 개인 맞춤 |
| 사용자 콘텐츠 > 사진 또는 비디오 | 채팅·Code에 첨부한 사진 | `attach_picker.contract`, 채팅 첨부 | 예 | 앱 기능 |
| 사용자 콘텐츠 > 이메일 또는 문자 메시지 | Gmail을 연결했을 때 읽는 메일 | `integrations.ts` Gmail 연결. 운영에서 Gmail 연결을 끄면 수집하지 않아요(D5) | 예 | 앱 기능 |
| 사용자 콘텐츠 > 고객 지원 | AI 답변 신고 | `message-reports.ts`, 앱의 `신고` | 예 | 앱 기능 |
| 기타 데이터 > 기타 데이터 유형 | 보안 입력에 저장한 값 | 보관함(`vault_secrets`). 여권·운전면허·외국인등록번호는 받지 않아요(D2). 사이트 작업이 꺼져 있어 사이트 비밀번호 입력도 숨겨요(D1) | 예 | 앱 기능 |
| 브라우징·검색 기록 > 검색 기록 | Bot 웹 검색어 | `consent_view.contract`의 Exa 검색 | 예 | 앱 기능 |
| 사용 데이터 > 상호작용 | 사용량(크레딧, AI 사용량) | 나 > 사용량 (`ai_usage`) | 예 | 앱 기능, 요금 계산 |
| 구매 | 구매 기록 | 플랜 구독과 크레딧 구매. 앱이 App Store 거래(signedTransaction)를 `POST billing/iap/verify` 로 보내고 서버가 `iap_subscriptions` 에 남겨요 | 예 | 앱 기능 |
| 식별자 > 기기 ID | 푸시 토큰 | 알림 권한을 허용하면 Expo 푸시 서비스에서 받은 토큰을 서버에 등록해요 (`user_devices`, `POST me/devices`). 로그아웃하면 지워요 | 예 | 알림 발송, 개발자의 광고 또는 마케팅(혜택·이벤트 알림을 켠 사람에게만) |
| 진단 > 충돌 데이터 | 앱 오류 보고(B3-1) | 사용자가 `보내기`를 누를 때만 앱 버전·빌드·OS·오류 메시지·호출 기록을 보내요. 계정과 연결하지 않아요 | 아니요 | 앱 기능 |
| 진단 > 기타 진단 데이터 | 기기 모델·OS 버전·화면 이동 기록(B3-1), 서버 오류 기록 | 앱 기록은 사용자가 `보내기`를 누를 때만 계정 없이 보내요. 서버 오류 기록에는 회원 번호가 들어가요 | 예 | 앱 기능 |

## 수집하지 않는 데이터

- 위치, 연락처(주소록), 건강, 사진 라이브러리 직접 접근, 카메라, 마이크: 앱이 요청하지 않아요.
- 진단 데이터(충돌 보고 등): 지금 앱 코드에는 충돌 보고·분석 SDK가 없어요. Exact도 데이터를 수집하지 않는다고 밝혀요(Exact `docs/reference.md` 개인정보 매니페스트 절: "Exact itself collects no data"). B3-1에서 사용자가 `보내기`를 누를 때만 오류 정보(오류 종류, 호출 기록, 기기 모델, OS·앱 버전)를 보내며, 계정과 연결하지 않아요. 라벨 초안과 매니페스트에는 이 계획을 "진단 > 충돌 데이터, 기타 진단 데이터", "사용자와 연결 안 됨, 추적 아님, 앱 기능"으로 미리 적어 뒀어요. 보고 내용에 계정 ID·전화번호·이메일·토큰이 섞이지 않게 해요.
- 클립보드: 빠른 시작 카드를 눌러 시트를 열 때만 읽어 입력칸에 채워요. 사용자가 메시지로 보내면 대화 항목에 들어가요.

## 제3자 처리

- Bot 응답을 만들 때 사용자의 요청, 첨부한 서류, 프로필을 운영자가 고른 AI 모델 업체에 보내요. 웹 검색은 검색 업체(Exa)에 질문을 보내요.
- Apple 라벨에서 "제3자와 공유"로 볼지는 확인이 필요해요. 처리 업체가 운영자 대신 처리만 하는지(처리자) 제3자 목적으로 쓰는지에 따라 달라져요.

## 빌드의 PrivacyInfo.xcprivacy (B9)

- Exact는 빌드 때 `PrivacyInfo.xcprivacy` 를 만들지만 필수 사유 API(`NSPrivacyAccessedAPITypes`: 파일 시간, 부팅 시간, UserDefaults)만 채워요. 수집 데이터(`NSPrivacyCollectedDataTypes`)와 추적(`NSPrivacyTracking`)은 앱이 `app.json` 옆에 둔 `PrivacyInfo.xcprivacy` 로 선언해야 해요(Exact `host/apple/privacy.mjs`, 고정 커밋 `db0da02`).
- 저장소 루트의 `PrivacyInfo.xcprivacy` 가 위 표와 같은 항목을 선언해요: 전화번호, 이메일 주소, 이름, 사용자 ID, 기기 ID, 기타 사용자 콘텐츠, 사진·비디오, 이메일·문자 메시지, 기타 데이터, 고객 지원, 검색 기록, 구매 기록, 제품 상호작용, 충돌 데이터, 기타 진단 데이터. 이 중 충돌 데이터만 사용자와 연결하지 않아요. 모두 추적 아님·앱 기능이고, 이메일 주소와 기기 ID에는 개발자 광고·마케팅, 기타 사용자 콘텐츠에는 제품 개인 맞춤 목적이 더 있어요.
- 필수 사유 API는 Exact가 빌드 때 바이너리에서 찾아 채워요. 루트 파일에도 파일 시간(C617.1, 3B52.1), 부팅 시간(35F9.1), UserDefaults(CA92.1)를 같은 이유로 적어 뒀어요. Exact의 병합 함수가 중복을 합쳐요.
- 이 파일은 Exact의 병합 함수(`mergePrivacyManifests`)로 읽어서 통과하는 것까지 확인했어요. 실제 아카이브 안의 결과는 iOS 빌드가 필요해서 아직 못 봤어요.
- `Info.plist` 의 `ITSAppUsesNonExemptEncryption` 은 Exact가 기본으로 쓰지 않아요. 출시 빌드 환경에 `EXACT_NON_EXEMPT_ENCRYPTION=false` 를 넣어야 써요(HTTPS와 OS 암호화만 쓰는 앱의 답). 알림 권한 창 문구는 iOS 고정 문구예요(Exact `docs/reference.md`: "iOS shows its own fixed prompt text"). Face ID만 `device.local-auth purpose.vault` grant로 `NSFaceIDUsageDescription` 이 만들어져요(`strings` 의 `purpose.vault`: 저장한 로그인 정보를 쓰기 전 본인 확인). 사진·카메라 등 다른 `NS*UsageDescription` 은 grant가 없어서 만들어지지 않아요. 알림 문구는 아카이브 Info.plist에서 확인할 대상이 아니에요.

## 계정 삭제

- 마이 > 계정 > 회원 탈퇴에서 삭제할 수 있어요. 탈퇴하면 30일 뒤 사용자 데이터가 삭제돼요. 그 안에 다시 로그인하면 복구돼요(push-be `DELETE /api/v1/me`).
- 앱 안에서 삭제를 시작할 수 있으므로 Apple의 계정 삭제 요구를 만족해요.

## 확인할 것 (제출 전)

1. AI 업체와 검색 업체에 보내는 내용을 "제3자와 공유"로 적을지 결정. 법무 확인 필요.
2. 실제 아카이브의 `PrivacyInfo.xcprivacy` 와 `Info.plist` 를 꺼내 위 "빌드의 PrivacyInfo.xcprivacy" 절과 대조(`ITSAppUsesNonExemptEncryption`).
3. 프로필 이름 필드를 확인했어요. 이름 행과 매니페스트에 넣었어요.
4. 사용자 ID 행이 계정 식별자로만 쓰이는지, 분석용으로 따로 보내지 않는지 확인.
5. 개인정보 처리방침 URL은 `https://push.devcyjoon.tech/privacy` 를 써요. 그 페이지가 Push Bot의 수집 항목(푸시 토큰 포함)을 다루는지 확인.
