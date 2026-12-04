use super::copy::{
    ALWAYS, CAREER, COLOR, COUNT, DAY, DEADLINE, EN_DASH, LIMIT_BODY_HEAD, LIMIT_BODY_TAIL, LIMIT_TITLE_HEAD, LIMIT_TITLE_TAIL, LIMIT_UNLIMITED_BODY,
    LIMIT_UNLIMITED_TITLE, MONTH, NEWCOMER, PLAN_ORDER, UNLIMITED, YEARS, YEARS_OR_MORE,
};
use crate::contract::{BotLimit, LinkPreview, PostingWire};
use crate::domain::text::keep_hangul_words;
use crate::domain::time::{Local, Zone};

#[derive(Debug, Clone, PartialEq)]
pub struct PostingFacts {
    pub deadline: Option<Local>,
    pub career_min: Option<f64>,
    pub career_max: Option<f64>,
    pub location: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PostingRow {
    pub posting_id: String,
    pub company: String,
    pub title: String,
    pub meta: String,
    pub line: String,
    pub host: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkResult {
    Found(PostingRow),
    NotAPosting,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimitRow {
    pub plan: String,
    pub value: String,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimitCopy {
    pub title: String,
    pub body: String,
    pub rows: Vec<LimitRow>,
}

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

fn deadline_line(deadline: Option<&Local>) -> String {
    match deadline {
        Some(d) => format!("{DEADLINE}{}{MONTH}{}{DAY}", d.month, d.day),
        None => ALWAYS.into(),
    }
}

pub fn career_line(min: Option<f64>, max: Option<f64>) -> Option<String> {
    let min = min?;
    if min == 0.0 && max.is_none_or(|m| m == 0.0) {
        return Some(NEWCOMER.into());
    }
    Some(match max {
        None => format!("{CAREER}{min}{YEARS_OR_MORE}"),
        Some(max) if max == min => format!("{CAREER}{min}{YEARS}"),
        Some(max) => format!("{CAREER}{min}{EN_DASH}{max}{YEARS}"),
    })
}

pub fn posting_meta(facts: &PostingFacts, with_location: bool) -> String {
    let mut parts = vec![deadline_line(facts.deadline.as_ref())];
    parts.extend(career_line(facts.career_min, facts.career_max));
    if with_location {
        parts.extend(facts.location.clone().filter(|l| !l.is_empty()));
    }
    parts.join(" · ")
}

pub fn as_link(query: &str) -> Option<String> {
    let value = query.trim_matches(is_js_space);
    let scheme = value.get(..8).is_some_and(|h| h.eq_ignore_ascii_case("https://")) || value.get(..7).is_some_and(|h| h.eq_ignore_ascii_case("http://"));
    if scheme {
        return Some(value.into());
    }
    if value.chars().any(is_js_space) || !value.contains('.') || !value.contains('/') {
        return None;
    }
    Some(format!("https://{value}"))
}

fn line_of(company: &str, title: &str) -> String {
    keep_hangul_words(&format!("{company} · {title}"))
}

pub fn posting_row(p: &PostingWire, zone: Zone) -> PostingRow {
    let facts = PostingFacts {
        deadline: p.deadline.as_deref().and_then(|d| zone.day_of(d)),
        career_min: Some(p.career_min),
        career_max: p.career_max,
        location: None,
    };
    PostingRow {
        posting_id: p.id.clone(),
        company: p.company.clone(),
        title: p.title.clone(),
        meta: posting_meta(&facts, false),
        line: line_of(&p.company, &p.title),
        host: String::new(),
    }
}

pub fn link_result(dto: &LinkPreview, zone: Zone) -> LinkResult {
    match dto {
        LinkPreview::Found {
            posting_id,
            company,
            title,
            deadline,
            career_min,
            career_max,
            location,
            host,
        } => {
            let facts = PostingFacts {
                deadline: deadline.as_deref().and_then(|d| zone.day_of(d)),
                career_min: *career_min,
                career_max: *career_max,
                location: location.clone(),
            };
            LinkResult::Found(PostingRow {
                posting_id: posting_id.clone(),
                company: company.clone(),
                title: title.clone(),
                meta: posting_meta(&facts, true),
                line: line_of(company, title),
                host: host.clone(),
            })
        }
        LinkPreview::NotAPosting => LinkResult::NotAPosting,
    }
}

fn count_label(max: Option<f64>) -> String {
    max.map_or(UNLIMITED.into(), |m| format!("{m}{COUNT}"))
}

pub fn limit_copy(limit: &BotLimit) -> LimitCopy {
    let (title, body) = match limit.max {
        None => (LIMIT_UNLIMITED_TITLE.to_string(), LIMIT_UNLIMITED_BODY.to_string()),
        Some(max) => (
            format!("{LIMIT_TITLE_HEAD}{max}{LIMIT_TITLE_TAIL}"),
            format!("{LIMIT_BODY_HEAD}{max}{LIMIT_BODY_TAIL}"),
        ),
    };
    let max_of = |plan: &str| match plan {
        "FREE" => Some(limit.table.free),
        "PRO" => Some(limit.table.pro),
        _ => limit.table.ultra,
    };
    LimitCopy {
        title: keep_hangul_words(&title),
        body: keep_hangul_words(&body),
        rows: PLAN_ORDER
            .iter()
            .map(|plan| LimitRow {
                plan: plan.to_string(),
                value: count_label(max_of(plan)),
                current: *plan == limit.plan,
            })
            .collect(),
    }
}

pub fn color_a11y(index: usize) -> String {
    format!("{COLOR}{}", index + 1)
}
