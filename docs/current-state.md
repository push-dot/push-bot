# Push Bot 현재 상태

- 기준: develop `04799a50f457b5ae3bca40773a93bc071254b10a` · 2026-12-07
- 화면이나 기능이 바뀌는 PR에서 이 파일의 기준 SHA·날짜와 아래 표를 함께 고쳐요. `bun run check`가 형식과 develop 최신 SHA를 검사하고, 이 문서를 고치는 PR은 SHA 검사에서 예외예요.

## 앱 개요

Push 앱(fo-mobile)의 Bot 기능을 iPhone 앱으로 분리했어요. Exact로 만들고 번들 ID는 `app.push.bot`이에요. 화면은 `.contract`, 데이터는 Rust data crate(`src/features/*/api`, `sources`)가 답해요. web 호스트는 개발과 화면 테스트에만 쓰고, 배포는 iOS만 해요. 로그인은 전화번호와 Google·Apple·GitHub 소셜 로그인을 지원해요.

## 탭 구성

하단 탭은 4개예요. 채팅과 시트는 Bot 탭 안에서 modal로 열려요.

| 탭 | 라우트 | 내용 |
|---|---|---|
| Bot | `/` | Bot 목록, 새 Bot, 채팅, 프로필, 알림 |
| 자료함 | `/materials` | 링크·서류·북마크, Bot에 보내기 |
| 지원함 | `/applications` | 지원 목록과 단계 |
| 나 | `/me` | 프로필, 플랜, 사용량, 기억, 설정, 초대, 탈퇴, 약관 |

## 화면 상태

`완료`는 develop에 있고 화면 테스트가 있는 화면, `진행`은 열린 PR에만 있는 화면, `미구현`은 없는 화면이에요.

### 로그인·입장

| 화면 | 라우트 | 상태 | 비고 |
|---|---|---|---|
| 시작 | — | 완료 | Google·Apple·GitHub 로그인과 전화번호 로그인 진입(#147) |
| 전화번호 | — | 완료 | 휴대폰 번호 입력, 인증번호 전송 |
| 인증번호 | — | 완료 | 5회 실패 시 잠금과 재전송 대기 |
| 연락처 확인 | — | 완료 | 소셜 계정에 전화번호를 연결해요. 연결 전에는 Bot에 입장할 수 없어요 |
| 입장 대기 | — | 완료 | 초대 링크 실패 안내 포함 |
| 접근 오류 | — | 완료 | 재시도 |
| 푸시 기기 등록 | — | 완료 | EAS 프로젝트 ID 연결(#140), 실제 토큰 교환은 미검증 |

### Bot 탭

| 화면 | 라우트 | 상태 | 비고 |
|---|---|---|---|
| Bot 홈 | `/` | 완료 | 검색, 운영자 안내 배너(#149), 빈 목록 |
| 새 Bot | `/new-bot` | 완료 | |
| 새 Bot 동의 | `/new-bot/:postingId/:color/consent` | 완료 | 제3자 AI 동의(#144) |
| Bot 색상 | `/bots/:botId/color` | 완료 | |
| 허용 사이트 | `/bots/:botId/allowed` | 완료 | iOS 재시도 테스트가 간헐 실패(아래 결함) |
| 스케줄 | `/bots/:botId/schedules` | 완료 | |
| Bot 프로필 | `/bots/:botId/profile` | 완료 | |
| 회사 | `/companies` | 완료 | |
| 알림 | `/notifications` | 완료 | |
| 채팅 | `/bots/:botId` | 완료 | 스트리밍, 첨부, 북마크. iOS 3글자 스트리밍 결함(아래) |
| 채팅 동의 | `/bots/:botId/consent` | 완료 | |
| 빠른 시작 | `/bots/:botId/quick/:qs` | 완료 | |
| 빠른 시작 전체 | `/bots/:botId/quick/:qs/all` | 완료 | |
| 검토 | `/bots/:botId/review` | 완료 | |
| 자료 선택 | `/bots/:botId/pick` | 완료 | |
| 단계 변경 | `/bots/:botId/change/:qs` | 완료 | |

### 자료함

| 화면 | 라우트 | 상태 | 비고 |
|---|---|---|---|
| 자료함 홈 | `/materials` | 완료 | 링크·서류·북마크 탭 |
| 자료 시트 | `/materials/:kind/:id` | 완료 | |
| 링크 추가 | `/materials/link` | 완료 | |
| Bot에 보내기 | `/materials/send/:kind/:id` | 완료 | |
| Bot 만들기 | `/materials/create-bot` | 완료 | |
| 문서 보기 | `/materials/view/:kind/:id` | 완료 | 일부 파일 형식은 미리보기 미지원 |
| 이름 변경 | `/materials/rename/:kind/:id` | 완료 | |
| 프로필로 보내기 | `/docs/:id/to-profile` | 완료 | 채팅 카드의 `convert`도 이 라우트를 써요 |

### 지원함

| 화면 | 라우트 | 상태 | 비고 |
|---|---|---|---|
| 지원함 홈 | `/applications` | 완료 | 단계 배지, 당겨서 새로고침 |

### 나

| 화면 | 라우트 | 상태 | 비고 |
|---|---|---|---|
| 나 홈 | `/me` | 완료 | |
| 프로필 보기 | `/me/profile/view` | 완료 | |
| 프로필 수정 | `/me/profile/:section` | 완료 | |
| 플랜 | `/me/plan` | 완료 | 결제 고지(#146), 샌드박스 구매 미검증 |
| 사용량 | `/me/usage` | 완료 | 크레딧 구매 포함 |
| 기억 | `/me/memory` | 완료 | 스위치와 전체 삭제(#148) |
| 설정 | `/me/settings` | 완료 | 테마, 알림, 로그아웃 |
| 초대 | `/me/invite` | 완료 | |
| 탈퇴 | `/me/delete` | 완료 | 실제 기기 확인 대기 |
| 약관 | `/me/terms/:section` | 완료 | |

### 딥링크

| 화면 | 라우트 | 상태 | 비고 |
|---|---|---|---|
| 초대 링크 | `/invite/:code` | 완료 | 입장 전이면 입장 뒤에 열어요 |
| 알림 링크 | `/notification/:kind/:id` | 완료 | `posting`은 알림 목록으로 열어요 |

## 최근 머지된 주요 변경

| PR | 내용 |
|---|---|
| #154 | 현재 상태 문서와 갱신 검사 |
| #147 | Google·Apple·GitHub 소셜 로그인, 소셜 계정 전화번호 연결 |
| #150 | 시작 화면 마스코트가 시계에 맞춰 깜빡여요 |
| #148 | 나 > 기억 스위치와 전체 삭제 |
| #149 | Bot 홈 운영자 안내 배너 |
| #144 | 제3자 AI 사용 전 명시적 동의 |
| #146 | 플랜·사용량의 필수 결제 고지 |
| #145 | 글래스 버튼 페인트 제거와 lint |
| #140 | EAS로 iOS 빌드 |
| #141 | 화면 테스트가 staging 서버에 닿지 않게 격리 |

## 진행 중

open PR에만 있어요. develop에는 아직 없어요.

| PR | 내용 |
|---|---|
| #152 | 하단 5탭과 Chat 홈 |
| #153 | 다음 화면을 네트워크보다 먼저 열고 채팅 레이아웃 고정 |

## 미구현

- 공고 상세 화면이 없어요. 알림의 `posting`은 알림 목록으로 열어요.
- 지원 URL `https://push.devcyjoon.tech/support`가 404예요. fo-web에 페이지가 필요해요.
- 일부 파일 형식은 문서 미리보기를 지원하지 않아요. 화면에 "미리보기는 곧 볼 수 있어요"를 보여 줘요.

## 알려진 결함

- iOS에서 3글자씩 오는 스트리밍 마크다운이 화면에 보이지 않아요(G8).
- iOS의 허용 사이트 재시도 테스트가 3번에 1번 실패해요. Exact가 `fit-content` 시트를 높게 유지하는 버그예요(`docs/exact-issues/fit-content-sheet-stays-tall.md`).

## 검증 대기

- 실제 기기: 틴트 아이콘, 계정 삭제, 구독 해지 화면.
- App Store: 샌드박스 구매(G5), EAS 프로젝트의 푸시 토큰 교환(G4).
- 심사용 계정: push-dot/push-be#490 머지 대기.

## 갱신 방법

1. develop의 마지막 커밋 SHA와 날짜를 위 기준 줄에 적어요.
2. 화면 목록, 탭 구성, 진행 중·미구현·결함을 develop 기준으로 고쳐요.
3. `bun run check`로 형식과 기준 SHA를 확인해요. 기준 SHA가 develop 최신 커밋과 다르면 CI가 실패해요(이 문서를 고치는 PR은 예외).
