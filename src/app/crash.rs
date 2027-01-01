use super::flow::{Flow, Got, Need, Next, Reply};
use super::runtime::Start;
use super::App;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_text;
use crate::shared::utils::constants::DAY_MS;
use crate::shared::utils::time::iso_string;
use crate::shared::utils::time::Zone;
use allowed::{is_place, is_system_version, is_version};
use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};
use std::path::PathBuf;
use std::sync::Mutex;

mod allowed;
mod scrub;
use scrub::scrub;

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
mod tests;
