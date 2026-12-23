use crate::app::steps::Fetched;
use crate::features::code::api::{code_limits, CodeLimitBlockWire, CodeLimitWire, CodeLimitsWire, LIMIT_FIVE_HOURS, LIMIT_WEEK};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::{Local, Zone};

pub fn limit_label(language: &str, limit: &str, percent: f64) -> String {
    let key = match limit {
        LIMIT_FIVE_HOURS => "code.limit.fiveHours",
        LIMIT_WEEK => "code.limit.week",
        _ => return String::new(),
    };
    catalog_text(language, key, &[("percent", &format!("{percent}"))])
}

pub fn duration_text(language: &str, from_ms: f64, to_ms: f64) -> String {
    let minutes = ((to_ms - from_ms) / 60_000.0).ceil().max(1.0) as i64;
    if minutes < 60 {
        return catalog_text(language, "code.limit.minutes", &[("n", &minutes.to_string())]);
    }
    let hours = (minutes as f64 / 60.0).ceil() as i64;
    if hours < 24 {
        return catalog_text(language, "code.limit.hours", &[("n", &hours.to_string())]);
    }
    let days = (hours as f64 / 24.0).ceil() as i64;
    let key = if days == 1 { "code.limit.day" } else { "code.limit.days" };
    catalog_text(language, key, &[("n", &days.to_string())])
}

fn month_name(language: &str, month: u32) -> String {
    let names = catalog_text(language, "code.limit.months", &[]);
    names.split(',').nth(month.saturating_sub(1) as usize).unwrap_or_default().to_string()
}

fn clock_text(language: &str, at: &Local) -> String {
    let half = if at.hour < 12 {
        catalog_text(language, "common.am", &[])
    } else {
        catalog_text(language, "common.pm", &[])
    };
    let hour = if at.hour % 12 == 0 { 12 } else { at.hour % 12 };
    catalog_text(
        language,
        "code.limit.clock",
        &[("half", &half), ("hour", &hour.to_string()), ("minute", &format!("{:02}", at.minute))],
    )
}

pub fn when_text(language: &str, now: f64, opens_at: &str, zone: Zone) -> String {
    let Some(at) = zone.parse(opens_at) else {
        return String::new();
    };
    let today = zone.at(now);
    let time = clock_text(language, &at);
    if at.year == today.year && at.month == today.month && at.day == today.day {
        return catalog_text(language, "code.limit.whenToday", &[("time", &time)]);
    }
    let month = month_name(language, at.month);
    catalog_text(
        language,
        "code.limit.whenDay",
        &[("month", &month), ("day", &at.day.to_string()), ("time", &time)],
    )
}

pub fn limit_reset_text(language: &str, now: f64, ends_at: Option<&str>, zone: Zone) -> String {
    let Some(ends_at) = ends_at else {
        return catalog_text(language, "code.limit.startsOnUse", &[]);
    };
    let Some(at) = zone.parse(ends_at) else {
        return String::new();
    };
    let time = duration_text(language, now, at.ms);
    catalog_text(language, "code.limit.resetsIn", &[("time", &time)])
}

pub fn limit_blocked_text(language: &str, limit: &str, opens_at: Option<&str>, now: f64, zone: Zone) -> String {
    if limit != LIMIT_FIVE_HOURS && limit != LIMIT_WEEK {
        return catalog_text(language, "code.limit.blocked.unknown", &[]);
    }
    let Some(when) = opens_at.map(|at| when_text(language, now, at, zone)).filter(|when| !when.is_empty()) else {
        return catalog_text(language, "code.limit.blocked.unknown", &[]);
    };
    let key = if limit == LIMIT_FIVE_HOURS {
        "code.limit.blocked.fiveHours"
    } else {
        "code.limit.blocked.week"
    };
    catalog_text(language, key, &[("when", &when)])
}

pub fn refusal_text(language: &str, reason: &str, limit: &str, opens_at: Option<&str>, now: f64, zone: Zone) -> String {
    match reason {
        "RUNNING" => catalog_text(language, "code.limit.running", &[]),
        "USED" => limit_blocked_text(language, limit, opens_at, now, zone),
        _ => catalog_text(language, "code.limit.blocked.unknown", &[]),
    }
}

fn retry_ms(blocked: &Option<CodeLimitBlockWire>, now: f64, zone: Zone) -> f64 {
    let Some(blocked) = blocked else {
        return 0.0;
    };
    if blocked.reason != "USED" {
        return 0.0;
    }
    let Some(at) = blocked.opens_at.as_deref().and_then(|opens_at| zone.parse(opens_at)) else {
        return 0.0;
    };
    let left = at.ms - now;
    if left > 0.0 {
        left
    } else {
        30_000.0
    }
}

fn row_shape(language: &str, now: f64, zone: Zone, row: &CodeLimitWire) -> shapes::CodeLimitRow {
    let percent = row.used_percent;
    shapes::CodeLimitRow {
        limit: row.limit.clone(),
        percent,
        label: limit_label(language, &row.limit, percent),
        reset_text: limit_reset_text(language, now, row.ends_at.as_deref(), zone),
        started: row.ends_at.is_some(),
        ends_at: row.ends_at.clone().unwrap_or_default(),
    }
}

fn block_shape(language: &str, now: f64, zone: Zone, blocked: &CodeLimitBlockWire) -> shapes::CodeLimitBlock {
    shapes::CodeLimitBlock {
        limit: blocked.limit.clone(),
        reason: blocked.reason.clone(),
        opens_at: blocked.opens_at.clone().unwrap_or_default(),
        key_source: blocked.key_source.clone(),
        text: refusal_text(language, &blocked.reason, &blocked.limit, blocked.opens_at.as_deref(), now, zone),
    }
}

pub fn code_limits_value(language: &str, zone: Zone, now: f64, got: Fetched) -> Result<exact_runner::Value, ApiFailure> {
    let body = got?.unwrap_or_default();
    let wire: CodeLimitsWire = code_limits(&body);
    let blocked = wire.blocked.as_ref().map(|blocked| block_shape(language, now, zone, blocked));
    Ok(shapes::CodeLimits {
        limits: wire.limits.iter().map(|row| row_shape(language, now, zone, row)).collect(),
        blocked,
        purchased_credits: wire.purchased_micro_credits,
        retry_ms: retry_ms(&wire.blocked, now, zone),
    }
    .to_value())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::utils::time::KOREA;

    const UTC: Zone = Zone::new(0);

    fn at(hour: u32, minute: u32) -> f64 {
        KOREA.date(2026, 12, 23).ms + f64::from(hour * 60 + minute) * 60_000.0
    }

    #[test]
    fn every_duration_boundary_reads_in_both_languages() {
        let cases = [
            (59_000.0, "1분", "1 min"),
            (60_000.0, "1분", "1 min"),
            (59.0 * 60_000.0, "59분", "59 min"),
            (60.0 * 60_000.0, "1시간", "1 hr"),
            (23.0 * 3_600_000.0, "23시간", "23 hr"),
            (24.0 * 3_600_000.0, "1일", "1 day"),
            (3.0 * 24.0 * 3_600_000.0, "3일", "3 days"),
        ];
        for (ms, ko, en) in cases {
            assert_eq!(duration_text("ko", 0.0, ms), ko);
            assert_eq!(duration_text("en", 0.0, ms), en);
        }
        assert_eq!(duration_text("en", 0.0, 40.0 * 60_000.0), "40 min");
    }

    #[test]
    fn a_same_day_when_uses_the_device_clock() {
        let now = at(20, 0);
        assert_eq!(when_text("ko", now, "2026-12-23T11:20:00Z", KOREA), "오후 8:20");
        assert_eq!(when_text("en", now, "2026-12-23T11:20:00Z", KOREA), "at 8:20 PM");
    }

    #[test]
    fn another_day_when_names_the_month_and_day() {
        let now = at(20, 0);
        assert_eq!(when_text("ko", now, "2026-12-24T06:20:00Z", KOREA), "12월 24일 오후 3:20");
        assert_eq!(when_text("en", now, "2026-12-24T06:20:00Z", KOREA), "on Dec 24 at 3:20 PM");
        assert_eq!(when_text("ko", now, "2026-12-30T06:20:00Z", KOREA), "12월 30일 오후 3:20");
        assert_eq!(when_text("en", now, "2026-12-30T06:20:00Z", KOREA), "on Dec 30 at 3:20 PM");
    }

    #[test]
    fn when_uses_the_given_zone() {
        let now = at(20, 0);
        assert_eq!(when_text("ko", now, "2026-12-23T11:20:00Z", KOREA), "오후 8:20");
        assert_eq!(when_text("en", now, "2026-12-23T11:20:00Z", UTC), "at 11:20 AM");
    }

    #[test]
    fn a_used_block_is_read_again_at_opens_at_or_after_30_seconds_when_past() {
        let now = at(20, 0);
        let block = |reason: &str, opens_at: &str| {
            Some(CodeLimitBlockWire {
                limit: LIMIT_FIVE_HOURS.into(),
                reason: reason.into(),
                opens_at: Some(opens_at.into()),
                key_source: "CREDITS".into(),
            })
        };
        assert_eq!(retry_ms(&block("USED", "2026-12-23T11:20:00Z"), now, KOREA), 20.0 * 60_000.0);
        assert_eq!(retry_ms(&block("USED", "2026-12-23T10:00:00Z"), now, KOREA), 30_000.0);
        assert_eq!(retry_ms(&block("RUNNING", "2026-12-23T11:20:00Z"), now, KOREA), 0.0);
        assert_eq!(retry_ms(&None, now, KOREA), 0.0);
    }

    #[test]
    fn a_row_says_when_it_resets_or_that_the_period_has_not_started() {
        let now = at(20, 0);
        assert_eq!(limit_reset_text("ko", now, Some("2026-12-23T11:20:00Z"), KOREA), "20분 뒤 다시 채워져요");
        assert_eq!(limit_reset_text("en", now, Some("2026-12-23T11:20:00Z"), KOREA), "Resets in 20 min");
        assert_eq!(limit_reset_text("ko", now, None, KOREA), "Code를 쓰면 기간이 시작돼요");
        assert_eq!(limit_reset_text("en", now, None, KOREA), "Starts when you use Code");
    }

    #[test]
    fn a_limit_row_uses_the_approved_texts() {
        assert_eq!(limit_label("ko", LIMIT_FIVE_HOURS, 40.0), "5시간 한도 40% 사용");
        assert_eq!(limit_label("en", LIMIT_WEEK, 40.0), "Weekly limit: 40% used");
        assert_eq!(limit_label("ko", "MONTH", 40.0), "");
    }

    #[test]
    fn blocked_text_follows_the_limit_and_reason() {
        let now = at(20, 0);
        assert_eq!(
            limit_blocked_text("ko", LIMIT_FIVE_HOURS, Some("2026-12-23T11:20:00Z"), now, KOREA),
            "5시간 한도를 다 썼어요. 오후 8:20에 다시 쓸 수 있어요."
        );
        assert_eq!(
            limit_blocked_text("en", LIMIT_WEEK, Some("2026-12-30T06:20:00Z"), now, KOREA),
            "You've reached your weekly limit. You can use Code again on Dec 30 at 3:20 PM."
        );
        assert_eq!(
            limit_blocked_text("ko", "MONTH", Some("2026-12-30T06:20:00Z"), now, KOREA),
            "Code를 쓸 수 있는 만큼 다 썼어요. 한도가 다시 채워지면 이어서 할 수 있어요."
        );
        assert_eq!(
            refusal_text("en", "RUNNING", LIMIT_WEEK, None, now, KOREA),
            "Send this again when your other Code run finishes."
        );
    }
}
