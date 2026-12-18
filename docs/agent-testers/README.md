# AI 테스터 (mobile-agent-testers)

AI 페르소나가 iOS 시뮬레이터에서 push-bot을 실제 사용자처럼 써 보고 버그 리포트를 남긴다.
실행은 공개 저장소 `push-dot/push-bot-agent-testers`의 GitHub Actions에서 한다(public 저장소라 무료 러너).
이 저장소(push-bot)는 비공개로 남고, 소스는 테스터 저장소로 가지 않는다. 테스터는 미리 빌드한 시뮬레이터 `.app`만 받는다.

이 폴더에는 비밀 값이 없다. 비밀 값은 테스터 저장소의 GitHub secrets에만 넣는다. `secrets.env.example`은 이름만 적은 틀이다.

## 파일

| 파일 | 테스터 저장소 위치 | 내용 |
| --- | --- | --- |
| `brief.md` | `briefs/push-bot.md` | 에이전트 지시서(공통 규칙 + push-bot 메모) |
| `personas.json` | `personas.json`에 추가 | iOS 페르소나 3명(jiwoo, seojun, youngsook), ko-KR |
| `relay.py` | `scripts/push-bot/relay.py` | 러너 안 127.0.0.1:4801 릴레이 |
| `run.sh` | 이 저장소에서 실행 | 빌드 URL 등록 + 워크플로 실행 |
| `secrets.env.example` | 참고용 | 테스터 저장소 secrets 이름 |

## 릴레이 방식

QA 빌드(`eas.json`의 `agent-testers` 프로필)는 API 주소가 `http://127.0.0.1:4801`이다.
테스터 iOS 잡이 앱을 켜기 전에 `relay.py`를 띄운다.

- `POST .../auth/phone/send`, `POST .../auth/phone/verify`: SMS 없이 `STAGING_GRANT`의 staging PRO 토큰으로 답한다. 그래서 아무 번호, 아무 6자리 코드로 로그인된다.
- 나머지 요청: `STAGING_HOST`(staging push-be)로 그대로 넘긴다.
- 로그는 남기지 않는다(테스터 저장소 실행 로그는 공개).

production 주소는 어디에도 쓰지 않는다. `STAGING_HOST`에는 staging 호스트만 넣는다.

## 실행 순서

1. QA 빌드: `npx eas-cli build -p ios --profile agent-testers --non-interactive`
   - 끝나면 EAS가 시뮬레이터 `.app` 압축 파일(tar.gz) URL을 준다.
2. 테스터 저장소 secrets를 넣는다(값은 출력하거나 커밋하지 않는다). 이름은 `secrets.env.example` 참고.
   - `BUILD_ARGS`: 1번의 빌드 URL. 워크플로가 `BUILD_ARGS_SECRET`으로 받아 내려받는다.
   - `LLM_API_KEY`: OpenRouter 하위 키. 한도를 $10으로 걸고, 끝나면 키를 지운다.
   - `STAGING_HOST`, `STAGING_GRANT`, `ARTIFACT_PASSPHRASE`.
3. `bash docs/agent-testers/run.sh`로 워크플로를 실행한다.
4. 결과 받기(테스터 저장소 클론에서): `bash scripts/collect.sh <run id>`
   - 결과는 암호화돼 올라가고, `~/.mobile-agent-testers/push-dot_push-bot-agent-testers.pem`으로 푼다.
5. 리포트와 스크린샷을 직접 열어 보고, 실제 버그만 수정 PR로 만든다.
6. 정리: OpenRouter 하위 키를 지우고, 테스터 저장소의 `LLM_API_KEY`, `BUILD_ARGS` secret을 지운다.

## 지켜야 할 것

- iOS 페르소나 2~3명만, Android는 안 돌린다.
- 유료 러너 금지. iOS 에이전트 잡은 `xcode-27` 러너, 35분 제한.
- macOS 러너를 2~3번 못 받으면 멈추고 보고한다. 로컬 시뮬레이터로 대신하지 않는다.
- 비용은 하위 키 한도($10) 안에서만 쓴다.
- 공유 staging 계정이라 브리프에서 탈퇴, 로그아웃, 결제, GitHub 연결, 외부 승인은 금지한다.
