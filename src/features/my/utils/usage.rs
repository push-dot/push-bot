use crate::features::my::constants::{MICRO_CREDITS_PER_CREDIT, MINUTES_PER_DAY, MINUTES_PER_HOUR, PERCENT_MAX, SKILLS_MAX, SKILL_LENGTH_MAX};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::{DAY_MS, MINUTE_MS};
use crate::shared::utils::number::{js_round, js_text, with_commas};
use crate::shared::utils::text::is_js_space;
use crate::shared::utils::time::{iso_string, Local, Zone};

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
    pub topup_micro_credits: f64,
    pub payments_enabled: Option<bool>,
    pub usage_by_bot: Option<Vec<BotUsageWire>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotUsage {
    pub name: String,
    pub used: String,
    pub percent: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsagePeriod {
    Day,
    Week,
    Month,
}

impl UsagePeriod {
    pub fn of(value: &str) -> Option<UsagePeriod> {
        match value {
            "day" => Some(UsagePeriod::Day),
            "week" => Some(UsagePeriod::Week),
            "month" => Some(UsagePeriod::Month),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            UsagePeriod::Day => "day",
            UsagePeriod::Week => "week",
            UsagePeriod::Month => "month",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsageModel {
    pub model: String,
    pub input_tokens: f64,
    pub output_tokens: f64,
    pub settled_micro_credits: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsageBucket {
    pub start: String,
    pub models: Vec<UsageModel>,
    pub settled_micro_credits: f64,
    pub write_off_micro_credits: f64,
    pub total_micro_credits: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct UsageSummary {
    pub buckets: Vec<UsageBucket>,
    pub dropped: usize,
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

fn below_one_credit(micro: f64) -> bool {
    micro > 0.0 && micro < MICRO_CREDITS_PER_CREDIT
}

#[cfg(test)]
pub fn credits_text(micro: f64) -> String {
    credits_text_in("ko", micro)
}

pub fn credits_text_in(language: &str, micro: f64) -> String {
    let credits = to_credits(micro);
    if !credits.is_finite() {
        return catalog_text(language, "usage.creditsZero", &[]);
    }
    if below_one_credit(micro) {
        return catalog_text(language, "usage.creditsBelowOne", &[]);
    }
    let amount = with_commas(credits.max(0.0) as i64);
    let key = if amount == "1" { "usage.creditsOne" } else { "usage.credits" };
    catalog_text(language, key, &[("credits", &amount)])
}

#[cfg(test)]
pub fn topup_text(micro: f64) -> String {
    topup_text_in("ko", micro)
}

pub fn topup_text_in(language: &str, micro: f64) -> String {
    if micro <= 0.0 {
        return String::new();
    }
    if below_one_credit(micro) {
        return catalog_text(language, "usage.topupBelowOne", &[]);
    }
    let amount = with_commas((micro / MICRO_CREDITS_PER_CREDIT).floor() as i64);
    catalog_text(language, "usage.topup", &[("credits", &amount)])
}

#[cfg(test)]
pub fn usage_amount_text(spent_micro: f64, monthly_micro: f64) -> String {
    usage_amount_text_in("ko", spent_micro, monthly_micro)
}

fn limit_text_in(language: &str, micro: f64) -> String {
    let credits = to_credits(micro);
    if !credits.is_finite() {
        return catalog_text(language, "usage.creditsZero", &[]);
    }
    let amount = with_commas(credits.max(0.0) as i64);
    let key = if amount == "1" { "usage.creditsOne" } else { "usage.credits" };
    catalog_text(language, key, &[("credits", &amount)])
}

pub fn usage_amount_text_in(language: &str, spent_micro: f64, monthly_micro: f64) -> String {
    if to_credits(monthly_micro) <= 0.0 {
        return String::new();
    }
    let spent = if below_one_credit(spent_micro) {
        catalog_text(language, "usage.creditsBelowOne", &[])
    } else {
        with_commas(to_credits(spent_micro).max(0.0) as i64)
    };
    format!("{spent} / {}", limit_text_in(language, monthly_micro))
}

pub fn usage_percent(spent_micro: f64, monthly_micro: f64) -> f64 {
    let total = to_credits(monthly_micro);
    if total <= 0.0 {
        return -1.0;
    }
    js_round(spent_micro / monthly_micro * PERCENT_MAX).clamp(0.0, PERCENT_MAX)
}

pub fn usage_by_bot(language: &str, b: &BillingLike) -> Vec<BotUsage> {
    let total = to_credits(b.monthly_micro_credits);
    if total <= 0.0 {
        return vec![];
    }
    b.usage_by_bot
        .iter()
        .flatten()
        .map(|u| BotUsage {
            name: u.name.clone(),
            used: credits_text_in(language, u.used_micro_credits),
            percent: js_round(u.used_micro_credits / b.monthly_micro_credits * PERCENT_MAX).min(PERCENT_MAX),
        })
        .collect()
}

pub fn usage_range(period: &str, now: f64, zone: Zone) -> (String, String) {
    let utc = Zone::new(0);
    let from = match UsagePeriod::of(period) {
        Some(UsagePeriod::Day) => iso_string(zone.start_of_day(&zone.at(now - 6.0 * DAY_MS))),
        Some(UsagePeriod::Week) => iso_string(zone.start_of_day(&zone.at(now - 27.0 * DAY_MS))),
        _ => date_text(&month_start(utc, &utc.at(now), 5)),
    };
    (from, iso_string(now))
}

fn month_start(zone: Zone, today: &Local, months_back: i64) -> Local {
    let index = today.year * 12 + i64::from(today.month - 1) - months_back;
    zone.date(index.div_euclid(12), index.rem_euclid(12) as u32 + 1, 1)
}

fn date_text(at: &Local) -> String {
    format!("{:04}-{:02}-{:02}", at.year, at.month, at.day)
}

pub fn usage_bucket_label(language: &str, start: &str, period: &str, zone: Zone) -> String {
    if UsagePeriod::of(period) == Some(UsagePeriod::Month) {
        let Some(at) = Zone::new(0).parse(start) else { return String::new() };
        let year = format!("{:04}", at.year);
        let month = format!("{:02}", at.month);
        return catalog_text(language, "usage.bucket.month", &[("year", &year), ("month", &month)]);
    }
    let Some(at) = zone.parse(start) else { return String::new() };
    let year = format!("{:04}", at.year);
    let month = format!("{:02}", at.month);
    let day = format!("{:02}", at.day);
    match UsagePeriod::of(period) {
        Some(UsagePeriod::Week) => {
            let end = zone.at(at.ms + 6.0 * DAY_MS);
            let end_month = format!("{:02}", end.month);
            let end_day = format!("{:02}", end.day);
            catalog_text(
                language,
                "usage.bucket.week",
                &[
                    ("year", &year),
                    ("month", &month),
                    ("day", &day),
                    ("endMonth", &end_month),
                    ("endDay", &end_day),
                ],
            )
        }
        _ => catalog_text(language, "usage.bucket.day", &[("year", &year), ("month", &month), ("day", &day)]),
    }
}

pub fn usage_tokens_text(n: f64) -> String {
    with_commas(js_round(n.max(0.0)) as i64)
}

pub fn has_usage(buckets: &[UsageBucket]) -> bool {
    buckets.iter().any(|b| b.total_micro_credits > 0.0 || !b.models.is_empty())
}

pub fn aggregate_models(buckets: &[UsageBucket]) -> Vec<UsageModel> {
    let mut models: Vec<UsageModel> = vec![];
    for model in buckets.iter().flat_map(|b| b.models.iter()) {
        let name = crate::features::code::display_name(&model.model);
        match models.iter_mut().find(|m| m.model == name) {
            Some(existing) => {
                existing.input_tokens += model.input_tokens;
                existing.output_tokens += model.output_tokens;
                existing.settled_micro_credits += model.settled_micro_credits;
            }
            None => models.push(UsageModel {
                model: name,
                input_tokens: model.input_tokens,
                output_tokens: model.output_tokens,
                settled_micro_credits: model.settled_micro_credits,
            }),
        }
    }
    models.sort_by(|a, b| b.settled_micro_credits.total_cmp(&a.settled_micro_credits).then_with(|| a.model.cmp(&b.model)));
    models
}

pub fn percent_text(n: f64) -> String {
    format!("{n}%")
}

#[cfg(test)]
pub fn usage_line_text(n: f64) -> String {
    usage_line_text_in("ko", n)
}

pub fn usage_line_text_in(language: &str, n: f64) -> String {
    catalog_text(language, "usage.line", &[("percent", &percent_text(n))])
}

#[cfg(test)]
pub fn usage_plan_text(plan: &str) -> String {
    usage_plan_text_in("ko", plan)
}

pub fn usage_plan_text_in(language: &str, plan: &str) -> String {
    if plan.is_empty() {
        catalog_text(language, "usage.thisMonth", &[])
    } else {
        catalog_text(language, "usage.planThisMonth", &[("plan", plan)])
    }
}

#[cfg(test)]
pub fn tenure_text(years: Option<f64>) -> String {
    tenure_text_in("ko", years)
}

pub fn tenure_text_in(language: &str, years: Option<f64>) -> String {
    years.map_or_else(
        || catalog_text(language, "profile.years", &[]),
        |y| {
            let years = js_text(y);
            let key = if years == "1" { "usage.tenureOne" } else { "usage.tenure" };
            catalog_text(language, key, &[("years", &years)])
        },
    )
}

#[cfg(test)]
pub fn count_text(n: Option<f64>) -> String {
    count_text_in("ko", n)
}

pub fn count_text_in(language: &str, n: Option<f64>) -> String {
    n.map_or_else(String::new, |n| catalog_text(language, "applications.count", &[("count", &n.to_string())]))
}

#[cfg(test)]
pub fn month_day_text(iso: Option<&str>, zone: Zone) -> String {
    month_day_text_in("ko", iso, zone)
}

pub fn month_day_text_in(language: &str, iso: Option<&str>, zone: Zone) -> String {
    iso.filter(|i| !i.is_empty())
        .and_then(|i| zone.parse(i))
        .map(|at| catalog_text(language, "common.monthDay", &[("month", &at.month.to_string()), ("day", &at.day.to_string())]))
        .unwrap_or_default()
}

#[cfg(test)]
pub fn refill_text(day: &str) -> String {
    refill_text_in("ko", day)
}

pub fn refill_text_in(language: &str, day: &str) -> String {
    if day.is_empty() {
        String::new()
    } else {
        catalog_text(language, "usage.refill", &[("day", day)])
    }
}

pub fn ago_text_in(language: &str, iso: &str, now: f64, zone: Zone) -> String {
    let Some(at) = zone.parse(iso) else {
        return catalog_text(language, "usage.ago.now", &[]);
    };
    let min = ((now - at.ms) / MINUTE_MS).floor();
    if min.is_nan() || min < 1.0 {
        return catalog_text(language, "usage.ago.now", &[]);
    }
    if min < MINUTES_PER_HOUR {
        return catalog_text(language, "usage.ago.minutes", &[("min", &min.to_string())]);
    }
    if min < MINUTES_PER_DAY {
        let hours = (min / MINUTES_PER_HOUR).floor();
        return catalog_text(language, "usage.ago.hours", &[("hours", &hours.to_string())]);
    }
    if min < MINUTES_PER_DAY * 2.0 {
        return catalog_text(language, "usage.ago.yesterday", &[]);
    }
    month_day_text_in(language, Some(iso), zone)
}

pub fn invites_left_text_in(language: &str, left: f64) -> String {
    catalog_text(language, "usage.invitesLeft", &[("left", &left.to_string())])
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

pub fn reply_for_in(language: &str, failure: Option<&ApiFailure>, other_key: &str, invalid_key: &str) -> Reply {
    let error = |key: &str| Reply {
        ok: false,
        error: catalog_text(language, key, &[]),
    };
    let code = failure.map_or("", |f| f.code.as_str());
    match code {
        "REAUTH_REQUIRED" => return error("my.reply.reauth"),
        "TENURE_INVALID" => return error("my.reply.tenure"),
        "PHONE_MISSING" => return error("my.reply.noPhone"),
        "SKILLS_INVALID" => return error("my.reply.skills"),
        "CAREER_INVALID" => return error("my.reply.career"),
        "INVITE_LIMIT" => return error("my.reply.inviteLimit"),
        "BOT_ACCESS_REQUIRED" => return error("my.reply.inviteClosed"),
        _ => {}
    }
    match failure.map(|f| f.kind) {
        Some(ErrorKind::Network) => error("my.reply.network"),
        Some(ErrorKind::RateLimited) => error("my.reply.later"),
        Some(ErrorKind::Invalid) => error(invalid_key),
        _ => error(other_key),
    }
}

#[cfg(test)]
mod tests {
    use super::{aggregate_models, credits_text, usage_bucket_label, usage_line_text, usage_range, UsageBucket, UsageModel};
    use crate::shared::utils::time::{Zone, KOREA};

    #[test]
    fn the_home_row_names_the_percent_as_usage() {
        assert_eq!(usage_line_text(42.0), "크레딧 42% 사용");
        assert_eq!(usage_line_text(0.0), "크레딧 0% 사용");
    }

    #[test]
    fn a_day_range_is_the_last_seven_days_in_the_device_zone() {
        let now = KOREA.date(2026, 12, 22).ms + 12.0 * 3_600_000.0;
        assert_eq!(
            usage_range("day", now, KOREA),
            ("2026-12-15T15:00:00.000Z".into(), "2026-12-22T03:00:00.000Z".into())
        );
    }

    #[test]
    fn a_week_range_is_four_weeks_and_a_month_range_starts_five_months_back() {
        let now = KOREA.date(2026, 12, 22).ms;
        assert_eq!(
            usage_range("week", now, KOREA),
            ("2026-11-24T15:00:00.000Z".into(), "2026-12-21T15:00:00.000Z".into())
        );
        assert_eq!(usage_range("month", now, KOREA), ("2026-07-01".into(), "2026-12-21T15:00:00.000Z".into()));
    }

    #[test]
    fn a_day_range_starts_at_local_midnight_in_utc() {
        let now = KOREA.date(2026, 12, 22).ms + 30.0 * 60_000.0;
        assert_eq!(
            usage_range("day", now, KOREA),
            ("2026-12-15T15:00:00.000Z".into(), "2026-12-21T15:30:00.000Z".into())
        );
        let now = Zone::new(-300).date(2026, 12, 22).ms + 12.0 * 3_600_000.0;
        assert_eq!(
            usage_range("day", now, Zone::new(-300)),
            ("2026-12-16T05:00:00.000Z".into(), "2026-12-22T17:00:00.000Z".into())
        );
        assert_eq!(
            usage_range("week", now, Zone::new(-300)),
            ("2026-11-25T05:00:00.000Z".into(), "2026-12-22T17:00:00.000Z".into())
        );
    }

    #[test]
    fn the_month_index_comes_from_the_utc_date() {
        let now = KOREA.date(2026, 1, 1).ms + 8.0 * 3_600_000.0;
        assert_eq!(usage_range("month", now, KOREA), ("2025-07-01".into(), "2025-12-31T23:00:00.000Z".into()));
    }

    #[test]
    fn a_month_range_crosses_the_year() {
        let now = KOREA.date(2026, 1, 15).ms;
        assert_eq!(usage_range("month", now, KOREA), ("2025-08-01".into(), "2026-01-14T15:00:00.000Z".into()));
    }

    #[test]
    fn a_month_label_reads_the_utc_billing_period() {
        assert_eq!(usage_bucket_label("ko", "2026-12-01T00:00:00Z", "month", Zone::new(-300)), "2026.12");
        let utc = Zone::new(0);
        assert_eq!(usage_bucket_label("en", "2026-12-01T00:00:00Z", "month", utc), "12/2026");
        assert_eq!(usage_bucket_label("en", "2026-12-05T00:00:00Z", "day", utc), "12/05/2026");
        assert_eq!(usage_bucket_label("en", "2026-12-05T00:00:00Z", "week", utc), "12/05/2026 – 12/11");
    }

    #[test]
    fn the_same_family_is_summed_across_buckets() {
        let bucket = |model: &str, input: f64, output: f64, settled: f64| UsageBucket {
            start: "2026-12-01T00:00:00Z".into(),
            models: vec![UsageModel {
                model: model.into(),
                input_tokens: input,
                output_tokens: output,
                settled_micro_credits: settled,
            }],
            settled_micro_credits: settled,
            write_off_micro_credits: 0.0,
            total_micro_credits: settled,
        };
        let models = aggregate_models(&[
            bucket("gpt-5", 10.0, 20.0, 100.0),
            bucket("claude-opus-5-5", 1.0, 2.0, 50.0),
            bucket("gpt-5", 5.0, 7.0, 25.0),
        ]);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].model, "gpt-5");
        assert_eq!(models[0].input_tokens, 15.0);
        assert_eq!(models[0].output_tokens, 27.0);
        assert_eq!(models[0].settled_micro_credits, 125.0);
        assert_eq!(models[1].model, "Opus");
    }

    #[test]
    fn model_families_group_versions_and_unknown_ids() {
        let bucket = |model: &str, input: f64, output: f64, settled: f64| UsageBucket {
            start: "2026-12-01T00:00:00Z".into(),
            models: vec![UsageModel {
                model: model.into(),
                input_tokens: input,
                output_tokens: output,
                settled_micro_credits: settled,
            }],
            settled_micro_credits: settled,
            write_off_micro_credits: 0.0,
            total_micro_credits: settled,
        };
        let models = aggregate_models(&[
            bucket("deepseek/deepseek-v4.1-flash-1017", 1.0, 2.0, 10.0),
            bucket("deepseek/deepseek-v4.1-flash-1214", 3.0, 4.0, 20.0),
            bucket("openai/gpt-5", 5.0, 6.0, 5.0),
        ]);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].model, "DeepSeek");
        assert_eq!(models[0].input_tokens, 4.0);
        assert_eq!(models[0].output_tokens, 6.0);
        assert_eq!(models[0].settled_micro_credits, 30.0);
        assert_eq!(models[1].model, "gpt-5");
    }

    #[test]
    fn family_rows_sort_by_summed_credits() {
        let bucket = |model: &str, settled: f64| UsageBucket {
            start: "2026-12-01T00:00:00Z".into(),
            models: vec![UsageModel {
                model: model.into(),
                input_tokens: 0.0,
                output_tokens: 0.0,
                settled_micro_credits: settled,
            }],
            settled_micro_credits: settled,
            write_off_micro_credits: 0.0,
            total_micro_credits: settled,
        };
        let models = aggregate_models(&[
            bucket("anthropic/claude-opus-5-5", 100.0),
            bucket("deepseek/deepseek-v4.1-flash-1017", 60.0),
            bucket("deepseek/deepseek-v4.1-flash-1214", 60.0),
        ]);
        assert_eq!(models.iter().map(|m| m.model.as_str()).collect::<Vec<_>>(), ["DeepSeek", "Opus"]);
        assert_eq!(models[0].settled_micro_credits, 120.0);
    }

    #[test]
    fn under_one_credit_sums_before_rounding() {
        let bucket = |model: &str, settled: f64| UsageBucket {
            start: "2026-12-01T00:00:00Z".into(),
            models: vec![UsageModel {
                model: model.into(),
                input_tokens: 0.0,
                output_tokens: 0.0,
                settled_micro_credits: settled,
            }],
            settled_micro_credits: settled,
            write_off_micro_credits: 0.0,
            total_micro_credits: settled,
        };
        let models = aggregate_models(&[
            bucket("deepseek/deepseek-v4.1-flash-1017", 3_000.0),
            bucket("deepseek/deepseek-v4.1-flash-1214", 3_000.0),
        ]);
        assert_eq!(models.len(), 1);
        assert_eq!(credits_text(models[0].settled_micro_credits), "1 크레딧");
    }
}
