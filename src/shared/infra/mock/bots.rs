use serde_json::{json, Value};

use super::cards::{SITE_SUBMIT_SUMMARY, SITE_SUBMIT_TITLE};
use super::transcript::{transcript, transcript_matches};
use super::{enabled, DAY, MINUTE};
use crate::shared::utils::time::iso_string;

pub(super) fn bot_route(method: &str, rest: &str, query: &[(String, String)], now: f64) -> Value {
    let mut parts = rest.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    let third = parts.next().unwrap_or("");
    match (method, first, second, third) {
        ("GET", "search", _, _) => json!({ "data": { "bots": [], "messages": [], "botTotal": 0, "messageTotal": 0 } }),
        ("POST", "link-preview", _, _) => json!({ "data": { "status": "not_found" } }),
        ("GET", id, "", _) if !id.is_empty() => json!({ "data": bot_json(bot_of_id(id), now) }),
        ("PATCH", id, "", _) if !id.is_empty() => json!({ "data": bot_json(bot_of_id(id), now) }),
        ("DELETE", id, "", _) if !id.is_empty() => json!({ "data": null }),
        ("POST", _id, "read", _) => json!({ "data": null }),
        ("GET", id, "transcript", "") => transcript(id, now),
        ("GET", id, "transcript", "matches") => transcript_matches(id, query, now),
        ("DELETE", _, "transcript", _) => json!({ "data": null }),
        ("POST", _, "stream", "cancel") => json!({ "data": { "resumable": false } }),
        _ => json!({ "data": null }),
    }
}

pub(super) struct MockBot {
    id: &'static str,
    name: &'static str,
    color: Option<&'static str>,
    preview: &'static str,
    unread: bool,
    minutes_ago: f64,
    posting: Option<(&'static str, &'static str)>,
    fit: Option<f64>,
}

pub(super) static BOTS: [MockBot; 16] = [
    MockBot {
        id: "push",
        name: "Push Bot",
        color: None,
        preview: "",
        unread: false,
        minutes_ago: 1.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "toss",
        name: "새벽항해",
        color: Some("violet"),
        preview: "백엔드 엔지니어 공고, 서류 마감이 5일 남았어요",
        unread: true,
        minutes_ago: 0.0,
        posting: Some(("posting-toss", "백엔드 엔지니어")),
        fit: Some(82.0),
    },
    MockBot {
        id: "carrot",
        name: "너울길모빌리티",
        color: Some("coral"),
        preview: "백엔드 엔지니어 서류 합격 소식이에요",
        unread: true,
        minutes_ago: 12.0,
        posting: Some(("posting-carrot", "백엔드 엔지니어")),
        fit: Some(74.0),
    },
    MockBot {
        id: "musinsa",
        name: "온결헬스",
        color: Some("gray"),
        preview: "자기소개서에서 고친 문장 세 개를 보냈어요",
        unread: false,
        minutes_ago: 3.0 * 60.0,
        posting: Some(("posting-musinsa", "플랫폼 엔지니어")),
        fit: Some(68.0),
    },
    MockBot {
        id: "kakao",
        name: "도담결소프트",
        color: Some("amber"),
        preview: "서버 개발자 면접 예상 질문을 정리했어요",
        unread: false,
        minutes_ago: 30.0 * 60.0,
        posting: Some(("posting-kakao", "서버 개발자")),
        fit: Some(61.0),
    },
    MockBot {
        id: "green",
        name: "들찬결푸드",
        color: Some("green"),
        preview: "품질 관리 직무 공고를 새로 찾았어요",
        unread: false,
        minutes_ago: 50.0 * 60.0,
        posting: Some(("posting-green", "식품 품질 관리")),
        fit: Some(77.0),
    },
    MockBot {
        id: "daon",
        name: "노을결페이",
        color: Some("blue"),
        preview: "결제 백엔드 공고의 자격 요건을 정리했어요",
        unread: false,
        minutes_ago: 5.0 * 24.0 * 60.0,
        posting: Some(("posting-daon", "결제 백엔드 엔지니어")),
        fit: Some(88.0),
    },
    MockBot {
        id: "mock-file",
        name: "긴 파일 미리보기",
        color: Some("blue"),
        preview: "자기소개서 초안과 이력서 변경을 보냈어요",
        unread: false,
        minutes_ago: 5.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-brown",
        name: "브라운",
        color: Some("brown"),
        preview: "채용 공고 링크를 보냈어요",
        unread: false,
        minutes_ago: 10.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-open-code",
        name: "Code 기획서",
        color: Some("violet"),
        preview: "이 기획서로 Code에서 만들까요?",
        unread: true,
        minutes_ago: 2.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-stage-change",
        name: "단계 변경",
        color: Some("violet"),
        preview: "지원 단계를 바꿔요",
        unread: true,
        minutes_ago: 1.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-tool-error",
        name: "도구 오류",
        color: Some("gray"),
        preview: "일정을 불러오지 못했어요. 잠시 뒤에 다시 시도해 주세요.",
        unread: false,
        minutes_ago: 1.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-4",
        name: "사이트 제출 4",
        color: Some("blue"),
        preview: SITE_SUBMIT_SUMMARY,
        unread: false,
        minutes_ago: 6.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-7",
        name: "사이트 제출 7",
        color: Some("violet"),
        preview: SITE_SUBMIT_SUMMARY,
        unread: false,
        minutes_ago: 7.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-0",
        name: "사이트 제출 0",
        color: Some("coral"),
        preview: SITE_SUBMIT_SUMMARY,
        unread: false,
        minutes_ago: 8.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-no-rows",
        name: "사이트 제출 요약",
        color: Some("gray"),
        preview: SITE_SUBMIT_TITLE,
        unread: false,
        minutes_ago: 9.0,
        posting: None,
        fit: None,
    },
];

fn bot_of_id(id: &str) -> &'static MockBot {
    BOTS.iter().find(|bot| bot.id == id).unwrap_or(&BOTS[1])
}

pub(super) fn bot_json(bot: &MockBot, now: f64) -> Value {
    let push = bot.color.is_none();
    let (kind, company) = if push { ("push", "") } else { ("company", bot.name) };
    let activity_at = iso_string(now - bot.minutes_ago * MINUTE);
    json!({
        "id": bot.id,
        "kind": kind,
        "displayName": bot.name,
        "companyName": company,
        "color": bot.color,
        "postingId": bot.posting.map(|p| p.0),
        "notificationsMuted": false,
        "revision": 3,
        "createdAt": iso_string(now - 40.0 * DAY),
        "lastActivityAt": &activity_at,
        "lastMessage": { "preview": bot.preview, "at": &activity_at, "fromBot": true },
        "unread": bot.unread,
        "activity": null,
        "outcome": null,
        "posting": bot.posting.map(|(id, title)| json!({
            "id": id,
            "title": title,
            "deadline": iso_string(now + 5.0 * DAY),
            "closed": false
        })),
        "fit": bot.fit.map(|score| json!({ "score": score })),
        "materialCount": 5,
        "allowedSites": [
            { "id": "site-example", "host": "example.com", "allowedAt": iso_string(now - 6.0 * DAY), "kind": "posting" }
        ]
    })
}

const PROMO_BOT_IDS: [&str; 7] = ["push", "toss", "carrot", "musinsa", "kakao", "green", "daon"];

fn promo_bots() -> Vec<&'static MockBot> {
    BOTS.iter().filter(|bot| PROMO_BOT_IDS.contains(&bot.id)).collect()
}

pub(super) fn bots(now: f64) -> Value {
    let visible: Vec<&MockBot> = if enabled() { promo_bots() } else { BOTS.iter().collect() };
    json!({
        "data": visible.iter().map(|bot| bot_json(bot, now)).collect::<Vec<_>>(),
        "limit": { "plan": "PRO", "max": 10, "used": 4, "table": { "FREE": 3, "PRO": 10, "ULTRA": 50 } }
    })
}
