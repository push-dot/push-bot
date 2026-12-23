use crate::app::steps::Fetched;
use crate::features::code::api::{code_limits, CodeLimitBlockWire, CodeLimitWire, CodeLimitsWire, LIMIT_FIVE_HOURS, LIMIT_WEEK};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::{Local, Zone};

pub fn limit_label(language: &str, limit: &str) -> String {
    match limit {
        LIMIT_FIVE_HOURS => catalog_text(language, "code.limit.fiveHours", &[]),
        LIMIT_WEEK => catalog_text(language, "code.limit.week", &[]),
        _ => String::new(),
    }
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
    catalog_text(language, "code.limit.days", &[("n", &days.to_string())])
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
        percent_text: format!("{percent}%"),
        label: limit_label(language, &row.limit),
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

