use crate::features::my::constants::TENURE_MAX;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::js_number;
use crate::shared::utils::text::{is_js_space, js_trim};
use crate::shared::utils::time::Zone;

#[derive(Debug, Clone, PartialEq)]
pub struct Career {
    pub company: String,
    pub role: String,
    pub started_on: Option<String>,
    pub ended_on: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CareerDraft {
    pub key: String,
    pub company: String,
    pub role: String,
    pub start: String,
    pub end: String,
    pub current: bool,
    pub description: String,
}

pub fn current_role(headline: &str, careers: &[Career]) -> String {
    careers
        .iter()
        .find(|c| c.ended_on.as_deref().is_none_or(str::is_empty))
        .map_or(headline, |c| &c.role)
        .to_string()
}

pub fn parse_ym(text: &str) -> String {
    let t = js_trim(text);
    if let Some(parsed) = month_then_year(&t) {
        return parsed;
    }
    let Some(year) = t.get(..4).filter(|y| y.bytes().all(|b| b.is_ascii_digit())) else {
        return String::new();
    };
    let rest = &t[4..];
    let Some(sep) = rest.chars().next().filter(|c| matches!(c, '.' | '-' | '/') || is_js_space(*c)) else {
        return String::new();
    };
    let digits = rest[sep.len_utf8()..].trim_start_matches(is_js_space);
    if digits.is_empty() || digits.len() > 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return String::new();
    }
    let month: u32 = digits.parse().unwrap_or(0);
    if (1..=12).contains(&month) {
        format!("{year}-{month:02}")
    } else {
        String::new()
    }
}

fn month_then_year(t: &str) -> Option<String> {
    let month_len = t.bytes().take_while(u8::is_ascii_digit).count();
    if month_len != 1 && month_len != 2 {
        return None;
    }
    let rest = &t[month_len..];
    let sep = rest.chars().next()?;
    if !(matches!(sep, '.' | '-' | '/') || is_js_space(sep)) {
        return None;
    }
    let year = &rest[sep.len_utf8()..];
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let month: u32 = t[..month_len].parse().unwrap_or(0);
    if (1..=12).contains(&month) {
        Some(format!("{year}-{month:02}"))
    } else {
        Some(String::new())
    }
}

fn ym_key(date: Option<&str>) -> String {
    date.unwrap_or_default().chars().take(7).collect::<String>().replacen('-', ".", 1)
}

pub fn ym_text_in(language: &str, date: Option<&str>) -> String {
    let date = date.unwrap_or_default();
    if date.is_empty() {
        return String::new();
    }
    let (Some(year), Some(month)) = (date.get(..4), date.get(5..7)) else {
        return ym_key(Some(date));
    };
    catalog_text(language, "my.career.month", &[("year", year), ("month", month)])
}

fn start_of_month(ym: &str) -> String {
    format!("{ym}-01")
}

fn end_of_month(ym: &str) -> String {
    let year: i64 = ym.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);
    let month: u32 = ym.get(5..).and_then(|m| m.parse().ok()).unwrap_or(0);
    format!("{ym}-{}", Zone::new(0).date(year, month + 1, 0).day)
}

#[cfg(test)]
pub fn career_period(started_on: Option<&str>, ended_on: Option<&str>) -> String {
    career_period_in("ko", started_on, ended_on)
}

pub fn career_period_in(language: &str, started_on: Option<&str>, ended_on: Option<&str>) -> String {
    let ended_on = ended_on.filter(|e| !e.is_empty());
    let end = ended_on.map_or_else(|| catalog_text(language, "my.present", &[]), |e| ym_text_in(language, Some(e)));
    match (started_on.filter(|s| !s.is_empty()), ended_on) {
        (Some(start), _) => format!("{} – {end}", ym_text_in(language, Some(start))),
        (None, Some(_)) => format!("– {end}"),
        (None, None) => end,
    }
}

fn career_draft(c: &Career, index: usize, start: String, end: String) -> CareerDraft {
    let started = c.started_on.as_deref().filter(|s| !s.is_empty());
    let ended = c.ended_on.as_deref().filter(|e| !e.is_empty());
    CareerDraft {
        key: format!(
            "{}-{index}:{}:{}",
            if started.is_some() { "saved" } else { "nostart" },
            c.started_on.as_deref().unwrap_or_default(),
            c.ended_on.as_deref().unwrap_or_default()
        ),
        company: c.company.clone(),
        role: c.role.clone(),
        start,
        end,
        current: ended.is_none(),
        description: c.description.clone(),
    }
}

pub fn to_career_draft(c: &Career, index: usize) -> CareerDraft {
    let ended = c.ended_on.as_deref().filter(|e| !e.is_empty());
    career_draft(c, index, ym_key(c.started_on.as_deref()), ym_key(ended))
}

pub fn to_career_draft_in(language: &str, c: &Career, index: usize) -> CareerDraft {
    let ended = c.ended_on.as_deref().filter(|e| !e.is_empty());
    career_draft(c, index, ym_text_in(language, c.started_on.as_deref()), ym_text_in(language, ended))
}

fn saved_key(key: &str) -> Option<(&str, &str, &str)> {
    let (head, rest) = key.split_once('-')?;
    if head != "saved" && head != "nostart" {
        return None;
    }
    let mut parts = rest.split(':');
    let (index, start, end) = (parts.next()?, parts.next()?, parts.next()?);
    let valid = parts.next().is_none() && !index.is_empty() && index.bytes().all(|b| b.is_ascii_digit());
    valid.then_some((head, start, end))
}

fn date_of(typed: &str, saved: Option<&str>, pick: fn(&str) -> String) -> String {
    match saved.filter(|s| !s.is_empty()) {
        Some(saved) if ym_key(Some(saved)) == ym_key(Some(typed)) => saved.into(),
        _ => pick(typed),
    }
}

pub fn to_career(d: &CareerDraft) -> Option<Career> {
    let saved = saved_key(&d.key);
    let no_start = js_trim(&d.start).is_empty() && saved.is_some_and(|s| s.0 == "nostart");
    let start = if no_start { String::new() } else { parse_ym(&d.start) };
    let end = if d.current { None } else { Some(parse_ym(&d.end)) };
    let end_missing = end.as_deref().is_some_and(str::is_empty);
    if js_trim(&d.company).is_empty() || js_trim(&d.role).is_empty() || (start.is_empty() && !no_start) || end_missing {
        return None;
    }
    let end = end.filter(|e| !e.is_empty());
    if let Some(end) = &end {
        if !start.is_empty() && *end < start {
            return None;
        }
    }
    Some(Career {
        company: js_trim(&d.company).into(),
        role: js_trim(&d.role).into(),
        started_on: (!start.is_empty()).then(|| date_of(&start, saved.map(|s| s.1), start_of_month)),
        ended_on: end.map(|end| date_of(&end, saved.map(|s| s.2), end_of_month)),
        description: js_trim(&d.description).into(),
    })
}

pub fn careers_from_drafts(drafts: &[CareerDraft]) -> Option<Vec<Career>> {
    drafts.iter().map(to_career).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tenure {
    Clear,
    Years(f64),
    Invalid,
}

pub fn parse_tenure(text: &str) -> Tenure {
    if js_trim(text).is_empty() {
        return Tenure::Clear;
    }
    let n = js_number(text);
    if n.fract() == 0.0 && (0.0..=TENURE_MAX).contains(&n) {
        Tenure::Years(n)
    } else {
        Tenure::Invalid
    }
}
