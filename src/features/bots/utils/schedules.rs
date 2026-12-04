use serde_json::{json, Value as Json};

use crate::features::bots::constants::{
    AM, BUSY_SKIPPED, CONSENT_REQUIRED, DAILY, HOUR_UNIT, PM, RUN_FAILED, SCHEDULE_FAILED, SCHEDULE_LIMIT_DEFAULT, SCHEDULE_LIMIT_HEAD, SCHEDULE_LIMIT_TAIL,
    SCHEDULE_PROMPT_MAX, WEEKDAY, WEEKDAYS, WEEKDAY_NAMES, WEEKLY,
};
use crate::shared::api::contract::BotSchedule;
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::number::json_number;
use crate::shared::utils::text::is_js_space;
use crate::shared::utils::text::keep_hangul_words;

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleRow {
    pub id: String,
    pub prompt: String,
    pub timing: String,
    pub error: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleDraft {
    pub prompt: String,
    pub cadence: String,
    pub hour: f64,
    pub weekday: f64,
}

pub fn hour_label(hour: f64) -> String {
    let half = if hour < 12.0 { AM } else { PM };
    let shown = if hour % 12.0 == 0.0 { 12.0 } else { hour % 12.0 };
    format!("{half} {shown}{HOUR_UNIT}")
}

pub fn schedule_timing(cadence: &str, hour: f64, weekday: Option<f64>) -> String {
    if cadence == "WEEKLY" {
        let day = Some(weekday.unwrap_or(1.0))
            .filter(|d| d.fract() == 0.0 && *d >= 0.0)
            .and_then(|d| WEEKDAY_NAMES.get(d as usize))
            .copied()
            .unwrap_or("undefined");
        return format!("{WEEKLY}{day}{WEEKDAY}{}", hour_label(hour));
    }
    format!("{} {}", if cadence == "DAILY" { DAILY } else { WEEKDAYS }, hour_label(hour))
}

pub fn schedule_error_line(code: Option<&str>) -> &'static str {
    match code {
        None => "",
        Some("BOT_BUSY") => BUSY_SKIPPED,
        Some(_) => RUN_FAILED,
    }
}

pub fn schedule_row(s: &BotSchedule) -> ScheduleRow {
    ScheduleRow {
        id: s.id.clone(),
        prompt: keep_hangul_words(&s.prompt),
        timing: schedule_timing(&s.cadence, s.hour, s.weekday),
        error: keep_hangul_words(schedule_error_line(s.last_error.as_deref())),
        enabled: s.enabled,
    }
}

pub fn schedule_save_error(failure: Option<&ApiFailure>) -> String {
    let Some(f) = failure else { return SCHEDULE_FAILED.into() };
    let limit = f
        .details
        .as_ref()
        .and_then(|d| d.get("limit"))
        .and_then(Json::as_f64)
        .filter(|l| l.fract() == 0.0);
    match f.code.as_str() {
        "SCHEDULE_LIMIT" => format!("{SCHEDULE_LIMIT_HEAD}{}{SCHEDULE_LIMIT_TAIL}", limit.unwrap_or(SCHEDULE_LIMIT_DEFAULT)),
        "CONSENT_REQUIRED" => CONSENT_REQUIRED.into(),
        _ => SCHEDULE_FAILED.into(),
    }
}

pub fn schedule_body(draft: &ScheduleDraft) -> Option<Json> {
    let prompt = draft.prompt.trim_matches(is_js_space);
    let length = prompt.encode_utf16().count();
    if length == 0 || length > SCHEDULE_PROMPT_MAX {
        return None;
    }
    let mut body = json!({ "prompt": prompt, "cadence": draft.cadence, "hour": json_number(draft.hour) });
    if draft.cadence == "WEEKLY" {
        body["weekday"] = json_number(draft.weekday);
    }
    Some(body)
}

pub fn toggled(rows: &[ScheduleRow], id: &str, enabled: bool) -> Vec<ScheduleRow> {
    rows.iter()
        .map(|r| if r.id == id { ScheduleRow { enabled, ..r.clone() } } else { r.clone() })
        .collect()
}

pub fn without_row(rows: &[ScheduleRow], id: &str) -> Vec<ScheduleRow> {
    rows.iter().filter(|r| r.id != id).cloned().collect()
}
