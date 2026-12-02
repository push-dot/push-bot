# 자료함 화면: fo-mobile 대조

fo-mobile은 web 호스트가 없어서 같은 화면을 띄워 찍지 못했어요. 대신 `apps/fo-mobile/src/features/materials` 의 코드와 디자인 토큰으로 맞춰요. push-bot 쪽 스크린샷은 Exact web 호스트(390x844, 라이트)에서 찍었어요.

| | 목록 | 상세 시트 (공고) | Bot 고르기 |
|---|---|---|---|
| 라이트 | ![list](list-light.png) | ![detail](detail-light.png) | ![pick](pick-light.png) |
| 다크 | ![list](list-dark.png) | ![detail](detail-dark.png) | ![pick](pick-dark.png) |

| 요소 | fo-mobile | push-bot |
|---|---|---|
| 제목 | `MATERIALS_TITLE` "자료" h3 가운데 (모달) | "자료함" h1 왼쪽 (탭의 첫 화면, 탭 이름과 같아요) |
| 종류 탭 | `SegmentedControl` 트랙 `fill`, 높이 36, 선택 thumb `bg` (다크는 `fill2`) | 같은 트랙 `push.fill` pill, 선택 `push.paper` (라이트 `#FFFFFF`, 다크 `#24272C`) |
| 섹션 제목 | c1 700 `t3`, 이름과 개수 | 같음, 좌우 16 (fo-mobile은 20) |
| 행 | b1 600 제목, c1 `t3` 부제, 오른쪽 "보내기" `fill` pill | 같음 |
| 검색 | 아래에 붙는 글라스 필드, 높이 44 | 목록 아래 `backgroundMaterial="thin"` pill, 높이 44 (검색어 지우기 포함) |
| 상세 | 시트, 제목 h3 600, `bg2` 카드에 라벨(`t3`)·값, 버튼 2개 | 시트, 같은 카드, "보내기" 버튼 하나 |
| 문구 | `features/materials/constants.ts` | `domain/materials.ts` 에 그대로 |

다르게 그린 곳과 이유:
- 검색 도크는 목록 아래에 놓인 일반 행이에요. fo-mobile처럼 목록 위에 떠서 흐려지는 페이드는 없고, 키보드 회피는 플랫폼이 해요.
- 마스코트는 `components/mascot.contract` 에 있어요. bots 화면 폴더의 복사본이라 두 PR이 머지되면 하나로 합쳐요. 움직임은 아직 없어요.
- 로딩 스켈레톤은 fo-mobile `SKELETON_LINES` 와 같은 모양이고 깜빡임만 `breathe` 로 흉내 냈어요.
- 상세의 "서류로 들어가기"는 없어요. 갈 곳(서류 편집)이 push-bot에 없어요. "공고로 이동"은 `data/links.ts` 의 `postingLinks(...).web`, 링크의 "바로가기"는 링크 주소를 플랫폼 링크로 열어요.
- 서류 올리기(파일 선택)는 iOS 검증 뒤 별도 작업이에요. 그때까지 빈 상태에서 숨겨요. 북마크 탭의 "공고 둘러보기"는 Push 앱(`push://postings`)을 열고, 열리지 않으면 웹 `/postings` 로 열어요.
- 글라스 버튼은 `backgroundMaterial="thin"` 원이에요. iOS에서 어떻게 보이는지는 확인하지 못했어요.
