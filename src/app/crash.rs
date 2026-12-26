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
use crate::shared::utils::resident_number::mask_resident_numbers;
use crate::shared::utils::time::iso_string;
use crate::shared::utils::time::Zone;

mod allowed;
use allowed::{is_place, is_system_version, is_version};

pub const DIR: &str = "app:/data/crash";
pub const FILE: &str = "app:/data/crash/pending.json";
pub const RETRY_FILE: &str = "app:/data/crash/retry.json";
pub const BLOCKED_FILE: &str = "app:/data/crash/blocked.json";
pub const SOURCES: [&str; 4] = ["crashReport", "sendCrashReport", "dismissCrashReport", "debugCrash"];
pub const MAX_AGE_MS: f64 = 7.0 * DAY_MS;

const MAX_OS: usize = 64;
const UNKNOWN_PANIC: &str = "Rust panic";
const FORCED_PANIC: &str = "forced panic for crash report testing";
const PANIC_KINDS: [&str; 6] = [
    "index out of bounds",
    "is not a char boundary",
    "out of bounds of",
    "Result::unwrap()",
    "RefCell already",
    FORCED_PANIC,
];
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
    pub occurred_at: String,
}

impl CrashReport {
    fn to_json(&self) -> Json {
        json!({
            "appVersion": self.app_version,
            "build": self.build,
            "platform": self.platform,
            "osVersion": self.os_version,
            "message": self.message,
            "stack": self.stack,
            "breadcrumbs": [],
            "occurredAt": self.occurred_at,
        })
    }

    fn from_json(value: &Json) -> Option<CrashReport> {
        let object = value.as_object()?;
        if object.keys().any(|key| !REPORT_KEYS.contains(&key.as_str())) {
            return None;
        }
        let app_version = object.get("appVersion")?.as_str().filter(|text| is_version(text))?.to_string();
        let build = object.get("build")?.as_str().filter(|text| is_version(text))?.to_string();
        let platform = match object.get("platform")?.as_str()? {
            "ios" => "ios".to_string(),
            "android" => "android".to_string(),
            _ => return None,
        };
        let os_version = object.get("osVersion")?.as_str().filter(|text| is_system_version(text))?.to_string();
        let message = object.get("message")?.as_str()?;
        if message.is_empty() {
            return None;
        }
        let message = PANIC_KINDS.into_iter().find(|kind| *kind == message).unwrap_or(UNKNOWN_PANIC);
        let stack = object
            .get("stack")
            .and_then(Json::as_str)
            .and_then(|stack| stack.lines().next())
            .filter(|line| is_place(line))
            .unwrap_or_default();
        let occurred_at = Zone::new(0).parse(object.get("occurredAt")?.as_str()?)?.ms;
        Some(CrashReport {
            app_version,
            build,
            platform,
            os_version,
            message: message.into(),
            stack: stack.into(),
            occurred_at: iso_string(occurred_at),
        })
    }

    fn body(&self, now: f64) -> Json {
        json!({
            "appVersion": self.app_version,
            "build": self.build,
            "platform": self.platform,
            "osVersion": self.os_version,
            "message": scrub(&self.message, now),
            "stack": scrub(&self.stack, now),
            "breadcrumbs": [],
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
        stack_preview: report.map(|report| report.stack.clone()).unwrap_or_default(),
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
    Rewrite,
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
                        let clean = report.to_json();
                        app.crash.report = Some(report);
                        if stored.as_ref() == Some(&clean) {
                            self.stage = ReadStage::Blocked;
                            Next::Need(Need::Storage("fs.readFile", json!({ "path": RETRY_FILE })))
                        } else {
                            self.stage = ReadStage::Rewrite;
                            Next::Need(Need::Storage("fs.atomicWriteFile", json!({ "path": FILE, "text": clean.to_string() })))
                        }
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
            ReadStage::Rewrite => {
                if matches!(got, Got::Storage(Ok(_))) {
                    self.stage = ReadStage::Blocked;
                    Next::Need(Need::Storage("fs.readFile", json!({ "path": RETRY_FILE })))
                } else {
                    app.crash.clear();
                    self.stage = ReadStage::Remove;
                    Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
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
                let body = app.crash.report.as_ref().map(|report| report.body(now)).unwrap_or_default();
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

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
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

fn scrub(text: &str, now: f64) -> String {
    let redacted = redact_assignments(&redact_phones(&redact_uuids(&redact_emails(&redact_secrets(text)))));
    mask_resident_numbers(&redacted, now).text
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
            if cfg!(any(debug_assertions, test)) {
                previous(info);
            } else {
                eprintln!("{UNKNOWN_PANIC}");
            }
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
fn panic_message(info: &std::panic::PanicHookInfo<'_>) -> &'static str {
    let payload = info.payload();
    let text = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or_default();
    PANIC_KINDS.into_iter().find(|kind| text.contains(kind)).unwrap_or(UNKNOWN_PANIC)
}

#[cfg(not(target_arch = "wasm32"))]
fn source_file(file: &str) -> String {
    let root = file!().strip_suffix("app/crash.rs").unwrap_or_default();
    match file.strip_prefix(root) {
        Some(ours) if !ours.starts_with('/') => format!("src/{ours}"),
        _ => file.rsplit('/').next().unwrap_or_default().to_string(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn reported_system(full: &str) -> String {
    let Some((system, release)) = full.split_once(' ') else {
        return full.into();
    };
    let end = release.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(release.len());
    format!("{system} {}", &release[..end]).trim_end().to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_pending(info: &std::panic::PanicHookInfo<'_>) {
    let Ok(context) = CONTEXT.try_lock() else {
        return;
    };
    let Some(dir) = context.data_dir.clone() else {
        return;
    };
    let app_version = if is_version(&context.app_version) {
        context.app_version.clone()
    } else {
        crate::shared::utils::version::DEFAULT_APP_VERSION.to_string()
    };
    let build = if is_version(&context.build) { context.build.clone() } else { "0".to_string() };
    drop(context);
    let now = now_ms();
    let stack = info
        .location()
        .map(|location| format!("at {}:{}:{}", source_file(location.file()), location.line(), location.column()))
        .unwrap_or_default();
    let report = CrashReport {
        app_version,
        build,
        platform: platform().into(),
        os_version: reported_system(&os_version()),
        message: panic_message(info).into(),
        stack: scrub(&stack, now),
        occurred_at: iso_string(now),
    };
    let path = dir.join("crash").join("pending.json");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, report.to_json().to_string());
}

#[cfg(debug_assertions)]
pub fn force_panic() -> ! {
    panic!("{FORCED_PANIC}");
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
    fn the_panic_hook_writes_a_pending_report_without_breadcrumbs() {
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
        assert_eq!(value["message"], FORCED_PANIC);
        assert!(value["stack"].as_str().unwrap().starts_with("at src/app/crash.rs:"), "{value}");
        assert_eq!(value["breadcrumbs"], json!([]));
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
        assert_eq!(view.message, "Rust panic");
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
        assert_eq!(body["message"], "Rust panic");
        assert_eq!(body["stack"], "");
        assert_eq!(body["breadcrumbs"], json!([]));
        let text = body.to_string();
        for secret in ["accountId=u1", "user@example.com", "010-1234-5678", "ExponentPushToken"] {
            assert!(!text.contains(secret), "{secret} leaked into {text}");
        }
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

    fn report_from_hook(name: &str, fail: impl FnOnce()) -> (Json, Json) {
        let _guard = test_guard();
        let dir = temp_dir(name);
        use_test_context(dir.clone(), "1.2.3", "45");
        install();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(fail)).is_err());
        let bytes = std::fs::read(dir.join("crash/pending.json")).expect("the panic hook wrote a report");
        let _ = std::fs::remove_dir_all(&dir);
        let written: Json = serde_json::from_slice(&bytes).unwrap();
        (written, sent_body(bytes))
    }

    fn sent_body(report: Vec<u8>) -> Json {
        let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
        world.now = now_ms();
        world.stored.insert(FILE.into(), report);
        run_source(&mut world, "sendCrashReport");
        world.calls[0].body.clone()
    }

    #[test]
    fn a_string_slice_panic_is_reported_by_its_fixed_name() {
        let made_up = String::from("홍길동 가짜 이력서");
        let (written, body) = report_from_hook("slice", || {
            let _ = &made_up[..std::hint::black_box(1)];
        });
        for report in [written, body] {
            assert_eq!(report["message"], "is not a char boundary");
            assert!(!report.to_string().contains("홍길동"), "{report}");
        }
    }

    #[test]
    fn an_unwrap_panic_is_reported_by_its_fixed_name() {
        let (written, body) = report_from_hook("unwrap", || {
            Err::<(), _>(std::hint::black_box("made-up chat line")).unwrap();
        });
        for report in [written, body] {
            assert_eq!(report["message"], "Result::unwrap()");
            assert!(!report.to_string().contains("made-up chat line"), "{report}");
        }
    }

    #[test]
    fn another_formatted_panic_is_reported_as_a_rust_panic() {
        let (written, body) = report_from_hook("formatted", || {
            panic!("no row for {}", std::hint::black_box("홍길동"));
        });
        for report in [written, body] {
            assert_eq!(report["message"], "Rust panic");
            assert!(!report.to_string().contains("홍길동"), "{report}");
        }
    }

    #[test]
    fn a_panic_with_a_number_is_reported_as_a_rust_panic() {
        let (written, body) = report_from_hook("resident", || panic!("made-up row 900101-1234567"));
        for report in [written, body] {
            assert_eq!(report["message"], "Rust panic");
            assert!(!report.to_string().contains("1234567"), "{report}");
        }
    }

    #[test]
    fn a_stored_report_is_rebuilt_from_the_allowed_parts() {
        let mut stored = report_json();
        stored["message"] = json!("홍길동 made-up chat line 900101-1234567");
        stored["stack"] = json!("홍길동 made-up chat line 900101-1234567");
        stored["breadcrumbs"] = json!(["홍길동 made-up chat line 900101-1234567"]);
        let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
        world.stored.insert(FILE.into(), stored.to_string().into_bytes());
        let view = view_of(run_source(&mut world, "crashReport"));
        let kept = String::from_utf8(world.stored[FILE].clone()).unwrap();
        let shown = format!("{} {}", view.message, view.stack_preview);
        run_source(&mut world, "sendCrashReport");
        for text in [kept, shown, world.calls[0].body.to_string()] {
            for made_up in ["홍길동", "made-up chat line", "1234567"] {
                assert!(!text.contains(made_up), "{made_up} in {text}");
            }
        }
    }

    #[test]
    fn a_stored_report_keeps_only_a_place_in_the_allowed_form() {
        for (stack, kept) in [
            ("at src/app/crash.rs:3:5\n0: made-up frame", "at src/app/crash.rs:3:5"),
            ("at lib.rs:3:5", "at lib.rs:3:5"),
            ("at /Users/made-up/app.rs:3:5", ""),
            ("at src/app/crash.rs", ""),
        ] {
            let mut stored = report_json();
            stored["stack"] = json!(stack);
            assert_eq!(CrashReport::from_json(&stored).unwrap().stack, kept, "{stack}");
        }
    }

    #[test]
    fn a_stored_report_with_another_kind_of_version_is_deleted_unsent() {
        for (key, value) in [("appVersion", "made-up name"), ("build", "1 made-up"), ("osVersion", "made-up 1.0")] {
            let mut stored = report_json();
            stored[key] = json!(value);
            let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
            world.stored.insert(FILE.into(), stored.to_string().into_bytes());
            assert!(!view_of(run_source(&mut world, "crashReport")).pending, "{key}");
            assert!(!world.stored.contains_key(FILE), "{key}");
            assert!(world.calls.is_empty());
        }
    }

    #[test]
    fn the_second_guard_masks_a_resident_number() {
        assert_eq!(scrub("made-up 900101-1234567", 1_790_000_000_000.0), "made-up 900101-1******");
    }

    #[test]
    fn a_kernel_suffix_is_cut_from_the_system_version() {
        assert_eq!(reported_system("android 6.1.43-made-up"), "android 6.1.43");
        assert_eq!(reported_system("ios 25.0.0"), "ios 25.0.0");
        assert_eq!(source_file("/made-up/registry/src/serde-1.0/src/de.rs"), "de.rs");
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
