use super::{parse_drops, parse_runs, parse_sends, MAX_CODE, MAX_RUNS};
use crate::app::flow::Flow;
use crate::shared::api::errors::{is_aborted, ApiFailure, ErrorKind};
use serde_json::Value as Json;

fn has_run(code: &str, min: usize, pred: impl Fn(char) -> bool) -> bool {
    let mut run = 0;
    for c in code.chars() {
        run = if pred(c) { run + 1 } else { 0 };
        if run >= min {
            return true;
        }
    }
    false
}

fn safe_code(code: &str) -> Option<String> {
    let valid = !code.is_empty()
        && code.len() <= MAX_CODE
        && code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !code.chars().all(|c| c.is_ascii_digit())
        && !has_run(code, 7, |c| c.is_ascii_digit())
        && !has_run(code, 16, |c| c.is_ascii_hexdigit());
    valid.then(|| code.into())
}

pub(super) fn valid_code(code: &str) -> bool {
    code == "network" || code == "unavailable" || safe_code(code).is_some()
}

pub fn failure_code(failure: &ApiFailure) -> String {
    if is_aborted(failure) {
        return "ABORTED".into();
    }
    if failure.kind == ErrorKind::Network && failure.status == 0 {
        return "network".into();
    }
    if failure.code.is_empty() || failure.code == "HTTP_ERROR" {
        return format!("HTTP_{}", failure.status);
    }
    if let Some(code) = safe_code(&failure.code) {
        return code;
    }
    format!("HTTP_{}", failure.status)
}

pub fn startup_diagnostics(value: &Json) -> String {
    let runs = parse_runs(value).unwrap_or_default();
    let start = runs.len().saturating_sub(MAX_RUNS);
    let mut lines = Vec::new();
    for run in &runs[start..] {
        lines.push(format!("startedAt {} app {} ({})", run.started_at.round() as u64, run.app_version, run.build));
        for step in &run.steps {
            lines.push(format!("{} {}ms {}", step.step, step.ms.round() as u64, step.code.as_deref().unwrap_or("ok")));
        }
    }
    for dropped in parse_drops(value).unwrap_or_default() {
        lines.push(format!("drop {} {} {}", dropped.screen, dropped.build, dropped.count));
    }
    for send in parse_sends(value).unwrap_or_default() {
        let mut line = format!("send started={}", if send.started { "yes" } else { "no" });
        if let Some(status) = send.status {
            line.push_str(&format!(" status={status}"));
        }
        if let Some(error) = &send.error {
            line.push_str(&format!(" error={error}"));
        }
        line.push_str(&format!(" {}ms", send.ms.round() as u64));
        lines.push(line);
    }
    lines.join("\n")
}
