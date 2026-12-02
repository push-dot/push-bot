# 자료함 화면: fo-mobile 대조

fo-mobile은 web 호스트가 없어서 같은 화면을 띄워 찍지 못했어요. 대신 `apps/fo-mobile/src/features/materials` 의 코드와 디자인 토큰으로 맞춰요. push-bot 쪽 스크린샷은 Exact web 호스트(390x844, 라이트)에서 찍었어요.

| 목록 | 상세 시트 | Bot 고르기 |
|---|---|---|
| ![list](list.png) | ![detail](detail.png) | ![pick](pick.png) |

| 요소 | fo-mobile | push-bot |
|---|---|---|
| 제목 | `MATERIALS_TITLE` "자료" h3 가운데 (모달) | "자료함" h1 왼쪽 (탭의 첫 화면, 탭 이름과 같아요) |
| 종류 탭 | `SegmentedControl` 트랙 `fill`, 높이 36, 선택 thumb `bg` (다크는 `fill2`) | 같은 트랙 `push.fill` pill, 선택 `push.paper` (라이트 `#FFFFFF`, 다크 `#24272C`) |
| 섹션 제목 | c1 700 `t3`, 이름과 개수 | 같음, 좌우 16 (fo-mobile은 20) |
| 행 | b1 600 제목, c1 `t3` 부제, 오른쪽 "보내기" `fill` pill | 같음 |
| 검색 | 아래에 붙는 글라스 필드, 높이 44 | 위쪽 `push.fill` pill, 높이 44 |
| 상세 | 시트, 제목 h3 600, `bg2` 카드에 라벨(`t3`)·값, 버튼 2개 | 시트, 같은 카드, "보내기" 버튼 하나 |
| 문구 | `features/materials/constants.ts` | `domain/materials.ts` 에 그대로 |

다르게 그린 곳과 이유:
- 검색 필드가 위에 있어요. 아래에 고정하는 글라스 도크는 키보드 회피를 직접 해야 해서, Exact의 입력 필드를 위쪽에 뒀어요.
- 상세 시트의 "서류로 들어가기·공고로 이동"은 없어요. 갈 곳(서류 편집, 공고 상세)이 push-bot에 없어요. "바로가기"(링크)도 외부 열기 API 확인 뒤에 붙여요.
- 목록의 "서류 올리기"(파일 선택)와 "공고 둘러보기"는 없어요. 빈 상태의 버튼은 링크 추가만 남아요.
- 글라스 버튼, 마스코트, 스켈레톤은 아직 못 옮겼어요(로딩은 빈 목록).
