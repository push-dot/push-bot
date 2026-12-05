# 지원함 탭 대조

push-bot 화면은 `push-bot-light.png`, `push-bot-dark.png` (Exact web 호스트, 390x844, 같은 5건 데이터)이에요.
기준은 fo-mobile `src/features/my/components/activity-applications.tsx` 와 그 하위 컴포넌트예요.
fo-mobile 실제 앱 캡처는 Xcode 라이선스 문제로 나중에 붙여요. 아래는 코드와 토큰으로 맞춘 값이에요.

| 요소 | fo-mobile | push-bot |
|---|---|---|
| 목록 제목 | `ListTitle` h2 "지원한 공고", 오른쪽 c1 600 t3 "N개", 위 16 아래 4 좌우 20 | 같음 |
| 행 | `Row` 가로 정렬, gap 14, 세로 14, 가로 20, 눌림 `fill` | 같음 (눌림색은 호스트 기본) |
| 로고 | 48x48, 반지름 15, 회사명 첫 글자 h3 800, 색은 `brandColor(회사)` | 같음 (반지름 15, 같은 팔레트와 해시) |
| 제목 / 부제 | b1 700 t1 `numberOfLines=1` / c1 t3 "회사 · M월 D일" `numberOfLines=1` | 같음 (`line-clamp=1`, 긴 제목 테스트로 확인) |
| 배지 | 높이 22, 가로 7, 반지름 xs, `fill` 바탕 t2 글자 c2 700, 합격은 t1 바탕 bg 글자 | 같음 |
| 빈 화면 | `StatusNote`: b1 t2, 좌우 40, 창 위에서 276, 보조 pill 버튼(높이 44, 반지름 22, 가로 20, 14 700) "채용공고 보기" | 같은 문구·치수, 버튼은 Push 앱 `push://jobs` 를 열어요. 위 여백 118 은 큰 제목 막대 높이를 뺀 추정이라 iOS 확인이 필요해요 |
| 불러오는 중 | `SkeletonRows` 5줄, 48 로고, 60%x16, 40%x12 | 같은 모양의 정적 박스(깜빡임 없음) |
| 실패 | "지원 내역을 불러오지 못했어요" + "다시 시도" | 같음 |

다르게 그린 곳: 행을 누르면 fo-mobile은 지원 상세로 가지만, push-bot은 공고를 Push 앱(`push://postings/<id>`)으로 열고 앱이 없으면 웹으로 열어요.
