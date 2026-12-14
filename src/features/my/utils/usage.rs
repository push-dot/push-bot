use crate::features::my::constants::{
    MICRO_CREDITS_PER_CREDIT, MINUTES_PER_DAY, MINUTES_PER_HOUR, PERCENT_MAX, REPLY_CAREER, REPLY_INVITE_CLOSED, REPLY_INVITE_LIMIT, REPLY_LATER,
    REPLY_NETWORK, REPLY_NO_PHONE, REPLY_REAUTH, REPLY_SKILLS, REPLY_TENURE, SKILLS_MAX, SKILL_LENGTH_MAX,
};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::constants::MINUTE_MS;
use crate::shared::utils::number::{js_round, js_text};
use crate::shared::utils::text::is_js_space;
use crate::shared::utils::time::{month_day, Zone};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanKey {
    Free,
    Pro,
    Ultra,
}

impl PlanKey {
    pub fn as_str(self) -> &'static str {
        match self {
            PlanKey::Free => "FREE",
            PlanKey::Pro => "PRO",
            PlanKey::Ultra => "ULTRA",
        }
    }

    pub fn of(value: &str) -> Option<PlanKey> {
        [PlanKey::Free, PlanKey::Pro, PlanKey::Ultra].into_iter().find(|p| p.as_str() == value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotUsageWire {
    pub id: String,
    pub name: String,
    pub used_micro_credits: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BillingLike {
    pub plan: Option<PlanKey>,
    pub monthly_micro_credits: f64,
    pub spent_micro_credits: f64,
    pub credits_refill_at: Option<String>,
    pub payments_enabled: Option<bool>,
    pub usage_by_bot: Option<Vec<BotUsageWire>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotUsage {
    pub name: String,
    pub used: String,
    pub percent: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub ok: bool,
    pub error: String,
}

pub fn ok_reply() -> Reply {
    Reply {
        ok: true,
        error: String::new(),
    }
}

fn to_credits(micro: f64) -> f64 {
    js_round(micro / MICRO_CREDITS_PER_CREDIT)
}

fn with_commas(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn credits_text(micro: f64) -> String {
    let credits = to_credits(micro);
    if !credits.is_finite() {
        return "0 크레딧".into();
    }
    format!("{} 크레딧", with_commas(credits.max(0.0) as i64))
}

pub fn usage_amount_text(spent_micro: f64, monthly_micro: f64) -> String {
    if to_credits(monthly_micro) <= 0.0 {
        return String::new();
    }
    let spent = with_commas(to_credits(spent_micro).max(0.0) as i64);
    format!("{spent} / {}", credits_text(monthly_micro))
}

pub fn usage_percent(spent_micro: f64, monthly_micro: f64) -> f64 {
    let total = to_credits(monthly_micro);
    if total <= 0.0 {
        return -1.0;
    }
    js_round(to_credits(spent_micro) / total * PERCENT_MAX).clamp(0.0, PERCENT_MAX)
}

pub fn usage_by_bot(b: &BillingLike) -> Vec<BotUsage> {
    let total = to_credits(b.monthly_micro_credits);
    if total <= 0.0 {
        return vec![];
    }
    b.usage_by_bot
        .iter()
        .flatten()
        .map(|u| BotUsage {
            name: u.name.clone(),
            used: credits_text(u.used_micro_credits),
            percent: js_round(to_credits(u.used_micro_credits) / total * PERCENT_MAX).min(PERCENT_MAX),
        })
        .collect()
}

pub fn percent_text(n: f64) -> String {
    format!("{n}%")
}

pub fn usage_line_text(n: f64) -> String {
    format!("사용량 {}", percent_text(n))
}

pub fn usage_plan_text(plan: &str) -> String {
    if plan.is_empty() {
        "이번 달".into()
    } else {
        format!("{plan} · 이번 달")
    }
}

pub fn tenure_text(years: Option<f64>) -> String {
    years.map_or("연차".into(), |y| format!("{}년차", js_text(y)))
}

pub fn count_text(n: Option<f64>) -> String {
    n.map_or(String::new(), |n| format!("{n}개"))
}

pub fn month_day_text(iso: Option<&str>, zone: Zone) -> String {
    iso.filter(|i| !i.is_empty())
        .and_then(|i| zone.parse(i))
        .map(|at| month_day(&at))
        .unwrap_or_default()
}

pub fn refill_text(day: &str) -> String {
    if day.is_empty() {
        String::new()
    } else {
        format!("{day}에 다시 채워져요.")
    }
}

pub fn ago_text(iso: &str, now: f64, zone: Zone) -> String {
    let Some(at) = zone.parse(iso) else { return "방금".into() };
    let min = ((now - at.ms) / MINUTE_MS).floor();
    if min.is_nan() || min < 1.0 {
        return "방금".into();
    }
    if min < MINUTES_PER_HOUR {
        return format!("{min}분 전");
    }
    if min < MINUTES_PER_DAY {
        return format!("{}시간 전", (min / MINUTES_PER_HOUR).floor());
    }
    if min < MINUTES_PER_DAY * 2.0 {
        return "어제".into();
    }
    month_day(&at)
}

pub fn invites_left_text(left: f64) -> String {
    format!("남은 초대 {left}개")
}

pub fn skills_fit(skills: &[String]) -> bool {
    skills.len() <= SKILLS_MAX && skills.iter().all(|s| s.encode_utf16().count() <= SKILL_LENGTH_MAX)
}

pub fn skills_from_text(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for skill in text.split([',', '\n']).map(|s| s.trim_matches(is_js_space)).filter(|s| !s.is_empty()) {
        if !out.iter().any(|s| s == skill) {
            out.push(skill.into());
        }
    }
    out
}

pub fn to_e164(phone: &str) -> String {
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();
    let national = match digits.strip_prefix("82") {
        Some(rest) => format!("0{rest}"),
        None => digits,
    };
    let mobile =
        national.len() >= 10 && national.len() <= 11 && national.starts_with("01") && matches!(national.as_bytes()[2], b'0' | b'1' | b'6' | b'7' | b'8' | b'9');
    if mobile {
        format!("+82{}", &national[1..])
    } else {
        String::new()
    }
}

pub fn reply_for(failure: Option<&ApiFailure>, other: &str, invalid: &str) -> Reply {
    let error = |text: &str| Reply { ok: false, error: text.into() };
    let code = failure.map_or("", |f| f.code.as_str());
    match code {
        "REAUTH_REQUIRED" => return error(REPLY_REAUTH),
        "TENURE_INVALID" => return error(REPLY_TENURE),
        "PHONE_MISSING" => return error(REPLY_NO_PHONE),
        "SKILLS_INVALID" => return error(REPLY_SKILLS),
        "CAREER_INVALID" => return error(REPLY_CAREER),
        "INVITE_LIMIT" => return error(REPLY_INVITE_LIMIT),
        "BOT_ACCESS_REQUIRED" => return error(REPLY_INVITE_CLOSED),
        _ => {}
    }
    match failure.map(|f| f.kind) {
        Some(ErrorKind::Network) => error(REPLY_NETWORK),
        Some(ErrorKind::RateLimited) => error(REPLY_LATER),
        Some(ErrorKind::Invalid) => error(invalid),
        _ => error(other),
    }
}

#[cfg(test)]
mod tests {
    use super::usage_line_text;

    #[test]
    fn the_home_row_names_the_percent_as_usage() {
        assert_eq!(usage_line_text(42.0), "사용량 42%");
        assert_eq!(usage_line_text(0.0), "사용량 0%");
    }
}
