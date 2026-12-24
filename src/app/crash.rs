#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;

use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

use super::flow::{Flow, Got, Need, Next, Reply};
use super::runtime::Start;
use super::App;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::redact_secrets;
use crate::shared::infra::language::app_text;
use crate::shared::utils::constants::DAY_MS;
#[cfg(not(target_arch = "wasm32"))]
use crate::shared::utils::time::iso_string;
use crate::shared::utils::time::Zone;

pub const DIR: &str = "app:/data/crash";
pub const FILE: &str = "app:/data/crash/pending.json";
pub const RETRY_FILE: &str = "app:/data/crash/retry.json";
pub const BLOCKED_FILE: &str = "app:/data/crash/blocked.json";
pub const SOURCES: [&str; 4] = ["crashReport", "sendCrashReport", "dismissCrashReport", "debugCrash"];
pub const MAX_AGE_MS: f64 = 7.0 * DAY_MS;

const MAX_LABEL: usize = 32;
const MAX_OS: usize = 64;
const MAX_MESSAGE: usize = 2000;
const MAX_STACK_BYTES: usize = 65536;
const MAX_CRUMBS: usize = 50;
const MAX_CRUMB_CHARS: usize = 500;
const STACK_PREVIEW: usize = 600;
const RETRY_NOTICE: &str = "crash.retryNotice";
const BLOCKED_NOTICE: &str = "crash.blocked";
const FAILED_NOTICE: &str = "crash.failed";
const REPORT_KEYS: [&str; 8] = ["appVersion", "build", "platform", "osVersion", "message", "stack", "breadcrumbs", "occurredAt"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Sending,
    Sent,
    Retry,
    Unavailable,
    Failed,
    Invalid,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Sending => "sending",
            Phase::Sent => "sent",
            Phase::Retry => "retry",
            Phase::Unavailable => "unavailable",
            Phase::Failed => "failed",
            Phase::Invalid => "invalid",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrashReport {
    pub app_version: String,
    pub build: String,
    pub platform: String,
    pub os_version: String,
    pub message: String,
    pub stack: String,
    pub breadcrumbs: Vec<String>,
    pub occurred_at: String,
}

impl CrashReport {
    #[cfg(not(target_arch = "wasm32"))]
    fn to_json(&self) -> Json {
        json!({
            "appVersion": self.app_version,
            "build": self.build,
            "platform": self.platform,
            "osVersion": self.os_version,
            "message": self.message,
            "stack": self.stack,
            "breadcrumbs": self.breadcrumbs,
            "occurredAt": self.occurred_at,
        })
    }

    fn from_json(value: &Json) -> Option<CrashReport> {
        let object = value.as_object()?;
        if object.keys().any(|key| !REPORT_KEYS.contains(&key.as_str())) {
            return None;
        }
        let app_version = label(object.get("appVersion")?.as_str()?, MAX_LABEL)?;
        let build = label(object.get("build")?.as_str()?, MAX_LABEL)?;
        let platform = match object.get("platform")?.as_str()? {
            "ios" => "ios".to_string(),
            "android" => "android".to_string(),
            _ => return None,
        };
        let os_version = label(object.get("osVersion")?.as_str()?, MAX_OS)?;
        let message = object.get("message")?.as_str()?;
        if message.is_empty() {
            return None;
        }
        let stack = truncate_bytes(object.get("stack").and_then(Json::as_str).unwrap_or_default(), MAX_STACK_BYTES);
        let breadcrumbs = object
            .get("breadcrumbs")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .take(MAX_CRUMBS)
                    .map(|item| truncate_chars(item, MAX_CRUMB_CHARS))
                    .collect()
            })
            .unwrap_or_default();
        let occurred_at = object.get("occurredAt")?.as_str()?;
        Zone::new(0).parse(occurred_at)?;
        Some(CrashReport {
            app_version,
            build,
            platform,
            os_version,
            message: truncate_chars(message, MAX_MESSAGE),
            stack,
            breadcrumbs,
            occurred_at: occurred_at.into(),
        })
    }

    fn body(&self) -> Json {
        json!({
            "appVersion": truncate_chars(&self.app_version, MAX_LABEL),
            "build": truncate_chars(&self.build, MAX_LABEL),
            "platform": self.platform,
            "osVersion": truncate_chars(&self.os_version, MAX_OS),
            "message": truncate_chars(&scrub(&self.message), MAX_MESSAGE),
            "stack": truncate_bytes(&scrub(&self.stack), MAX_STACK_BYTES),
            "breadcrumbs": self
                .breadcrumbs
                .iter()
                .take(MAX_CRUMBS)
                .map(|crumb| truncate_chars(&scrub(crumb), MAX_CRUMB_CHARS))
                .collect::<Vec<_>>(),
            "occurredAt": self.occurred_at,
        })
    }
}

#[derive(Debug, Default)]
pub struct Crash {
    pub report: Option<CrashReport>,
    pub retry_at: f64,
    pub blocked: bool,
    pub phase: Phase,
    pub notice: String,
}

impl Crash {
    pub fn clear(&mut self) {
        *self = Crash::default();
    }
}

pub fn view(crash: &Crash, now: f64) -> shapes::CrashReport {
    let report = crash.report.as_ref();
    let pending = report.is_some();
    let can_prompt = pending && now >= crash.retry_at && crash.phase != Phase::Sent;
    let can_send = can_prompt && !crash.blocked && !matches!(crash.phase, Phase::Sending | Phase::Sent);
    shapes::CrashReport {
        pending,
        can_prompt,
        can_send,
        app_version: report.map(|report| report.app_version.clone()).unwrap_or_default(),
        build: report.map(|report| report.build.clone()).unwrap_or_default(),
        platform: report.map(|report| report.platform.clone()).unwrap_or_default(),
        os_version: report.map(|report| report.os_version.clone()).unwrap_or_default(),
        message: report.map(|report| report.message.clone()).unwrap_or_default(),
        stack_preview: report.map(|report| truncate_chars(&report.stack, STACK_PREVIEW)).unwrap_or_default(),
        diagnostics: report.map(|report| report.breadcrumbs.join("\n")).unwrap_or_default(),
        phase: crash.phase.as_str().into(),
        notice: crash.notice.clone(),
    }
}

pub fn start(_app: &mut App, _store: &mut Store, source: &str, _args: &[Value]) -> Option<Result<Start, DataError>> {
    let flow: Box<dyn Flow> = match source {
        "crashReport" => Box::new(ReadCrash::default()),
        "sendCrashReport" => Box::new(SendCrash::default()),
        "dismissCrashReport" => Box::new(DismissCrash),
        "debugCrash" => {
            #[cfg(debug_assertions)]
            {
                force_panic()
            }
            #[cfg(not(debug_assertions))]
            {
                return Some(Err(DataError::UnknownSource(source.into())));
            }
        }
        _ => return None,
    };
    Some(Ok(Start::Flow(flow)))
}

pub fn clear() -> Need {
    Need::Storage("fs.rm", json!({ "path": DIR }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ReadStage {
    #[default]
    Report,
    Retry,
    Blocked,
    BlockedFile,
    Remove,
    Done,
}

#[derive(Debug, Default)]
struct ReadCrash {
    stage: ReadStage,
}

impl Flow for ReadCrash {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match self.stage {
            ReadStage::Report => match got {
                Got::Start => {
                    self.stage = ReadStage::Retry;
                    Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
                }
                _ => done(app, now),
            },
            ReadStage::Retry => {
                let stored = storage_json(&got);
                match stored.as_ref().and_then(CrashReport::from_json) {
                    Some(report) if !expired(&report, now) => {
                        app.crash.report = Some(report);
                        self.stage = ReadStage::Blocked;
                        Next::Need(Need::Storage("fs.readFile", json!({ "path": RETRY_FILE })))
                    }
                    Some(_) => {
                        app.crash.clear();
                        self.stage = ReadStage::Remove;
                        Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
                    }
                    None => {
                        let corrupt = matches!(got, Got::Storage(Ok(_)));
                        app.crash.clear();
                        if corrupt {
                            self.stage = ReadStage::Remove;
                            Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
                        } else {
                            self.stage = ReadStage::Done;
                            done(app, now)
                        }
                    }
                }
            }
            ReadStage::Blocked => {
                app.crash.retry_at = storage_json(&got)
                    .and_then(|value| value.get("retryAt")?.as_f64())
                    .filter(|at| at.is_finite() && *at >= 0.0)
                    .unwrap_or(0.0);
                self.stage = ReadStage::BlockedFile;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": BLOCKED_FILE })))
            }
            ReadStage::BlockedFile => {
                app.crash.blocked = matches!(got, Got::Storage(Ok(_)));
                self.stage = ReadStage::Done;
                done(app, now)
            }
            ReadStage::Remove => {
                self.stage = ReadStage::Done;
                done(app, now)
            }
            ReadStage::Done => done(app, now),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SendStage {
    #[default]
    Read,
    Retry,
    Blocked,
    Post,
    Delete,
    WriteRetry,
    WriteBlocked,
    Done,
}

#[derive(Debug, Default)]
struct SendCrash {
    stage: SendStage,
}

impl Flow for SendCrash {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match self.stage {
            SendStage::Read => match got {
                Got::Start => {
                    self.stage = SendStage::Retry;
                    Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
                }
                _ => done(app, now),
            },
            SendStage::Retry => {
                let report = storage_json(&got).as_ref().and_then(CrashReport::from_json);
                match report {
                    Some(report) if !expired(&report, now) => {
                        app.crash.report = Some(report);
                        self.stage = SendStage::Blocked;
                        Next::Need(Need::Storage("fs.readFile", json!({ "path": RETRY_FILE })))
                    }
                    _ => {
                        app.crash.clear();
                        self.stage = SendStage::Done;
                        done(app, now)
                    }
                }
            }
            SendStage::Blocked => {
                app.crash.retry_at = storage_json(&got)
                    .and_then(|value| value.get("retryAt")?.as_f64())
                    .filter(|at| at.is_finite() && *at >= 0.0)
                    .unwrap_or(0.0);
                self.stage = SendStage::Post;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": BLOCKED_FILE })))
            }
            SendStage::Post => {
                app.crash.blocked = matches!(got, Got::Storage(Ok(_)));
                if app.crash.blocked {
                    app.crash.phase = Phase::Unavailable;
                    let notice = app_text(app, BLOCKED_NOTICE, &[]);
                    app.crash.notice = notice;
                    self.stage = SendStage::Done;
                    return done(app, now);
                }
                if now < app.crash.retry_at {
                    app.crash.phase = Phase::Retry;
                    let notice = app_text(app, RETRY_NOTICE, &[]);
                    app.crash.notice = notice;
                    self.stage = SendStage::Done;
                    return done(app, now);
                }
                let body = app.crash.report.as_ref().map(CrashReport::body).unwrap_or_default();
                app.crash.phase = Phase::Sending;
                self.stage = SendStage::Delete;
                Next::Need(Need::Api(
                    crate::shared::infra::http::Method::Post,
                    "me/crash-reports".to_string(),
                    crate::shared::infra::http::Options {
                        body: Some(body),
                        ..Default::default()
                    },
                ))
            }
            SendStage::Delete => match got {
                Got::Api(Ok(_)) => {
                    app.crash.report = None;
                    app.crash.phase = Phase::Sent;
                    app.crash.notice.clear();
                    self.stage = SendStage::WriteRetry;
                    Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
                }
                Got::Api(Err(failure)) if failure.status == 429 => {
                    let secs = failure
                        .details
                        .as_ref()
                        .and_then(|details| details.get("retryAfterSec"))
                        .and_then(Json::as_u64)
                        .unwrap_or(60)
                        .min(7 * 24 * 60 * 60);
                    let retry_at = now + secs as f64 * 1000.0;
                    app.crash.retry_at = retry_at;
                    app.crash.phase = Phase::Retry;
                    let notice = app_text(app, RETRY_NOTICE, &[]);
                    app.crash.notice = notice;
                    self.stage = SendStage::WriteRetry;
                    Next::Need(Need::Storage(
                        "fs.atomicWriteFile",
                        json!({ "path": RETRY_FILE, "text": json!({ "retryAt": retry_at }).to_string() }),
                    ))
                }
                Got::Api(Err(failure)) if failure.status == 400 => {
                    app.crash.report = None;
                    app.crash.phase = Phase::Invalid;
                    app.crash.notice.clear();
                    self.stage = SendStage::WriteRetry;
                    Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
                }
                Got::Api(Err(failure)) if failure.status == 404 || failure.status == 501 => {
                    app.crash.blocked = true;
                    app.crash.phase = Phase::Unavailable;
                    let notice = app_text(app, BLOCKED_NOTICE, &[]);
                    app.crash.notice = notice;
                    self.stage = SendStage::WriteBlocked;
                    Next::Need(Need::Storage(
                        "fs.atomicWriteFile",
                        json!({ "path": BLOCKED_FILE, "text": json!({ "blockedAt": now }).to_string() }),
                    ))
                }
                Got::Api(Err(_)) => {
                    app.crash.phase = Phase::Failed;
                    let notice = app_text(app, FAILED_NOTICE, &[]);
                    app.crash.notice = notice;
                    self.stage = SendStage::Done;
                    done(app, now)
                }
                _ => {
                    self.stage = SendStage::Done;
                    done(app, now)
                }
            },
            SendStage::WriteRetry | SendStage::WriteBlocked => {
                self.stage = SendStage::Done;
                done(app, now)
            }
            SendStage::Done => done(app, now),
        }
    }
}

struct DismissCrash;

impl Flow for DismissCrash {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match got {
            Got::Start => {
                app.crash.clear();
                Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
            }
            _ => done(app, now),
        }
    }
}

fn done(app: &App, now: f64) -> Next {
    Next::Done(Reply::Answer(Ok(view(&app.crash, now).to_value())))
}

fn storage_json(got: &Got) -> Option<Json> {
    let value = match got {
        Got::Storage(Ok(value)) => value,
        _ => return None,
    };
    let bytes = exact_runner::agent::unbase64(value.get("base64")?.as_str()?)?;
    serde_json::from_slice(&bytes).ok()
}

fn occurred_ms(report: &CrashReport) -> Option<f64> {
    Zone::new(0).parse(&report.occurred_at).map(|local| local.ms)
}

fn expired(report: &CrashReport, now: f64) -> bool {
    match occurred_ms(report) {
        Some(at) => now - at > MAX_AGE_MS,
        None => true,
    }
}

fn label(value: &str, max: usize) -> Option<String> {
    let label = truncate_chars(value, max);
    (!label.is_empty()).then_some(label)
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn truncate_bytes(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.into();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].into()
}

fn is_email_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn redact_emails(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let mut start = i;
            while start > 0 && is_email_byte(bytes[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < bytes.len() && is_email_byte(bytes[end]) {
                end += 1;
            }
            if start < i && end > i + 1 && text[start..end].contains('.') {
                out.truncate(out.len() - (i - start));
                out.push_str("[redacted]");
                i = end;
                continue;
            }
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn uuid_at(bytes: &[u8], at: usize) -> bool {
    if at + 36 > bytes.len() {
        return false;
    }
    bytes[at..at + 36].iter().enumerate().all(|(offset, byte)| {
        if matches!(offset, 8 | 13 | 18 | 23) {
            *byte == b'-'
        } else {
            byte.is_ascii_hexdigit()
        }
    })
}

fn redact_uuids(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
        if boundary && uuid_at(bytes, i) {
            out.push_str("[redacted]");
            i += 36;
            continue;
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn phone_end(bytes: &[u8], at: usize) -> Option<usize> {
    let mut i = at;
    let mut digits = 0;
    let mut separators = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'0'..=b'9' => {
                digits += 1;
                i += 1;
            }
            b'+' if i == at => i += 1,
            b' ' | b'-' | b'.' | b'(' | b')' => {
                separators += 1;
                i += 1;
            }
            _ => break,
        }
    }
    let starts_like_phone = matches!(bytes[at], b'0' | b'+');
    (digits >= 9 && digits <= 15 && (separators > 0 || starts_like_phone)).then_some(i)
}

fn redact_phones(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if boundary && matches!(bytes[i], b'0' | b'+') {
            if let Some(end) = phone_end(bytes, i) {
                out.push_str("[redacted]");
                i = end;
                continue;
            }
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

const SECRET_KEYS: [&str; 10] = [
    "accountId",
    "account_id",
    "userId",
    "user_id",
    "token",
    "accessToken",
    "refreshToken",
    "authorization",
    "phone",
    "email",
];

fn redact_assignments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let mut found = None;
        for key in SECRET_KEYS {
            let Some(candidate) = text.get(i..i + key.len()) else {
                continue;
            };
            if !candidate.eq_ignore_ascii_case(key) {
                continue;
            }
            let boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if !boundary {
                continue;
            }
            let mut at = i + key.len();
            while at < bytes.len() && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            if at >= bytes.len() || !matches!(bytes[at], b'=' | b':') {
                continue;
            }
            at += 1;
            while at < bytes.len() && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            let value_start = at;
            let spaced = key.eq_ignore_ascii_case("authorization")
                || key.eq_ignore_ascii_case("token")
                || key.eq_ignore_ascii_case("accessToken")
                || key.eq_ignore_ascii_case("refreshToken");
            while at < bytes.len() && !matches!(bytes[at], b'\n' | b',' | b';' | b'}' | b']') {
                if !spaced && bytes[at].is_ascii_whitespace() {
                    break;
                }
                at += 1;
            }
            if at > value_start {
                found = Some((value_start, at));
                break;
            }
        }
        if let Some((value_start, end)) = found {
            out.push_str(&text[i..value_start]);
            out.push_str("[redacted]");
            i = end;
            continue;
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scrub(text: &str) -> String {
    redact_assignments(&redact_phones(&redact_uuids(&redact_emails(&redact_secrets(text)))))
}

struct Context {
    data_dir: Option<PathBuf>,
    app_version: String,
    build: String,
}

impl Context {
    const fn new() -> Context {
        Context {
            data_dir: None,
            app_version: String::new(),
            build: String::new(),
        }
    }
}

static CONTEXT: Mutex<Context> = Mutex::new(Context::new());
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub fn test_guard() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub fn use_test_context(dir: PathBuf, version: &str, build: &str) {
    if let Ok(mut context) = CONTEXT.lock() {
        context.data_dir = Some(dir);
        context.app_version = version.into();
        context.build = build.into();
    }
}

pub fn configure(data: PathBuf) {
    #[cfg(test)]
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(mut context) = CONTEXT.lock() {
        context.data_dir = Some(data);
    }
}

pub fn set_version(version: &str, build: &str) {
    #[cfg(test)]
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(mut context) = CONTEXT.lock() {
        context.app_version = version.into();
        context.build = build.into();
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn install() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write_pending(info)));
            previous(info);
        }));
    });
}

#[cfg(target_arch = "wasm32")]
pub fn install() {}

#[cfg(not(target_arch = "wasm32"))]
fn platform() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else {
        "ios"
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn os_version() -> String {
    let uname = rustix::system::uname();
    let release = uname.release().to_string_lossy();
    let text = if release.is_empty() {
        std::env::consts::OS.to_string()
    } else {
        format!("{} {}", std::env::consts::OS, release)
    };
    truncate_chars(&text, MAX_OS)
}

#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as f64)
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn panic_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).into()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "Rust panic".into()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn breadcrumbs(dir: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(dir.join("diagnostics").join("startup.json")) else {
        return vec![];
    };
    let Ok(value) = serde_json::from_slice::<Json>(&bytes) else {
        return vec![];
    };
    super::diagnostics::startup_diagnostics(&value)
        .lines()
        .take(MAX_CRUMBS)
        .map(|line| truncate_chars(&scrub(line), MAX_CRUMB_CHARS))
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_pending(info: &std::panic::PanicHookInfo<'_>) {
    let Ok(context) = CONTEXT.try_lock() else {
        return;
    };
    let Some(dir) = context.data_dir.clone() else {
        return;
    };
    let app_version = if context.app_version.is_empty() {
        crate::shared::utils::version::DEFAULT_APP_VERSION.to_string()
    } else {
        context.app_version.clone()
    };
    let build = if context.build.is_empty() { "0".to_string() } else { context.build.clone() };
    drop(context);
    let message = panic_message(info);
    let location = info.location().map(|location| format!("at {location}\n")).unwrap_or_default();
    let stack = format!("{location}{}", std::backtrace::Backtrace::force_capture());
    let report = CrashReport {
        app_version: truncate_chars(&app_version, MAX_LABEL),
        build: truncate_chars(&build, MAX_LABEL),
        platform: platform().into(),
        os_version: os_version(),
        message: truncate_chars(&scrub(&message), MAX_MESSAGE),
        stack: truncate_bytes(&scrub(&stack), MAX_STACK_BYTES),
        breadcrumbs: breadcrumbs(&dir),
        occurred_at: iso_string(now_ms()),
    };
    let path = dir.join("crash").join("pending.json");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, report.to_json().to_string());
}

#[cfg(debug_assertions)]
pub fn force_panic() -> ! {
    panic!("forced panic for crash report testing");
}

#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Response};
    use serde_json::json;

    use super::*;
    use crate::app::world::{signed_in, World, NOW};
    use crate::shared::testing::{offline, reply};

    fn report_json() -> Json {
        json!({
            "appVersion": "1.2.3",
            "build": "45",
            "platform": "ios",
            "osVersion": "ios 25.0",
            "message": "forced panic for testing",
            "stack": "stack line",
            "breadcrumbs": ["access 12ms network"],
            "occurredAt": iso_string(NOW),
        })
    }

    fn run_source(world: &mut World, source: &str) -> Reply {
        let start = crate::app::crash::start(&mut world.app, &mut world.store, source, &[])
            .expect("a crash source")
            .expect("a crash flow");
        match start {
            Start::Flow(flow) => {
                let id = world.spawn_boxed(flow);
                world.settle();
                world.done.remove(&id).expect("the crash flow finished")
            }
            Start::Now(value) => Reply::Answer(Ok(value)),
        }
    }

    fn view_of(reply: Reply) -> shapes::CrashReport {
        match reply {
            Reply::Answer(Ok(value)) => shapes::CrashReport::from_value(&value).expect("a crash view"),
            other => panic!("expected a crash answer, got {other:?}"),
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("push-bot-crash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_panic_hook_writes_a_pending_report_with_startup_breadcrumbs() {
        let _guard = test_guard();
        let dir = temp_dir("hook");
        std::fs::create_dir_all(dir.join("diagnostics")).unwrap();
        std::fs::write(
            dir.join("diagnostics/startup.json"),
            br#"{"runs":[{"startedAt":1,"appVersion":"1.2.3","build":"45","steps":[{"step":"access","ms":12,"code":"network"}]}]}"#,
        )
        .unwrap();
        use_test_context(dir.clone(), "1.2.3", "45");
        install();
        assert!(std::panic::catch_unwind(force_panic).is_err());
        let bytes = std::fs::read(dir.join("crash/pending.json")).expect("the panic hook wrote a report");
        let value: Json = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["appVersion"], "1.2.3");
        assert_eq!(value["build"], "45");
        assert_eq!(value["platform"], "ios");
        assert!(value["osVersion"].as_str().is_some_and(|os| !os.is_empty()));
        assert!(value["message"].as_str().unwrap().contains("forced panic"));
        assert!(value["stack"].as_str().unwrap().contains("crash"));
        let crumbs = value["breadcrumbs"].as_array().unwrap();
        assert!(crumbs.iter().any(|crumb| crumb.as_str().unwrap().contains("access 12ms network")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_debug_source_forces_a_panic_that_leaves_a_report() {
        let _guard = test_guard();
        let dir = temp_dir("debug-source");
        use_test_context(dir.clone(), "1.2.3", "45");
        install();
        let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
        let mut store = crate::shared::testing::store(&[]);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = crate::app::crash::start(&mut app, &mut store, "debugCrash", &[]);
        }));
        assert!(result.is_err());
        assert!(dir.join("crash/pending.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reading_a_pending_report_makes_no_network_request() {
        let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        let view = view_of(run_source(&mut world, "crashReport"));
        assert!(view.pending);
        assert!(view.can_prompt);
        assert!(view.can_send);
        assert_eq!(view.app_version, "1.2.3");
        assert_eq!(view.build, "45");
        assert!(view.diagnostics.contains("access 12ms network"));
        assert!(world.calls.is_empty(), "{:?}", world.paths());
    }

    #[test]
    fn sending_posts_the_limited_body_once_and_deletes_the_report_on_202() {
        let mut report = report_json();
        report["message"] = json!(format!(
            "accountId=u1 user@example.com 010-1234-5678 ExponentPushToken[secret] {}",
            "m".repeat(3000)
        ));
        report["stack"] = json!("s".repeat(70000));
        report["breadcrumbs"] = json!(vec!["b".repeat(600); 60]);
        let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
        world.stored.insert(FILE.into(), report.to_string().into_bytes());
        let view = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(view.phase, "sent");
        assert!(!world.stored.contains_key(FILE));
        assert_eq!(world.calls.len(), 1);
        let call = &world.calls[0];
        assert_eq!(call.method, "POST");
        assert_eq!(call.path, "/me/crash-reports");
        let body = &call.body;
        assert_eq!(body["appVersion"], "1.2.3");
        assert_eq!(body["build"], "45");
        assert_eq!(body["platform"], "ios");
        assert_eq!(body["occurredAt"], report["occurredAt"]);
        assert!(body["message"].as_str().unwrap().chars().count() <= 2000);
        assert!(body["stack"].as_str().unwrap().len() <= 65536);
        let crumbs = body["breadcrumbs"].as_array().unwrap();
        assert_eq!(crumbs.len(), 50);
        assert!(crumbs.iter().all(|crumb| crumb.as_str().unwrap().chars().count() <= 500));
        let text = body.to_string();
        for secret in ["accountId=u1", "user@example.com", "010-1234-5678", "ExponentPushToken"] {
            assert!(!text.contains(secret), "{secret} leaked into {text}");
        }
        assert!(text.contains("[redacted]"));
    }

    #[test]
    fn a_429_keeps_the_report_and_waits_for_retry_after_before_sending_again() {
        let mut world = World::new(&signed_in(), |_| {
            Some(Outcome::Response(Response {
                status: 429,
                headers: vec![("Retry-After".into(), "120".into())],
                body: json!({ "error": { "code": "RATE_LIMITED", "message": "slow" } }).to_string().into_bytes(),
            }))
        });
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        let view = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(view.phase, "retry");
        assert!(world.stored.contains_key(FILE));
        assert!(world.stored.contains_key(RETRY_FILE));
        assert_eq!(world.calls.len(), 1);
        let again = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(again.phase, "retry");
        assert_eq!(world.calls.len(), 1, "no request before Retry-After");
        world.now += 121_000.0;
        world.route = Box::new(|_| Some(reply(202, json!({ "data": { "accepted": true } }))));
        let sent = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(sent.phase, "sent");
        assert_eq!(world.calls.len(), 2);
        assert!(!world.stored.contains_key(FILE));
    }

    #[test]
    fn a_missing_endpoint_hides_send_and_keeps_the_file_until_it_is_seven_days_old() {
        let mut world = World::new(&signed_in(), |_| {
            Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "none" } })))
        });
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        let view = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(view.phase, "unavailable");
        assert!(!view.can_send);
        assert!(world.stored.contains_key(FILE));
        assert!(world.stored.contains_key(BLOCKED_FILE));
        let again = view_of(run_source(&mut world, "crashReport"));
        assert!(again.pending);
        assert!(!again.can_send);
        world.now += 8.0 * DAY_MS;
        let expired = view_of(run_source(&mut world, "crashReport"));
        assert!(!expired.pending);
        assert!(!world.stored.contains_key(FILE));
        assert!(!world.stored.contains_key(BLOCKED_FILE));
    }

    #[test]
    fn a_retry_file_alone_holds_the_send_until_its_time() {
        let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        world
            .stored
            .insert(RETRY_FILE.into(), json!({ "retryAt": NOW + 60_000.0 }).to_string().into_bytes());
        let view = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(view.phase, "retry");
        assert!(world.calls.is_empty(), "no request before Retry-After");
        assert!(world.stored.contains_key(FILE));
    }

    #[test]
    fn dismissing_deletes_the_pending_report() {
        let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        world.stored.insert(BLOCKED_FILE.into(), br#"{"blockedAt":1}"#.to_vec());
        let view = view_of(run_source(&mut world, "dismissCrashReport"));
        assert!(!view.pending);
        assert!(!world.stored.contains_key(FILE));
        assert!(!world.stored.contains_key(BLOCKED_FILE));
    }

    #[test]
    fn a_bad_report_is_deleted_without_retry() {
        let mut world = World::new(&signed_in(), |_| {
            Some(reply(400, json!({ "error": { "code": "VALIDATION_ERROR", "message": "bad" } })))
        });
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        let view = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(view.phase, "invalid");
        assert!(!world.stored.contains_key(FILE));
        assert_eq!(world.calls.len(), 1);
    }

    #[test]
    fn a_network_failure_keeps_the_report_and_allows_a_later_send() {
        let mut world = World::new(&signed_in(), |_| Some(offline("offline")));
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        let view = view_of(run_source(&mut world, "sendCrashReport"));
        assert_eq!(view.phase, "failed");
        assert!(view.can_send);
        assert!(world.stored.contains_key(FILE));
    }

    #[test]
    fn signing_out_deletes_the_pending_report() {
        let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
        world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
        world.stored.insert(RETRY_FILE.into(), br#"{"retryAt":1}"#.to_vec());
        world.app.crash.report = CrashReport::from_json(&report_json());
        assert_eq!(world.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
        assert!(!world.stored.contains_key(FILE));
        assert!(!world.stored.contains_key(RETRY_FILE));
        assert!(world.app.crash.report.is_none());
    }
}
