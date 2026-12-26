use super::{valid_code, MAX_STEPS, SCREEN_NAMES, STEP_NAMES};
use crate::app::flow::Flow;
use crate::features::chat::SendDiag;
use serde_json::{json, Value as Json};

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub step: String,
    pub ms: f64,
    pub code: Option<String>,
}

impl Step {
    pub(super) fn to_json(&self) -> Json {
        json!({ "step": self.step, "ms": self.ms.round() as u64, "code": self.code })
    }

    pub(super) fn from_json(value: &Json) -> Option<Step> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["step", "ms", "code"].contains(&key.as_str())) {
            return None;
        }
        let step = object.get("step")?.as_str()?;
        if !STEP_NAMES.contains(&step) {
            return None;
        }
        let ms = object.get("ms")?.as_f64()?;
        if !ms.is_finite() || !(0.0..=3_600_000.0).contains(&ms) {
            return None;
        }
        let code = match object.get("code")? {
            Json::Null => None,
            Json::String(code) if valid_code(code) => Some(code.clone()),
            _ => return None,
        };
        Some(Step { step: step.into(), ms, code })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub started_at: f64,
    pub app_version: String,
    pub build: String,
    pub steps: Vec<Step>,
}

impl Run {
    pub(super) fn to_json(&self) -> Json {
        json!({
            "startedAt": self.started_at.round() as u64,
            "appVersion": self.app_version,
            "build": self.build,
            "steps": self.steps.iter().map(Step::to_json).collect::<Vec<_>>(),
        })
    }

    pub(super) fn from_json(value: &Json) -> Option<Run> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["startedAt", "appVersion", "build", "steps"].contains(&key.as_str())) {
            return None;
        }
        let started_at = object.get("startedAt")?.as_f64()?;
        if !started_at.is_finite() || started_at < 0.0 {
            return None;
        }
        let app_version = safe_label(object.get("appVersion")?.as_str()?)?;
        let build = safe_label(object.get("build")?.as_str()?)?;
        let steps = object.get("steps")?.as_array()?;
        if steps.len() > MAX_STEPS {
            return None;
        }
        Some(Run {
            started_at,
            app_version,
            build,
            steps: steps.iter().map(Step::from_json).collect::<Option<Vec<_>>>()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dropped {
    pub screen: String,
    pub build: String,
    pub count: u64,
}

impl Dropped {
    pub(super) fn to_json(&self) -> Json {
        json!({ "screen": self.screen, "build": self.build, "count": self.count })
    }

    pub(super) fn from_json(value: &Json) -> Option<Dropped> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["screen", "build", "count"].contains(&key.as_str())) {
            return None;
        }
        let screen = object.get("screen")?.as_str()?;
        if !SCREEN_NAMES.contains(&screen) {
            return None;
        }
        let build = safe_label(object.get("build")?.as_str()?)?;
        let count = object.get("count")?.as_u64()?;
        if count == 0 || count > 1_000_000 {
            return None;
        }
        Some(Dropped {
            screen: screen.into(),
            build,
            count,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRecord {
    pub started: bool,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub ms: f64,
}

impl From<SendDiag> for SendRecord {
    fn from(diag: SendDiag) -> SendRecord {
        SendRecord {
            started: diag.started,
            status: diag.status,
            error: diag.error,
            ms: diag.ms,
        }
    }
}

impl SendRecord {
    pub(super) fn to_json(&self) -> Json {
        json!({ "started": self.started, "status": self.status, "error": self.error, "ms": self.ms.round() as u64 })
    }

    pub(super) fn from_json(value: &Json) -> Option<SendRecord> {
        let object = value.as_object()?;
        if object.keys().any(|key| !["started", "status", "error", "ms"].contains(&key.as_str())) {
            return None;
        }
        let started = object.get("started")?.as_bool()?;
        let status = match object.get("status")? {
            Json::Null => None,
            Json::Number(status) => {
                let status = status.as_u64()?;
                if !(100..=599).contains(&status) {
                    return None;
                }
                Some(status as u16)
            }
            _ => return None,
        };
        let error = match object.get("error")? {
            Json::Null => None,
            Json::String(error) if valid_send_error(error) => Some(error.clone()),
            _ => return None,
        };
        let ms = object.get("ms")?.as_f64()?;
        if !ms.is_finite() || !(0.0..=3_600_000.0).contains(&ms) {
            return None;
        }
        Some(SendRecord { started, status, error, ms })
    }
}

fn valid_send_error(error: &str) -> bool {
    !error.is_empty() && error.len() <= 24 && error.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

pub fn parse_runs(value: &Json) -> Option<Vec<Run>> {
    let object = value.as_object()?;
    if object.keys().any(|key| key != "runs" && key != "drops" && key != "sends") {
        return None;
    }
    let runs = object.get("runs")?.as_array()?;
    Some(runs.iter().filter_map(Run::from_json).collect())
}

pub fn parse_drops(value: &Json) -> Option<Vec<Dropped>> {
    let object = value.as_object()?;
    let drops = object.get("drops")?.as_array()?;
    Some(drops.iter().filter_map(Dropped::from_json).collect())
}

pub fn parse_sends(value: &Json) -> Option<Vec<SendRecord>> {
    let sends = value.get("sends")?.as_array()?;
    Some(sends.iter().filter_map(SendRecord::from_json).collect())
}

fn safe_label(value: &str) -> Option<String> {
    if value.len() <= 32 && value.chars().all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c)) {
        Some(value.into())
    } else {
        None
    }
}
