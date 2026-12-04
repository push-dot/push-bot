use exact_runner::Store;
use serde_json::{json, Value};

use super::constants::{KEPT_ON_REDEEM_FAILURE, PUSH_APP, SHARE_DIR, WAITING_REREAD_MS};
use super::push_devices::Release;
use super::Auth;
use crate::app::App;
use crate::domain::access::{access_of, needs_consent, needs_phone, Access, AccessKind};
use crate::domain::bot_access::{status_of, BotAccessStatus};
use crate::domain::consent::needs_terms;
use crate::domain::constants::LEGAL_VERSION;
use crate::domain::errors::ApiFailure;
use crate::domain::phone::{map_phone_auth_error, phone_failure_line, PhoneAuthFailure};
use crate::domain::routing::{link_destination, link_path, Destination};
use crate::domain::session::session_of;
use crate::infra::constants::INVITE_SECRET;
use crate::infra::flow::{api, data_of, Flow, Got, Need, Next, PhoneReply, Reply};
use crate::infra::http::Method;
use crate::infra::secret::{kept, Sessions};

#[derive(Debug, Default)]
pub struct Entry {
    sign_in: u64,
    admitted: bool,
    waiting_at: Option<f64>,
}

impl Entry {
    fn sync(&mut self, sessions: &Sessions) -> &mut Entry {
        if self.sign_in != sessions.sign_in() {
            *self = Entry {
                sign_in: sessions.sign_in(),
                ..Entry::default()
            };
        }
        self
    }
}

pub fn open_link(auth: &mut Auth, store: &mut Store, link: &str) -> Option<String> {
    let dest = link_destination(link)?;
    Some(match &dest {
        Destination::Invite { code } => {
            let _ = store.set(INVITE_SECRET, code);
            auth.entry.sync(&auth.sessions).waiting_at = None;
            "/".into()
        }
        _ => link_path(&dest, link),
    })
}

pub fn recheck(auth: &mut Auth) {
    auth.entry.sync(&auth.sessions).waiting_at = None;
}

fn phone_reply(failure: &ApiFailure) -> PhoneReply {
    let mapped = map_phone_auth_error(failure);
    PhoneReply {
        ok: false,
        kind: mapped.kind(),
        message: phone_failure_line(mapped).into(),
        retry_after_sec: if let PhoneAuthFailure::Cooldown(wait) = mapped { wait } else { 0.0 },
    }
}

fn ok_reply(retry_after_sec: f64) -> PhoneReply {
    PhoneReply {
        ok: true,
        kind: "ok",
        message: String::new(),
        retry_after_sec,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum AccessStep {
    Start,
    Consents,
    BotAccess,
    Redeem(Value),
    Apply(bool),
}

#[derive(Debug)]
pub struct AccessFlow(AccessStep);

impl Default for AccessFlow {
    fn default() -> AccessFlow {
        AccessFlow(AccessStep::Start)
    }
}

fn finish(auth: &mut Auth, now: f64, access: Access) -> Next {
    let entry = auth.entry.sync(&auth.sessions);
    entry.admitted = access.kind == AccessKind::Admitted;
    entry.waiting_at = (access.kind == AccessKind::Waiting && !access.invite_failed).then_some(now);
    Next::Done(Reply::Access(Ok(access)))
}

fn admitted(auth: &mut Auth, store: &mut Store, now: f64) -> Next {
    let _ = store.forget(INVITE_SECRET);
    finish(auth, now, access_of(BotAccessStatus::Admitted, false))
}

impl AccessFlow {
    fn line_up(&mut self, auth: &mut Auth, now: f64, latest: &Value, failed: bool) -> Next {
        match status_of(latest) {
            BotAccessStatus::None => {
                self.0 = AccessStep::Apply(failed);
                api(Method::Post, "me/bot-access", None)
            }
            status => finish(auth, now, access_of(status, failed)),
        }
    }
}

impl Flow for AccessFlow {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let auth = &mut app.auth;
        if self.0 == AccessStep::Start {
            let (Ok(session), Ok(_)) = (Sessions::read(store), store.read(INVITE_SECRET)) else {
                return Next::Need(Need::Retry);
            };
            let signed_in = session.is_some();
            let entry = auth.entry.sync(&auth.sessions);
            if !signed_in {
                return Next::Done(Reply::Access(Ok(needs_phone())));
            }
            if entry.admitted {
                return Next::Done(Reply::Access(Ok(access_of(BotAccessStatus::Admitted, false))));
            }
            if entry.waiting_at.is_some_and(|at| now - at < WAITING_REREAD_MS) {
                return Next::Done(Reply::Access(Ok(access_of(BotAccessStatus::Waitlisted, false))));
            }
            self.0 = AccessStep::Consents;
            return api(Method::Get, "me/consents", None);
        }
        let step = self.0.clone();
        let value = match (data_of(got), &step) {
            (Err(failure), AccessStep::Redeem(current)) => {
                if KEPT_ON_REDEEM_FAILURE.contains(&failure.kind.as_str()) {
                    return Next::Done(Reply::Access(Err(failure)));
                }
                let _ = store.forget(INVITE_SECRET);
                return self.line_up(auth, now, current, true);
            }
            (Err(failure), _) => return Next::Done(Reply::Access(Err(failure))),
            (Ok(value), _) => value.unwrap_or_default(),
        };
        match step {
            AccessStep::Consents if needs_terms(&value, LEGAL_VERSION) => Next::Done(Reply::Access(Ok(needs_consent()))),
            AccessStep::Consents => {
                self.0 = AccessStep::BotAccess;
                api(Method::Get, "me/bot-access", None)
            }
            AccessStep::BotAccess if status_of(&value) == BotAccessStatus::Admitted => admitted(auth, store, now),
            AccessStep::BotAccess => match kept(store, INVITE_SECRET) {
                Some(code) => {
                    self.0 = AccessStep::Redeem(value);
                    api(Method::Post, "me/bot-access/redeem", Some(json!({ "code": code })))
                }
                None => self.line_up(auth, now, &value, false),
            },
            AccessStep::Redeem(_) if status_of(&value) == BotAccessStatus::Admitted => admitted(auth, store, now),
            AccessStep::Redeem(_) => self.line_up(auth, now, &value, false),
            AccessStep::Apply(failed) => finish(auth, now, access_of(status_of(&value), failed)),
            AccessStep::Start => unreachable!(),
        }
    }
}

pub struct SendCode(pub String);

impl Flow for SendCode {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => api(Method::Post, "auth/phone/send", Some(json!({ "phone": self.0 }))),
            got => Next::Done(Reply::Phone(match data_of(got) {
                Ok(sent) => ok_reply(sent.and_then(|s| s.get("cooldownSeconds").and_then(Value::as_f64)).unwrap_or_default()),
                Err(failure) => phone_reply(&failure),
            })),
        }
    }
}

pub struct VerifyCode {
    pub phone: String,
    pub code: String,
}

impl Flow for VerifyCode {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let auth = &mut app.auth;
        if got == Got::Start {
            return api(Method::Post, "auth/phone/verify", Some(json!({ "phone": self.phone, "code": self.code })));
        }
        let saved = data_of(got)
            .and_then(|v| session_of(&v.unwrap_or_default(), now))
            .map(|session| auth.sessions.save(store, &session));
        Next::Done(Reply::Phone(match saved {
            Ok(_) => ok_reply(0.0),
            Err(failure) => phone_reply(&failure),
        }))
    }
}

pub struct AgreeTerms(pub bool);

impl Flow for AgreeTerms {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => api(
                Method::Put,
                "me/consents/terms",
                Some(json!({ "age14": true, "serviceTerms": true, "privacy": true, "marketing": self.0, "termsVersion": LEGAL_VERSION })),
            ),
            got => {
                let ok = data_of(got).is_ok();
                Next::Done(Reply::Agreed {
                    ok,
                    message: if ok {
                        String::new()
                    } else {
                        phone_failure_line(PhoneAuthFailure::Unknown).into()
                    },
                })
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct GrantReference(Option<Result<Option<Value>, ApiFailure>>);

impl Flow for GrantReference {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match (&self.0, got) {
            (None, Got::Start) => api(Method::Put, "me/consents", Some(json!({ "referenceData": true }))),
            (None, got) => match data_of(got) {
                Ok(consent) => {
                    self.0 = Some(Ok(consent));
                    api(Method::Patch, "me/settings", Some(json!({ "allowAiReadMyFiles": true })))
                }
                Err(failure) => Next::Done(Reply::Granted(Err(failure))),
            },
            (Some(consent), got) => Next::Done(Reply::Granted(data_of(got).and(consent.clone()))),
        }
    }
}

#[derive(Debug, Default)]
enum Clearing {
    #[default]
    Root,
    Folder(Vec<String>, String),
    Files(Vec<String>, String, Vec<String>),
    Dir(Vec<String>),
}

#[derive(Debug, Default)]
pub struct ClearShared(Clearing);

fn names(got: Got) -> Vec<String> {
    match got {
        Got::Storage(Ok(Value::Array(names))) => names.into_iter().rev().filter_map(|n| n.as_str().map(str::to_string)).collect(),
        _ => vec![],
    }
}

fn storage(op: &'static str, path: &str) -> Option<Need> {
    Some(Need::Storage(op, json!({ "path": path })))
}

impl ClearShared {
    fn folder(&mut self, mut folders: Vec<String>) -> Option<Need> {
        let dir = format!("{SHARE_DIR}/{}", folders.pop()?);
        let need = storage("fs.readdir", &dir);
        self.0 = Clearing::Folder(folders, dir);
        need
    }

    fn file(&mut self, folders: Vec<String>, dir: String, mut files: Vec<String>) -> Option<Need> {
        match files.pop() {
            Some(name) => {
                let need = storage("fs.rm", &format!("{dir}/{name}"));
                self.0 = Clearing::Files(folders, dir, files);
                need
            }
            None => {
                self.0 = Clearing::Dir(folders);
                storage("fs.rm", &dir)
            }
        }
    }

    pub fn step(&mut self, got: Got) -> Option<Need> {
        match (std::mem::take(&mut self.0), got) {
            (Clearing::Root, Got::Start) => storage("fs.readdir", SHARE_DIR),
            (Clearing::Root, got) => self.folder(names(got)),
            (Clearing::Folder(folders, dir), got) => self.file(folders, dir, names(got)),
            (Clearing::Files(folders, dir, files), _) => self.file(folders, dir, files),
            (Clearing::Dir(folders), _) => self.folder(folders),
        }
    }
}

fn forget(auth: &mut Auth, store: &mut Store) {
    auth.push.forget(store);
    let _ = store.forget(INVITE_SECRET);
    let _ = auth.sessions.clear(store);
}

#[derive(Debug, Default)]
enum SignOutStep {
    #[default]
    Start,
    Freezing,
    Releasing(Release),
    LoggingOut,
    Clearing(ClearShared),
}

#[derive(Debug, Default)]
pub struct SignOut(SignOutStep);

impl SignOut {
    fn clear(&mut self, auth: &mut Auth, store: &mut Store) -> Next {
        forget(auth, store);
        let mut clearing = ClearShared::default();
        let need = clearing.step(Got::Start);
        self.0 = SignOutStep::Clearing(clearing);
        need.map_or(Next::Done(Reply::SignedOut), Next::Need)
    }

    fn log_out(&mut self, auth: &mut Auth, store: &mut Store, push_token: Option<String>) -> Next {
        match Sessions::load(store) {
            Some(session) => {
                self.0 = SignOutStep::LoggingOut;
                let mut body = json!({ "refreshToken": session.refresh_token, "app": PUSH_APP });
                if let Some(token) = push_token {
                    body["pushToken"] = json!(token);
                }
                api(Method::Post, "auth/logout", Some(body))
            }
            None => self.clear(auth, store),
        }
    }
}

impl Flow for SignOut {
    fn cancel(&mut self, app: &mut App) {
        let auth = &mut app.auth;
        if matches!(self.0, SignOutStep::Freezing | SignOutStep::Releasing(_) | SignOutStep::LoggingOut) {
            auth.refresher.thaw(&auth.sessions);
        }
    }

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match (std::mem::take(&mut self.0), got) {
            (SignOutStep::Start, _) => {
                self.0 = SignOutStep::Freezing;
                Next::Need(Need::Freeze)
            }
            (SignOutStep::Freezing, _) => {
                let mut release = Release::default();
                let next = release.step(app, store, now, Got::Start);
                self.0 = SignOutStep::Releasing(release);
                next
            }
            (SignOutStep::Releasing(mut release), got) => match release.step(app, store, now, got) {
                Next::Done(Reply::Released(token)) => self.log_out(&mut app.auth, store, token),
                Next::Done(_) => self.log_out(&mut app.auth, store, None),
                need => {
                    self.0 = SignOutStep::Releasing(release);
                    need
                }
            },
            (SignOutStep::LoggingOut, _) => self.clear(&mut app.auth, store),
            (SignOutStep::Clearing(mut clearing), got) => match clearing.step(got) {
                Some(need) => {
                    self.0 = SignOutStep::Clearing(clearing);
                    Next::Need(need)
                }
                None => Next::Done(Reply::SignedOut),
            },
        }
    }
}

#[derive(Debug, Default)]
pub struct AccountDeleted(Option<ClearShared>);

impl Flow for AccountDeleted {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let auth = &mut app.auth;
        if self.0.is_none() {
            forget(auth, store);
        }
        let clearing = self.0.get_or_insert_with(ClearShared::default);
        clearing.step(got).map_or(Next::Done(Reply::SignedOut), Next::Need)
    }
}

#[cfg(test)]
mod tests;
