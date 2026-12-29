use super::localized::{self, Slot};
use crate::features::bots::constants::{EN_DASH, PLAN_ORDER};

use crate::shared::api::contract::{BotLimit, LinkPreview, PostingWire};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::{is_js_space, keep_hangul_joined, keep_hangul_words};
use crate::shared::utils::time::{Local, Zone};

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

const NUMBER_ROOM: usize = 24;

fn push_career(language: &str, out: &mut String, min: f64, max: Option<f64>) {
    match max {
        None if min == 0.0 => out.push_str(localized::career_newcomer(language)),
        Some(max) if max == 0.0 && min == 0.0 => out.push_str(localized::career_newcomer(language)),
        None => localized::push_template(out, localized::career_min_only(language), &[("min", Slot::Number(min))]),
        Some(max) if max == min => {
            let template = if min == 1.0 {
                localized::career_exact_one(language)
            } else {
                localized::career_exact(language)
            };
            localized::push_template(out, template, &[("min", Slot::Number(min))]);
        }
        Some(max) => localized::push_template(
            out,
            localized::career_range(language),
            &[("min", Slot::Number(min)), ("max", Slot::Number(max))],
        ),
    }
}

pub fn career_line(language: &str, min: Option<f64>, max: Option<f64>) -> Option<String> {
    let min = min?;
    let mut out = String::with_capacity(NUMBER_ROOM * 2 + EN_DASH.len() + 16);
    push_career(language, &mut out, min, max);
    Some(out)
}

pub fn posting_meta(language: &str, facts: &PostingFacts, with_location: bool) -> String {
    let mut out = String::with_capacity(64);
    match facts.deadline.as_ref() {
        Some(d) => localized::push_template(
            &mut out,
            localized::posting_deadline(language),
            &[("m", Slot::Number(d.month as f64)), ("d", Slot::Number(d.day as f64))],
        ),
        None => out.push_str(localized::posting_always(language)),
    }
    if let Some(min) = facts.career_min {
        out.push_str(" · ");
        push_career(language, &mut out, min, facts.career_max);
    }
    let location = with_location.then_some(facts.location.as_deref()).flatten().filter(|l| !l.is_empty());
    if let Some(location) = location {
        out.push_str(" · ");
        out.push_str(location);
    }
    out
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
    keep_hangul_joined(&[company, title], " · ")
}

pub fn posting_row(language: &str, p: &PostingWire, zone: Zone) -> PostingRow {
    localized::warm(language);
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
        meta: posting_meta(language, &facts, false),
        line: line_of(&p.company, &p.title),
        host: String::new(),
    }
}

pub fn link_result(language: &str, dto: &LinkPreview, zone: Zone) -> LinkResult {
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
                meta: posting_meta(language, &facts, true),
                line: line_of(company, title),
                host: host.clone(),
            })
        }
        LinkPreview::NotAPosting => LinkResult::NotAPosting,
    }
}

fn count_label(language: &str, max: Option<f64>) -> String {
    match max {
        Some(max) => {
            let max = max.to_string();
            catalog_text(language, "bot.limit.count", &[("n", &max)])
        }
        None => catalog_text(language, "bot.limit.unlimited", &[]),
    }
}

pub fn limit_copy(language: &str, limit: &BotLimit) -> LimitCopy {
    let (title, body) = match limit.max {
        None => (
            catalog_text(language, "bot.limit.unlimitedTitle", &[]),
            catalog_text(language, "bot.limit.unlimitedBody", &[]),
        ),
        Some(max) => {
            let max = max.to_string();
            (
                catalog_text(language, "bot.limit.title", &[("max", &max)]),
                catalog_text(language, "bot.limit.body", &[("max", &max)]),
            )
        }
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
                value: count_label(language, max_of(plan)),
                current: *plan == limit.plan,
            })
            .collect(),
    }
}

pub fn color_a11y(language: &str, index: usize) -> String {
    let number = (index + 1).to_string();
    catalog_text(language, "bot.color.a11y", &[("n", &number)])
}
