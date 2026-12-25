use serde_json::{json, Value};

use super::{DAY, HOUR};
use crate::shared::utils::time::iso_string;

pub(super) fn offers(now: f64) -> Value {
    json!({
        "data": [
            {
                "id": "offer-toss",
                "status": "SENT",
                "message": "안녕하세요! 새벽항해에서 결제 정산 시스템을 함께 만들 백엔드 엔지니어를 찾고 있어요. 편하실 때 이야기 나눌 수 있을까요?",
                "createdAt": iso_string(now - 2.0 * HOUR),
                "sender": { "displayName": "김민수" },
                "posting": { "id": "posting-toss", "company": "새벽항해", "title": "백엔드 엔지니어" }
            },
            {
                "id": "offer-carrot",
                "status": "READ",
                "message": "너울길모빌리티 백엔드 팀에서 커피챗 제안드려요. 검색 API 경험을 듣고 싶어요.",
                "createdAt": iso_string(now - 9.0 * HOUR),
                "sender": { "displayName": "박지영" },
                "posting": { "id": "posting-carrot", "company": "너울길모빌리티", "title": "백엔드 엔지니어" }
            },
            {
                "id": "offer-musinsa",
                "status": "SENT",
                "message": "온결헬스 플랫폼 팀에서 함께 일하고 싶어 연락드렸어요. 짧게 통화 가능하실까요?",
                "createdAt": iso_string(now - 2.0 * DAY),
                "sender": { "displayName": "이도현" },
                "posting": { "id": "posting-musinsa", "company": "온결헬스", "title": "플랫폼 엔지니어" }
            }
        ]
    })
}

pub(super) fn postings(now: f64) -> Vec<Value> {
    [
        ("posting-toss", "새벽항해", "백엔드 엔지니어", "서울", 3.0, 8.0, 5.0),
        ("posting-carrot", "너울길모빌리티", "백엔드 엔지니어", "서울", 2.0, 6.0, 12.0),
        ("posting-musinsa", "온결헬스", "플랫폼 엔지니어", "서울", 4.0, 9.0, 20.0),
    ]
    .into_iter()
    .map(|(id, company, title, location, career_min, career_max, days)| {
        json!({
            "id": id,
            "company": company,
            "title": title,
            "location": location,
            "careerMin": career_min,
            "careerMax": career_max,
            "deadline": iso_string(now + days * DAY)
        })
    })
    .collect()
}

pub(super) fn persons() -> Vec<Value> {
    vec![
        json!({ "userId": "person-1", "displayName": "김민수", "headline": "새벽항해 백엔드 엔지니어" }),
        json!({ "userId": "person-2", "displayName": "박지영", "headline": "너울길모빌리티 백엔드 엔지니어" }),
    ]
}

pub(super) fn links(now: f64) -> Vec<Value> {
    vec![
        json!({
            "id": "link-portfolio",
            "title": "포트폴리오",
            "url": "https://example.com/portfolio",
            "kind": "portfolio",
            "addedAt": iso_string(now - 12.0 * DAY)
        }),
        json!({
            "id": "link-blog",
            "title": "기술 블로그",
            "url": "https://example.com/blog",
            "kind": "blog",
            "addedAt": iso_string(now - 12.0 * DAY)
        }),
    ]
}

pub(super) fn sources(now: f64) -> Value {
    json!({
        "id": "source-resume",
        "fileName": "김서연_이력서_2026.pdf",
        "size": 182_400,
        "createdAt": iso_string(now - 4.0 * DAY),
        "origin": "UPLOAD"
    })
}

fn document_application(id: &str) -> Value {
    match id {
        "doc-resume" => json!("app-toss"),
        "doc-intro" => json!("app-carrot"),
        _ => Value::Null,
    }
}

pub(super) fn document_head(id: &str, now: f64) -> Value {
    let title = match id {
        "doc-resume" => "김서연_이력서_2026.pdf",
        "doc-resume-toss" => "김서연_이력서_새벽항해.pdf",
        "doc-resume-daangn" => "김서연_이력서_너울길모빌리티.pdf",
        "doc-intro" => "김서연_자기소개서_2026.pdf",
        "doc-hub" => "허브 프로필",
        _ => "자료",
    };
    let (base, posting) = match id {
        "doc-resume-toss" => (Some("doc-resume"), Some("새벽항해 · 백엔드 엔지니어")),
        "doc-resume-daangn" => (Some("doc-resume"), Some("너울길모빌리티 · 백엔드 엔지니어")),
        _ => (None, None),
    };
    let mut head = json!({
        "id": id,
        "revision": 1,
        "status": "ACTIVE",
        "title": title,
        "kind": "RESUME",
        "applicationId": document_application(id),
        "updatedAt": iso_string(now - 1.0 * DAY),
        "baseDocumentId": base,
        "postingTitle": posting,
    });
    if id == "doc-intro" {
        head["applicationIds"] = json!(["app-carrot", "app-musinsa"]);
    }
    head
}

pub(super) fn documents(now: f64) -> Value {
    json!({
        "id": "doc-hub",
        "fileName": "허브 프로필",
        "size": 4_096,
        "createdAt": iso_string(now - 1.0 * DAY),
        "origin": "AI"
    })
}

fn document(id: &str, title: &str, base: Option<&str>, posting: Option<&str>, now: f64) -> Value {
    json!({
        "kind": "document",
        "id": id,
        "title": title,
        "docKind": "RESUME",
        "origin": "AI",
        "applicationId": document_application(id),
        "createdBy": { "id": "push", "kind": "push", "displayName": "Push Bot" },
        "updatedAt": iso_string(now - 1.0 * DAY),
        "baseDocumentId": base,
        "postingTitle": posting,
    })
}

fn material(kind: &str, id: &str, title: &str, now: f64) -> Value {
    match kind {
        "posting" => json!({
            "kind": "posting",
            "id": id,
            "title": title,
            "company": "새벽항해",
            "deadline": iso_string(now + 5.0 * DAY),
            "closed": false,
            "careerMin": 3.0,
            "careerMax": 8.0,
            "employmentType": "정규직",
            "location": "서울",
            "bookmarkedAt": iso_string(now - 2.0 * DAY)
        }),
        "link" => {
            let (url, host, link_kind) = match id {
                "link-portfolio" => ("https://example.com/portfolio", "example.com", "portfolio"),
                "link-blog" => ("https://example.com/blog", "example.com", "blog"),
                _ => ("https://example.com", "example.com", "other"),
            };
            json!({
                "kind": "link",
                "id": id,
                "title": title,
                "url": url,
                "host": host,
                "linkKind": link_kind,
                "addedAt": iso_string(now - 12.0 * DAY),
                "lastCheckedAt": iso_string(now - 1.0 * DAY),
                "lastCheckOk": true
            })
        }
        "file" => json!({
            "kind": "file",
            "id": id,
            "title": title,
            "mimeType": "application/pdf",
            "size": 182_400,
            "pageCount": 4,
            "origin": "UPLOAD",
            "createdBy": null,
            "updatedAt": iso_string(now - 4.0 * DAY)
        }),
        _ => document(id, title, None, None, now),
    }
}

pub(super) fn material_of(kind: &str, id: &str, now: f64) -> Value {
    let title = match id {
        "doc-resume" => "김서연_이력서_2026.pdf",
        "doc-resume-toss" => "김서연_이력서_새벽항해.pdf",
        "doc-resume-daangn" => "김서연_이력서_너울길모빌리티.pdf",
        "doc-intro" => "김서연_자기소개서_2026.pdf",
        "file-portfolio" => "김서연_포트폴리오_2026.pdf",
        "file-coverletter" => "김서연_자기소개서_도담결소프트.pdf",
        "posting-toss" => "백엔드 엔지니어",
        "link-portfolio" => "포트폴리오",
        "link-blog" => "기술 블로그",
        _ => "자료",
    };
    if kind == "document" {
        let (base, posting) = match id {
            "doc-resume-toss" => (Some("doc-resume"), Some("새벽항해 · 백엔드 엔지니어")),
            "doc-resume-daangn" => (Some("doc-resume"), Some("너울길모빌리티 · 백엔드 엔지니어")),
            _ => (None, None),
        };
        return document(id, title, base, posting, now);
    }
    material(kind, id, title, now)
}

pub(super) fn materials(now: f64, query: &[(String, String)]) -> Value {
    let tab = query.iter().find(|(k, _)| k == "tab").map(|(_, v)| v.as_str()).unwrap_or("all");
    let needle = query.iter().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_lowercase()).unwrap_or_default();
    let sections: [(&str, Vec<Value>); 3] = [
        (
            "doc",
            vec![
                material("document", "doc-resume", "김서연_이력서_2026.pdf", now),
                document(
                    "doc-resume-toss",
                    "김서연_이력서_새벽항해.pdf",
                    Some("doc-resume"),
                    Some("새벽항해 · 백엔드 엔지니어"),
                    now,
                ),
                document(
                    "doc-resume-daangn",
                    "김서연_이력서_너울길모빌리티.pdf",
                    Some("doc-resume"),
                    Some("너울길모빌리티 · 백엔드 엔지니어"),
                    now,
                ),
                material("document", "doc-intro", "김서연_자기소개서_2026.pdf", now),
                material("file", "file-portfolio", "김서연_포트폴리오_2026.pdf", now),
                material("file", "file-coverletter", "김서연_자기소개서_도담결소프트.pdf", now),
            ],
        ),
        ("bookmark", vec![material("posting", "posting-toss", "백엔드 엔지니어", now)]),
        (
            "link",
            vec![
                material("link", "link-portfolio", "포트폴리오", now),
                material("link", "link-blog", "기술 블로그", now),
            ],
        ),
    ];
    let mut counts = serde_json::Map::new();
    let mut kept = Vec::new();
    for (section, items) in sections {
        let items: Vec<Value> = items
            .into_iter()
            .filter(|item| needle.is_empty() || item["title"].as_str().is_some_and(|title| title.to_lowercase().contains(&needle)))
            .filter(|_| tab == "all" || tab == section)
            .collect();
        counts.insert(section.to_string(), json!(items.len()));
        kept.push(json!({ "section": section, "items": items, "nextCursor": null }));
    }
    json!({ "data": { "counts": counts, "sections": kept } })
}

pub(super) fn applications(now: f64) -> Value {
    let rows: Vec<Value> = [
        ("green", "green-quality", "들찬결푸드", "식품 품질 관리", "APPLIED", 1.0, 6.0),
        ("carrot", "moa-backend", "너울길모빌리티", "백엔드 엔지니어", "SCREENING", 4.0, 12.0),
        ("musinsa", "ongyeol-platform", "온결헬스", "플랫폼 엔지니어", "SCREENING", 6.0, 20.0),
        ("toss", "saebyeok-backend", "새벽항해", "백엔드 엔지니어", "INTERVIEW", 11.0, 5.0),
        ("kakao", "hangyeol-server", "도담결소프트", "서버 개발자", "INTERVIEW", 14.0, -6.0),
        ("daon", "daon-payment", "노을결페이", "결제 백엔드 엔지니어", "OFFER", 20.0, -12.0),
    ]
    .into_iter()
    .map(|(id, page, company, title, stage, applied_days_ago, deadline_in_days)| {
        json!({
            "id": format!("app-{id}"),
            "jobId": format!("job-{id}"),
            "postingId": format!("posting-{id}"),
            "sourceUrl": format!("https://example.com/jobs/{page}"),
            "company": company,
            "title": title,
            "stage": stage,
            "deadline": iso_string(now + deadline_in_days * DAY),
            "appliedAt": iso_string(now - applied_days_ago * DAY),
            "createdAt": iso_string(now - (applied_days_ago + 2.0) * DAY)
        })
    })
    .collect();
    let total = rows.len();
    json!({ "data": rows, "page": { "hasMore": false, "nextCursor": null, "total": total } })
}
