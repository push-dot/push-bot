use serde_json::{json, Value};

use super::cards::{
    a2ui_event, evidence_turn, open_code_turn, site_submit_fields, site_submit_turn, stage_change_turn, tool_error_turn, SITE_SUBMIT_SUMMARY, SITE_SUBMIT_TITLE,
};
use super::stream::{sent_turns_of, turn};
use super::{DAY, HOUR, MINUTE};
use crate::shared::utils::time::iso_string;

fn long_file_turn(now: f64) -> Value {
    let at = iso_string(now);
    let document = json!({
        "id": "root",
        "component": "PushDocument",
        "status": "writing",
        "title": "자기소개서 초안",
        "name": "자기소개서.md",
        "meta": "",
        "lines": [
            "안녕하세요. 백엔드 개발자 김푸시예요.",
            "저는 결제와 정산 시스템을 만들어요.",
            "처음에는 작은 배치 프로그램부터 맡았어요.",
            "매일 밤 실패한 거래를 다시 맞췄어요.",
            "그러다 보니 데이터가 어긋나는 이유를 빨리 찾아요.",
            "작년에는 정산 배치를 실시간 처리로 바꿨어요.",
            "하루 200만 건을 처리하면서도 오류를 줄였어요.",
            "팀에서는 주로 API 설계와 코드 리뷰를 맡아요.",
            "새로 온 동료가 길을 잃지 않게 문서를 남겨요.",
            "장애가 나면 로그부터 차분히 읽어요.",
            "고객 문의를 개발 언어로 옮기는 일도 좋아해요.",
            "이번에는 검색 API의 응답 속도를 절반으로 줄였어요.",
            "캐시를 넣기 전에 쿼리부터 다시 살폈어요.",
            "숫자로 확인한 뒤에야 변경을 배포했어요.",
            "협업할 때는 짧게 자주 이야기해요.",
            "모르는 것은 모른다고 말하고 바로 물어봐요.",
            "퇴근 후에는 동네 러닝을 해요.",
            "꾸준히 달리는 만큼 꾸준히 코드를 써요.",
            "귀사의 서비스에서 결제 경험을 넓히고 싶어요.",
            "특히 대규모 트래픽을 다루는 팀에 끌려요.",
            "제가 만든 기능이 사용자 하루를 편하게 했으면 해요.",
            "작은 개선을 오래 쌓는 개발자가 되고 싶어요.",
            "함께 일하게 된다면 먼저 신뢰를 쌓을게요.",
            "맡은 일은 끝까지 책임지고 마무리해요.",
            "궁금한 점은 편하게 물어봐 주세요.",
            "감사합니다."
        ]
    });
    let diff = json!({
        "id": "root",
        "component": "PushDiff",
        "title": "이력서 변경",
        "lines": [
            { "sign": "", "text": "경력" },
            { "sign": "", "text": "백엔드 개발자 · 3년차" },
            { "sign": "-", "text": "결제 시스템을 개발하고 유지보수했습니다." },
            { "sign": "+", "text": "결제·정산 시스템을 개발하고 운영했어요." },
            { "sign": "-", "text": "배치 작업을 개선했습니다." },
            { "sign": "+", "text": "정산 배치를 실시간 처리로 바꿨어요." },
            { "sign": "+", "text": "하루 200만 건을 안정적으로 처리했어요." },
            { "sign": "", "text": "주요 프로젝트" },
            { "sign": "", "text": "검색 API 개선" },
            { "sign": "-", "text": "검색 속도를 개선했습니다." },
            { "sign": "+", "text": "검색 API 응답 속도를 절반으로 줄였어요." },
            { "sign": "+", "text": "쿼리를 다시 설계하고 캐시를 적용했어요." },
            { "sign": "", "text": "협업" },
            { "sign": "-", "text": "코드 리뷰에 참여했습니다." },
            { "sign": "+", "text": "API 설계와 코드 리뷰를 맡았어요." },
            { "sign": "+", "text": "새 동료를 위해 온보딩 문서를 남겼어요." },
            { "sign": "", "text": "기술" },
            { "sign": "", "text": "Go, PostgreSQL, Redis" },
            { "sign": "-", "text": "AWS EC2를 사용했습니다." },
            { "sign": "+", "text": "AWS ECS로 배포 환경을 옮겼어요." },
            { "sign": "", "text": "자기소개" },
            { "sign": "-", "text": "성실하고 책임감 있는 개발자입니다." },
            { "sign": "+", "text": "작은 개선을 오래 쌓는 개발자예요." },
            { "sign": "+", "text": "숫자로 확인한 뒤에 배포해요." },
            { "sign": "", "text": "학력" },
            { "sign": "", "text": "컴퓨터공학을 전공했어요." }
        ]
    });
    json!({
        "id": "turn-mock-file-1",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-file-1-u", "text": "자기소개서랑 이력서 손봐 줘", "attachments": [] },
        "answer": null,
        "events": [
            a2ui_event("paper", "paper1", document, 1, &at),
            a2ui_event("diff", "diff1", diff, 2, &at),
            { "type": "token", "text": "자기소개서 초안과 이력서 변경을 준비했어요.\n\n[이력서 초안 v1](/documents/d1) · 미리보기", "seq": 3, "at": &at }
        ],
        "assistant": null
    })
}

pub(super) fn transcript(bot: &str, now: f64) -> Value {
    let mut turns = match bot {
        "push" => vec![
            evidence_turn(now - 1.0 * HOUR),
            turn(
                "turn-push-1",
                "이번 주에 지원할 공고 정리해 줘",
                "## 이번 주 지원\n- **새벽항해** 백엔드 엔지니어 · 마감 6일 전\n- **너울길모빌리티** 백엔드 엔지니어 · 마감 13일 전\n\n새벽항해 공고부터 서류를 맞춰 볼까요?",
                now - 26.0 * HOUR,
            ),
        ],
        "toss" => vec![turn(
            "turn-toss-1",
            "이 공고 정리해 줘. 내 이력서랑 맞는 포인트도 같이 봐 줘.",
            "새벽항해 백엔드 엔지니어 공고를 정리했어요.\n\n## 자격 요건\n- 백엔드 개발 경력 3년 이상\n- Kotlin 또는 Java로 API를 만들어 본 경험\n- 관계형 데이터베이스를 다뤄 본 경험\n- 협업할 때 진행 상황을 먼저 공유하는 습관\n\n## 우대 사항\n- 결제·정산처럼 정확성이 중요한 서비스를 운영해 본 경험\n- 대용량 트래픽을 처리해 본 경험\n- 테스트 코드를 꾸준히 작성해 온 경험\n\n## 준비할 것\n- 이력서에서 결제·정산 경험을 첫 문단으로 옮기기\n- 트래픽 개선 전후 수치를 한 줄로 정리하기\n- 지원 동기에 새벽항해의 항해 비유를 억지로 넣지 않기",
            now - 3.0 * HOUR,
        )],
        "carrot" => vec![
            turn(
                "turn-carrot-2",
                "적합도도 볼래",
                "적합도는 **74점**이에요. 검색 API 경험이 강점으로 잡혔어요.",
                now - 42.0 * MINUTE,
            ),
            turn(
                "turn-carrot-1",
                "새 공고 찾아 줘",
                "너울길모빌리티에서 백엔드 공고 두 건을 찾았어요. 지금 경력과 가장 잘 맞는 건 **백엔드 엔지니어** 공고예요.",
                now - 5.0 * HOUR,
            ),
        ],
        "musinsa" => vec![turn(
            "turn-musinsa-1",
            "이 문단 좀 고쳐 줘\n\n저는 대학 때부터 개발에 관심이 많았고 여러 프로젝트를 통해 다양한 경험을 쌓았습니다. 특히 팀 프로젝트에서 맡은 바 책임을 다해 좋은 결과를 낼 수 있었습니다. 입사 후에도 성실히 노력하는 인재가 되겠습니다.",
            "이렇게 바꾸면 어때요?\n\n> 교내 중고 거래 앱을 만들며 첫 배포를 경험했어요. 결제 오류를 줄이려고 밤새 로그를 뒤졌고, 그 과정에서 문제를 끝까지 붙드는 습관이 생겼어요. 도담결소프트에서도 고객 문의가 들어오면 재현부터 하고 원인을 찾아 공유하겠습니다.\n\n## 고친 이유\n- **추상적인 표현을 구체적 경험으로 바꿨어요.** \"다양한 경험\"보다 프로젝트 하나가 더 기억에 남아요.\n- **회사에서 할 일을 마지막 문장에 넣었어요.** 입사 후 포부가 직무와 이어져요.\n- **해요체로 통일했어요.** 자기소개서 전체 톤과 맞추기 쉬워요.",
            now - 3.0 * HOUR,
        )],
        "kakao" => vec![],
        "green" => vec![turn(
            "turn-green-1",
            "들찬결푸드 품질 관리 공고에서 뭘 준비하면 좋을까?",
            "들찬결푸드 품질 관리 공고를 보면 준비할 것이 보여요.\n\n- **자격 요건** 식품위생법을 이해하고 품질 검사 성적서를 다뤄 본 경험\n- **우대 사항** 생산 라인 개선이나 불량률 감소를 숫자로 보여 준 경험\n- **준비할 것** 학교 프로젝트에서 기준을 세우고 검사한 사례 한 가지\n\n경험을 한 문단으로 정리해 볼까요?",
            now - 50.0 * HOUR,
        )],
        "daon" => vec![turn(
            "turn-daon-1",
            "노을결페이 결제 백엔드 공고 자격 요건 알려 줘",
            "노을결페이 결제 백엔드 엔지니어 공고의 자격 요건이에요.\n\n- 결제나 정산 도메인에서 일해 본 경험\n- Kotlin과 Spring Boot로 API를 만든 경험\n- 장애가 나도 데이터가 어긋나지 않게 설계한 경험\n\n우대 사항은 대규모 결제 트래픽과 메시지 큐 운영 경험이에요.",
            now - 5.0 * DAY,
        )],
        "mock-file" => vec![long_file_turn(now - 5.0 * MINUTE)],
        "mock-brown" => vec![turn(
            "turn-mock-brown-1",
            "채용 공고 링크랑 파일명 확인해 줘",
            "브라운 채용 공고는 [새벽항해 채용](https://example.com/careers)에서 볼 수 있어요.\n\n전체 공고는 https://example.com/careers/jobs 에 있어요. 참고 파일은 `qa-1.txt`예요.",
            now - 10.0 * MINUTE,
        )],
        "mock-open-code" => vec![open_code_turn(now - 2.0 * MINUTE)],
        "mock-stage-change" => vec![stage_change_turn(now - 1.0 * MINUTE)],
        "mock-tool-error" => vec![tool_error_turn(now - 1.0 * MINUTE)],
        "mock-site-4" => vec![site_submit_turn(
            "mock-site-4",
            3,
            site_submit_fields(4),
            true,
            SITE_SUBMIT_SUMMARY,
            now - 6.0 * MINUTE,
        )],
        "mock-site-7" => vec![site_submit_turn(
            "mock-site-7",
            7,
            site_submit_fields(7),
            true,
            SITE_SUBMIT_SUMMARY,
            now - 7.0 * MINUTE,
        )],
        "mock-site-0" => vec![site_submit_turn(
            "mock-site-0",
            0,
            site_submit_fields(0),
            true,
            SITE_SUBMIT_SUMMARY,
            now - 8.0 * MINUTE,
        )],
        "mock-site-no-rows" => vec![site_submit_turn(
            "mock-site-no-rows",
            3,
            site_submit_fields(4),
            false,
            SITE_SUBMIT_TITLE,
            now - 9.0 * MINUTE,
        )],
        _ => vec![],
    };
    let sent = sent_turns_of(bot);
    if !sent.is_empty() {
        turns.extend(sent.into_iter().rev());
        turns.sort_by(|a, b| b["createdAt"].as_str().cmp(&a["createdAt"].as_str()));
    }
    json!({ "data": turns, "page": { "nextCursor": null, "hasMore": false }, "live": null })
}

pub(super) fn transcript_matches(bot: &str, query: &[(String, String)], now: f64) -> Value {
    let needle = query.iter().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_lowercase()).unwrap_or_default();
    let mut items = vec![];
    if !needle.is_empty() {
        let transcript = transcript(bot, now);
        for turn in transcript["data"].as_array().into_iter().flatten() {
            for side in ["user", "assistant"] {
                let message = &turn[side];
                let text = message["text"].as_str().unwrap_or_default().to_lowercase();
                if text.contains(&needle) {
                    items.push(json!({
                        "messageId": message["messageId"],
                        "turnId": turn["id"],
                        "at": turn["createdAt"]
                    }));
                }
            }
        }
    }
    items.reverse();
    json!({ "data": { "total": items.len(), "items": items } })
}
