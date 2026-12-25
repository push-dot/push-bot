# 자료함 화면: fo-mobile 대조

fo-mobile은 web 호스트가 없어서 같은 화면을 띄워 찍지 못했어요. 대신 `apps/fo-mobile/src/features/materials` 의 코드와 디자인 토큰으로 맞춰요. push-bot 쪽 스크린샷은 Exact web 호스트(390x844, 라이트)에서 찍었어요.

| | 목록 | 상세 시트 (공고) | Bot 고르기 |
|---|---|---|---|
| 라이트 | ![list](list-light.png) | ![detail](detail-light.png) | ![pick](pick-light.png) |
| 다크 | ![list](list-dark.png) | ![detail](detail-dark.png) | ![pick](pick-dark.png) |

| 요소 | fo-mobile | push-bot |
|---|---|---|
| 제목 | `MATERIALS_TITLE` "자료" h3 가운데 (모달), 왼쪽 `×` 오른쪽 `+` | "자료함" h3 가운데(owner 결정: 탭 이름과 같게), 오른쪽 `+`, 왼쪽은 빈 44 자리 (탭 화면이라 닫기가 없어요) |
| 종류 탭 | `SegmentedControl` 트랙 `fill`, 높이 36, 선택 thumb `bg` (다크는 `fill2`) | 같은 트랙 `push.fill` pill, 선택 `light-dark(#FFFFFF, #4C5056)` (다크는 `push.bubbleChipFill` 값, 트랙보다 밝아요) |
| 섹션 제목 | `GroupTitle` c1 700 `t3`, 이름과 개수 사이 6, 위 18 아래 6 좌우 20 | 같음 |
| 행 | `MaterialItem` 최소 높이 68, 위아래 10, 왼쪽 20 오른쪽 16, 사이 줄 없음, b1 600 제목, c1 `t3` 부제, 오른쪽 "보내기" `fill` pill | 같음 (`border-bottom="none"` 으로 UIKit 구분선을 지워요) |
| 검색 | 아래에 붙는 글라스 필드, 높이 44 | 목록 아래 `backgroundMaterial="thin"` pill, 높이 44 (검색어 지우기 포함) |
| 상세 | `MaterialDetailPage`: 손잡이 있는 내용 높이 시트, 머리 52 가운데 제목 h3 600, `bg2` 카드에 라벨(`t3`)·값, 버튼 2개(보조는 iOS 시트 버튼 채움) | `navigationDetent="fit-content"`, `navigationGrabber="visible"`, 같은 머리·카드·버튼(`push.iosSheetButtonFill`). `×`·공유 없음, 아래로 밀면 닫혀요 |
| 문구 | `features/materials/constants.ts` | `domain/materials.ts` 에 그대로 |

다르게 그린 곳과 이유:
- 검색 도크는 목록 아래에 놓인 일반 행이에요. fo-mobile처럼 목록 위에 떠서 흐려지는 페이드는 없고, 키보드 회피는 플랫폼이 해요.
- 마스코트는 `components/mascot.contract` 에 있어요. bots 화면 폴더의 복사본이라 두 PR이 머지되면 하나로 합쳐요. 움직임은 아직 없어요.
- 로딩 스켈레톤은 fo-mobile `SKELETON_LINES` 와 같은 모양이고 깜빡임만 `breathe` 로 흉내 냈어요.
- 상세의 "서류로 들어가기"는 서류 보기 화면으로 가요(아래). "공고로 이동"은 `data/links.ts` 의 `postingLinks(...).web`, 링크의 "바로가기"는 링크 주소를 플랫폼 링크로 열어요.
- 서류 올리기(파일 선택)는 iOS 검증 뒤 별도 작업이에요. 그때까지 빈 상태에서 숨겨요. 북마크 탭의 "공고 둘러보기"는 Push 앱(`push://postings`)을 열고, 열리지 않으면 웹 `/postings` 로 열어요.
- 글라스 버튼은 `backgroundMaterial="thin"` 원이에요. iOS에서 어떻게 보이는지는 확인하지 못했어요.

## 서류 보기 (`doc-viewer.contract`, `doc-rename-sheet.contract`, `doc-to-profile-sheet.contract`)

상세 시트의 "서류로 들어가기"(파일, Push 문서)가 서류 보기로 가요. fo-mobile `app/(app)/(stack)/docs/[id]/*`, `screens/my/doc-viewer-screen.tsx`, `doc-rename-screen.tsx`, `doc-to-profile-sheet-screen.tsx` 와 `features/my` 가 명세예요. fo-mobile은 web 호스트가 없어서 같은 화면을 띄워 찍지 못했고, 아래 표로 코드·토큰과 맞춰 봤어요. 스크린샷은 Exact web 호스트(390x844)예요.

| | 서류 보기 | 더 보기 메뉴 | 이름 바꾸기 | 지원용 프로필로 |
|---|---|---|---|---|
| 라이트 | ![](doc-viewer-light.png) | ![](doc-menu-light.png) | ![](doc-rename-light.png) | ![](doc-to-profile-light.png) |
| 다크 | ![](doc-viewer-dark.png) | | ![](doc-rename-dark.png) | ![](doc-to-profile-dark.png) |

| 요소 | fo-mobile | push-bot |
|---|---|---|
| 화면 바탕 | `bg2` | `push.bg2` |
| 제목 줄 | `NativeTopBar` 투명, 뒤로, 가운데 `displayName(fileName)`, 공유·더 보기 | 시스템 막대 없이(`navigationBar="none"`) 뒤로 원 44, 가운데 같은 이름, 공유·더 보기를 한 `thin` 알약(88×44)에 |
| 종이 | `PAPER_SHEET`(항상 라이트) 흰 면, 반지름 3, `paperShadow.lifted`, 안쪽 30/24, 칸 간격 8, 가로 6 띄움, 높이 A4(1.414) | `color-scheme="light"` 안의 `push.paper`, 반지름 3, `push.shadow.paperLifted`, 30/24, gap 8, 좌우 6, `aspect-ratio 1 / 1.414` |
| 종이 글자 | 이름 22/33 800, 소개 14.5/21, 경력 제목 14.5/22 700, 본문 13.5/20, 작은 글 c1 19.5 | 같은 크기·줄 높이, 색은 `push.t1`·`t2`·`t3`, 머리글 `push.acText` 800 + 아래 줄 `push.line` |
| 빈 자리 막대 | 높이 6, 반지름 3, `deco` 투명도 .55, 폭 경력 92·70%, 프로젝트 88·76·82·60% | 같음(`push.deco`) |
| 아래 버튼 | `CtaBar`(위 14, 옆 16, gap 8) 'Bot한테 보내기'(secondary) + '프로필로 전환'(primary, 남은 폭), 높이 56, 반지름 28 | 같은 문구·치수(`radiusButtonIos`). 탭 막대 위에 놓여요 |
| 이름 바꾸기 | `RenameSheet`: 설명, 필드, 모두 지우기, `n/40`(넘으면 `red`), '적용' | 같은 문구·한도. 시트에 닫기 원이 있어요(자료함 시트와 같은 모양) |
| 지원용 프로필 시트 | 제목 '지원용 프로필로 만들까요?', 본문, '만들기'. 만들면 시트를 닫고 새 문서를 열어요 | 같음. 새 문서는 서류 보기(Push 문서)로 열려요 |
| 메뉴 | 파일: 이름 변경, 서류 삭제하기. Push 문서: 이름 바꾸기, 복제하기, 삭제하기 | 같은 항목, 팝오버 |
| 삭제 | 확인 '이 서류를 삭제할까요?' + `이름을 서류에서 지워요…`, 목록으로 가고 토스트 '서류를 삭제했어요' + 되돌리기 | 같은 확인·문구 |

다르게 그린 곳과 이유:
- 삭제 뒤에 목록으로 바로 가지 않고 서류 보기 위에 토스트와 되돌리기를 4초 보여 준 다음 돌아가요. 토스트와 되돌리기 상태는 자료함 목록 화면이 갖고 있어서 다른 화면에서 켤 수 없어요.
- Push 문서(`document`)는 fo-mobile `push-doc-screen` 처럼 이름·한 줄 소개·소개·경력(점과 세로줄)·기술 스택을 최신 버전(`documents/:id/versions` limit 1)에서 읽어 그려요. 변환 응답의 `jobId` 는 `?jobId=` 로 넘겨 받아 `GET ai/jobs/:id` 가 끝날 때까지 "만드는 중"을 보이고 1.5초마다 다시 읽어요. 읽지 못하는 작업은 기다리지 않아요(스피너가 끝나지 않는 일을 막아요). 내용이 비면 "아직 보여 줄 내용이 없어요"를 보여요.
- 공고가 있는 Push 문서: 기본 정보 편집(나 탭 `/me/profile/basic`), 내보내기(`data/files` 의 문서 PDF 받기·공유, 위 공유와 같은 경로), 소개·경력·기술 스택의 연필(`/me/profile/intro|career|skills`), 메뉴의 `공고 보기`(`data/links` `postingLinks`: Push 앱 `push://postings/<id>`, 열리지 않으면 웹). 공고는 문서의 `applicationId` 로 `GET applications/:id` 를 한 번 불러 `jobId` 를 얻어요(읽지 못하면 `공고 보기` 만 없어요).
- 공고가 없는 기본 프로필(`HUB_PROFILE`) 문서에만 `기본 프로필로 설정`이 있어요: 확인 뒤 `POST documents/:id/base-profile`, 성공하면 버튼이 사라지고 실패하면 "기본 프로필로 바꾸지 못했어요".
- `지원하기`(과 `지원 완료`)는 owner 결정으로 없어요(push-bot에서 새로 지원하지 않아요). 아바타와 직무 배지는 아직 없어요.
- 모든 Push 문서에 메뉴(이름 바꾸기·복제·이전 버전·삭제)가 있어요. 공고가 없는 기본 프로필(`HUB_PROFILE`)에는 삭제가 없어요. 공고가 없는 문서에는 아래 버튼 줄이 없어요.
- 되돌리기가 실패하면 "되돌리지 못했어요"를 보여요(자료함 목록과 서류 보기 둘 다).
- 파일 미리보기는 fo-mobile처럼 `GET sources/:id/profile-draft` 로 그려요. 이 응답에는 쪽수, 연락처, 프로젝트, 경력 설명이 없어요. 쪽수는 `GET materials/file/:id` 의 `pageCount` 로 `1 / n` 알약(`scrimPill`, 높이 28, 바닥 92)을 띄우고, 연락처 줄은 `me/profile` 의 `contact` 와 `me/links` 의 GitHub·포트폴리오·블로그 중 하나로 채워요(fo-mobile mock 종이의 `이메일 · github` 모양). 둘 중 하나를 못 읽으면 그 부분만 비워요. 프로젝트와 경력 설명은 fo-mobile 실제 API 경로처럼 회색 막대예요.
- 이름 길이는 fo-mobile처럼 코드 포인트로 세요(`domain/docs.ts` `titleInfo`).
- 글라스 원과 팝오버 메뉴가 iOS에서 어떻게 보이는지는 확인하지 못했어요.

| Push 문서 (라이트) | Push 문서 (다크) | 만드는 중 |
|---|---|---|
| ![](doc-profile-light.png) | ![](doc-profile-dark.png) | ![](doc-making-light.png) |

| 공고 있는 Push 문서 (라이트) | (다크) | 기본 프로필로 설정 |
|---|---|---|
| ![](doc-posting-light.png) | ![](doc-posting-dark.png) | ![](doc-setbase-light.png) |

파일 종이는 이름과 버튼이 먼저 보이고 종이 자리에 스켈레톤이 떠요(fo-mobile `Skeleton`). 초안을 읽지 못한 것은 둘로 나눠요: 서버가 읽을 수 없다고 한 파일(400, 422)은 "미리보기는 곧 볼 수 있어요", 그 밖의 실패는 "미리보기를 불러오지 못했어요"와 다시 시도예요.

## Push 문서의 아바타와 배지 (`doc-viewer.contract` 의 `DocAvatar`, `DocBadge`)

fo-mobile `screens/my/push-doc-screen.tsx` (9d2047a4)의 머리 부분을 그대로 옮겼어요. 사진·이름·직무는 `GET me/profile` 에서 읽어요.

![](doc-profile-avatar-light.png)

| 요소 | fo-mobile | push-bot |
|---|---|---|
| 아바타 | `Avatar` `PUSH_DOC_AVATAR` 84, 원. 사진이 없으면 `t1` 바탕에 `bg` 첫 글자(크기 × 0.36, 700) | `DocAvatar(size=84)` 같은 값. 사진 주소는 API 출처만 읽고(`avatarSrc`, fo-mobile `absoluteUrl`) 아니면 첫 글자 |
| 이름 | `h1`, 위 `PROFILE_NAME_TOP` 6 | `h1`, 위 6 |
| 소개 줄 | `b2` `t2` 가운데 | 같음 |
| 배지 | `Badge`: `c2` 700 `t2`, `fill`, 높이 22, 가로 7, `xs`. 직무·연차(`jobTenureLine`, "개발 · 3년차"), 공고가 없으면 `지원용 프로필`(`hubBadge`) | `DocBadge` 같은 값. `jobTenureLine` 은 `domain/docs.ts` 에 직무 이름표와 `신입`/`N년차` 규칙을 옮겼어요 |
| 간격 | 아바타·이름·소개·배지 `spacing[2]` 8, 배지 위 `spacing[1]` 4 | 같음 |

fo-mobile 쪽 스크린샷은 못 찍었어요(dev client라 web으로 못 띄워요). 배지에서 "공고 배지"는 공고가 없는 문서의 `지원용 프로필` 배지와 직무·연차 배지 둘이에요.
