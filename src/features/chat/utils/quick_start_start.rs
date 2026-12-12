use super::quick_start_items::QsItem;
use crate::shared::utils::names::has_batchim;
use crate::shared::utils::text::{is_js_space, js_trim};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QsInput {
    pub picked: Vec<QsItem>,
    pub url: String,
    pub chips: Vec<String>,
    pub option: bool,
    pub doc: String,
    pub document_id: String,
    pub task: String,
    pub custom: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub title: String,
    pub message: String,
    pub intent: String,
    pub document_id: String,
}

const CALENDAR_ASKS: [(&str, &str); 3] = [
    ("마감일 넣기", "북마크한 공고의 마감일을 캘린더에 넣어 주세요"),
    ("면접·커피챗 잡기", "면접과 커피챗 일정을 캘린더에 잡아 주세요"),
    ("준비 알림 만들기", "다가오는 일정마다 준비할 일을 알림으로 만들어 주세요"),
];

fn strip_scheme(url: &str) -> Option<&str> {
    url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))
}

pub fn eul_reul(word: &str) -> String {
    format!("{word}{}", if has_batchim(word) { "을" } else { "를" })
}

fn url_like(url: &str) -> bool {
    let Some(rest) = strip_scheme(url) else { return false };
    let token = &rest[..rest.find(is_js_space).unwrap_or(rest.len())];
    token.char_indices().any(|(i, c)| c == '.' && i > 0 && i + 1 < token.len())
}

fn host(url: &str) -> &str {
    let rest = strip_scheme(url).unwrap_or(url);
    &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())]
}

fn sent(title: String, message: String, intent: &str, document_id: &str) -> Option<Sent> {
    Some(Sent {
        title,
        message,
        intent: intent.into(),
        document_id: document_id.into(),
    })
}

fn topic_of(i: &QsInput) -> String {
    let custom = js_trim(&i.custom);
    if !custom.is_empty() {
        return custom.into();
    }
    i.picked.first().map(|p| p.title.clone()).unwrap_or_default()
}

pub fn start_of(key: &str, i: &QsInput) -> Option<Sent> {
    let first = i.picked.first();
    let doc_id = i.document_id.as_str();
    match key {
        "link" if url_like(js_trim(&i.url)) => sent(
            format!("{} 공고 맞춤", host(&i.url)),
            format!("{} 공고에 맞춰 {} 고쳐 주세요", js_trim(&i.url), eul_reul(&i.doc)),
            "match_posting",
            doc_id,
        ),
        "match" if !i.chips.is_empty() => {
            let only_fit = if i.option {
                ". 적합도 7점 이상인 공고만 보여 주세요"
            } else {
                ""
            };
            sent(
                "나에게 맞는 공고".into(),
                format!("{} 조건으로 공고를 찾아 주세요{only_fit}", i.chips.join(" · ")),
                "find_postings",
                doc_id,
            )
        }
        "gap" => first.and_then(|j| {
            sent(
                format!("{} 부족한 점", j.over),
                format!("{} {} 공고 요건에 비해 내 프로필에서 부족한 점을 알려 주세요", j.over, j.title),
                "gaps",
                doc_id,
            )
        }),
        "fit" => first.and_then(|j| {
            sent(
                format!("{} 적합도", j.over),
                format!("{} {} 공고와 내 프로필을 비교해서 적합도와 부족한 점을 알려 주세요", j.over, j.title),
                "fit",
                doc_id,
            )
        }),
        "boost" => first.filter(|_| !i.doc.is_empty()).and_then(|j| {
            sent(
                format!("{} 점수 올리기", j.over),
                format!("{} {} 공고에 맞춰 {} 점수를 올려 주세요", j.over, j.title, i.doc),
                "boost",
                doc_id,
            )
        }),
        "deadline" => sent(
            "마감 임박 공고 정리".into(),
            "북마크한 공고 중 일주일 안에 마감되는 공고와 준비할 일을 알려 주세요".into(),
            "deadline_postings",
            "",
        ),
        "status" if !i.picked.is_empty() => {
            let names = i.picked.iter().map(|p| p.over.as_str()).collect::<Vec<_>>().join(", ");
            sent(
                "지원 현황 정리".into(),
                format!("{names} 지원 현황을 정리하고 다음에 할 일을 알려 주세요"),
                "applications",
                "",
            )
        }
        "calendar" => {
            let (title, ask) = CALENDAR_ASKS
                .iter()
                .find(|(t, _)| *t == i.task)
                .copied()
                .unwrap_or(("이번 주 일정 정리", "이번 주 일정을 정리해 주세요"));
            sent(title.into(), format!("{}: {ask}", i.task), "calendar", "")
        }
        "hub" if !i.picked.is_empty() => {
            let parts = i.picked.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join(", ");
            sent(
                "기본 프로필 다듬기".into(),
                format!("기본 프로필의 {} 다듬어 주세요", eul_reul(&parts)),
                "hub_profile",
                doc_id,
            )
        }
        "exp" => Some(topic_of(i)).filter(|t| !t.is_empty()).and_then(|topic| {
            sent(
                format!("{topic} 프로젝트"),
                format!("{topic}을 보여 줄 작은 프로젝트를 기획해 주세요"),
                "experience",
                doc_id,
            )
        }),
        "reply" => first.and_then(|o| {
            sent(
                format!("{} 님 제안 답장", o.title),
                format!("{} 님의 제안 “{}”에 보낼 답장 초안을 써 주세요", o.title, o.body),
                "offer_reply",
                "",
            )
        }),
        "coffee" => first.and_then(|w| {
            sent(
                format!("{} 님께 커피챗", w.title),
                format!("{} 님에게 보낼 커피챗 제안 글을 써 주세요", w.title),
                "coffee_chat",
                "",
            )
        }),
        "post" => Some(topic_of(i))
            .filter(|t| !t.is_empty())
            .and_then(|topic| sent(topic.clone(), format!("“{topic}” 커리어 글 초안을 써 주세요"), "career_post", "")),
        _ => None,
    }
}

pub fn copied_link(text: &str) -> String {
    let trimmed = js_trim(text);
    match strip_scheme(trimmed) {
        Some(rest) if !rest.is_empty() && !rest.chars().any(is_js_space) => trimmed.into(),
        _ => String::new(),
    }
}

pub fn without_scheme(url: &str) -> &str {
    strip_scheme(url).unwrap_or(url)
}
