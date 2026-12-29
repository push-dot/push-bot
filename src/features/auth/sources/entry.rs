use exact_runner::Store;
use serde_json::{json, Value};

use super::admitted::{self, drop_unauthorized, terms_version_of};
use super::phone_code;
use super::push_devices::Release;
use super::seat;
use super::Auth;

use crate::app::diagnostics;
use crate::app::flow::{data_of, Flow, Got, Need, Next, PhoneReply, Reply};
use crate::app::App;
use crate::features::auth::api::*;
use crate::features::auth::constants::{KEPT_ON_REDEEM_FAILURE, PUSH_APP, SHARE_DIR, WAITING_REREAD_MS};
use crate::features::auth::needs_terms;
use crate::features::auth::{access_of, needs_consent, needs_contact, needs_phone, phone_verified, Access, AccessKind};
use crate::features::auth::{invite_code_of, link_destination, link_path, Destination};
use crate::features::auth::{phone_failure_line_in, PhoneAuthFailure};
use crate::features::auth::{status_of, BotAccessStatus};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::api::session::session_of;
use crate::shared::infra::constants::INVITE_SECRET;
use crate::shared::infra::secret::{kept, Sessions};
use crate::shared::utils::catalog::catalog_text;
pub use phone_code::SendCode;
pub(super) use phone_code::{ok_reply, phone_reply};

#[derive(Debug, Default)]
pub struct Entry {
    sign_in: u64,
    admitted: bool,
    waiting_at: Option<f64>,
    terms_valid: Option<bool>,
    terms_version: String,
    asked_behind_kept: bool,
}

impl Entry {
    pub fn agree_to(&mut self, version: &str) {
        self.terms_version = version.into();
    }

    pub fn agreed_version(&self) -> &str {
        &self.terms_version
    }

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

fn keep_invite(auth: &mut Auth, store: &mut Store, code: String) -> String {
    let _ = store.set(INVITE_SECRET, &code);
    auth.entry.sync(&auth.sessions).waiting_at = None;
    "/".into()
}

pub fn open_link(auth: &mut Auth, store: &mut Store, link: &str) -> Option<String> {
    let dest = link_destination(link)?;
    Some(match &dest {
        Destination::Invite { code } => keep_invite(auth, store, code.clone()),
        _ => link_path(&dest, link),
    })
}

pub fn enter_invite(auth: &mut Auth, store: &mut Store, text: &str) -> Option<String> {
    let code = invite_code_of(text)?;
    Some(keep_invite(auth, store, code))
}

pub fn recheck(auth: &mut Auth) {
    auth.entry.sync(&auth.sessions).waiting_at = None;
}

#[derive(Debug, Clone, PartialEq)]
enum AccessStep {
    Start,
    Private,
    Entry,
    Redeem(Value),
    Apply(bool),
    ClearCache(Access, bool),
}

#[derive(Debug)]
pub struct AccessFlow(AccessStep);

impl Default for AccessFlow {
    fn default() -> AccessFlow {
        AccessFlow(AccessStep::Start)
    }
}

fn finish(auth: &mut Auth, now: f64, mut access: Access) -> Next {
    let entry = auth.entry.sync(&auth.sessions);
    entry.admitted = access.kind == AccessKind::Admitted;
    entry.waiting_at = (access.kind == AccessKind::Waiting && !access.invite_failed).then_some(now);
    access.terms_version = entry.terms_version.clone();
    Next::Done(Reply::Access(Ok(access)))
}

fn admitted(auth: &mut Auth, store: &mut Store, now: f64) -> Next {
    if kept(store, INVITE_SECRET).is_some() {
        let _ = store.forget(INVITE_SECRET);
    }
    finish(auth, now, access_of(BotAccessStatus::Admitted, false))
}

impl AccessFlow {
    fn at_access(&mut self, auth: &mut Auth, store: &mut Store, now: f64, value: &Value) -> Next {
        if status_of(value) == BotAccessStatus::Admitted {
            return admitted(auth, store, now);
        }
        if !phone_verified(value) {
            return Next::Done(Reply::Access(Ok(needs_contact())));
        }
        match kept(store, INVITE_SECRET) {
            Some(code) => {
                self.0 = AccessStep::Redeem(value.clone());
                post_redeem(&code)
            }
            None => self.line_up(auth, now, value, false),
        }
    }

    fn line_up(&mut self, auth: &mut Auth, now: f64, latest: &Value, failed: bool) -> Next {
        match status_of(latest) {
            BotAccessStatus::None => {
                self.0 = AccessStep::Apply(failed);
                post_bot_access()
            }
            status => finish(auth, now, access_of(status, failed)),
        }
    }

    pub(super) fn ask(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let recalled = (self.0 == AccessStep::Start).then(|| admitted::recall(app, store)).flatten();
        let auth = &mut app.auth;
        if self.0 == AccessStep::Start {
            let sign_in = auth.sessions.sign_in();
            app.library.sync(sign_in);
            if crate::shared::infra::mock::enabled() {
                crate::shared::infra::mock::seed(&mut auth.sessions, store);
            }
            let (Ok(session), Ok(_)) = (Sessions::read(store), store.read(INVITE_SECRET)) else {
                return Next::Need(Need::Retry);
            };
            let signed_in = session.is_some();
            if !signed_in {
                if app.library.take_cache_clear() {
                    self.0 = AccessStep::ClearCache(needs_phone(), true);
                    return Next::Need(crate::app::cache::clear());
                }
                return Next::Done(Reply::Access(Ok(needs_phone())));
            }
            if auth.profile_default_pending && auth.held.is_none() {
                auth.profile_default_pending = false;
                self.0 = AccessStep::Private;
                return hide_new_profile();
            }
            auth.profile_default_pending = false;
            if auth.held.is_some() || auth.redeem_next.is_some() {
                return self.read_state(auth, store, now);
            }
            let entry = auth.entry.sync(&auth.sessions);
            let waiting_at = entry.waiting_at;
            if entry.admitted {
                return admitted(auth, store, now);
            }
            if waiting_at.is_some_and(|at| now - at < WAITING_REREAD_MS) {
                let mut access = access_of(BotAccessStatus::Waitlisted, false);
                access.terms_version = entry.terms_version.clone();
                return Next::Done(Reply::Access(Ok(access)));
            }
            if !entry.asked_behind_kept {
                if let Some(access) = recalled {
                    entry.asked_behind_kept = true;
                    return Next::Done(Reply::Access(Ok(access)));
                }
            }
            self.0 = AccessStep::Entry;
            return get_entry();
        }
        let step = self.0.clone();
        if let AccessStep::ClearCache(access, drafts_gone) = step {
            if drafts_gone {
                return Next::Done(Reply::Access(Ok(access)));
            }
            self.0 = AccessStep::ClearCache(access, true);
            return Next::Need(crate::app::drafts::clear());
        }
        if step == AccessStep::Private {
            return self.read_state(auth, store, now);
        }
        if step == AccessStep::Entry {
            let mut answers = entry_answers(got).into_iter();
            let mut terms_ok = false;
            match answers.next() {
                Some(Ok(value)) => {
                    let consents = value.unwrap_or_default();
                    let needed = needs_terms(&consents);
                    let entry = auth.entry.sync(&auth.sessions);
                    entry.terms_valid = Some(!needed);
                    entry.terms_version = terms_version_of(&consents);
                    terms_ok = !needed;
                }
                Some(Err(failure)) => {
                    if let Some(next) = drop_unauthorized(&mut app.user_id, store, &failure) {
                        self.0 = AccessStep::ClearCache(next, false);
                        return Next::Need(crate::app::cache::clear());
                    }
                    if failure.is_terms_required() {
                        let mut access = if auth.entry.admitted {
                            access_of(BotAccessStatus::Admitted, false)
                        } else {
                            needs_consent()
                        };
                        access.terms_version = auth.entry.terms_version.clone();
                        return Next::Done(Reply::Access(Ok(access)));
                    }
                    let entry = auth.entry.sync(&auth.sessions);
                    match entry.terms_valid {
                        Some(valid) => terms_ok = valid,
                        None => return Next::Done(Reply::Access(Err(failure))),
                    }
                }
                None => {}
            }
            let seat = answers.next();
            if !terms_ok {
                return match &seat {
                    Some(Ok(Some(value))) if status_of(value) != BotAccessStatus::Admitted && !phone_verified(value) => {
                        Next::Done(Reply::Access(Ok(needs_contact())))
                    }
                    _ => carry::ask_terms(auth, seat.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.as_ref())),
                };
            }
            let access = match seat {
                Some(Ok(value)) => value.unwrap_or_default(),
                Some(Err(failure)) => {
                    if let Some(next) = drop_unauthorized(&mut app.user_id, store, &failure) {
                        self.0 = AccessStep::ClearCache(next, false);
                        return Next::Need(crate::app::cache::clear());
                    }
                    if failure.is_terms_required() {
                        let mut access = if auth.entry.admitted {
                            access_of(BotAccessStatus::Admitted, false)
                        } else {
                            needs_consent()
                        };
                        access.terms_version = auth.entry.terms_version.clone();
                        return Next::Done(Reply::Access(Ok(access)));
                    }
                    return Next::Done(Reply::Access(Err(failure)));
                }
                None => Value::Null,
            };
            return self.at_access(auth, store, now, &access);
        }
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
            AccessStep::Redeem(_) if status_of(&value) == BotAccessStatus::Admitted => admitted(auth, store, now),
            AccessStep::Redeem(_) => self.line_up(auth, now, &value, false),
            AccessStep::Apply(failed) => finish(auth, now, access_of(status_of(&value), failed)),
            AccessStep::Start | AccessStep::Private | AccessStep::Entry | AccessStep::ClearCache(_, _) => unreachable!(),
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
            return post_phone_verify(&self.phone, &self.code);
        }
        let value = data_of(got).map(|v| v.unwrap_or_default());
        let body = value.as_ref().ok().cloned();
        if let Some(v) = &body {
            auth.profile_default_pending = v.get("created").and_then(Value::as_bool).unwrap_or(false);
            if let Some(id) = v.get("user").and_then(|u| u.get("id")).and_then(Value::as_str) {
                app.user_id = id.into();
            }
        }
        let saved = auth.save_sign_in(store, value, now);
        match (&body, matches!(saved, Ok(Ok(())))) {
            (Some(v), true) => seat::keep(auth, v),
            _ => auth.held = None,
        }
        Next::Done(Reply::Phone(match saved {
            Ok(_) => ok_reply(0.0),
            Err(failure) => phone_reply(&app.language, &failure),
        }))
    }
}

#[derive(Debug)]
pub struct AgreeTermsEarly(pub AgreeTerms);

impl Flow for AgreeTermsEarly {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) {
            return put_terms_early(&self.0.version, kept(store, INVITE_SECRET).is_none());
        }
        self.0.step(app, store, now, got)
    }
}

#[derive(Debug)]
pub struct AgreeTerms {
    pub marketing: bool,
    pub version: String,
    pub retried: bool,
    pub country: String,
}

fn refused_version(failure: &ApiFailure) -> bool {
    failure.status == 400
        && failure.code == "VALIDATION_ERROR"
        && failure.details.as_ref().and_then(|details| details.get("field")).and_then(Value::as_str) == Some("termsVersion")
}

impl Flow for AgreeTerms {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => put_terms(self.marketing, &self.version, kept(store, INVITE_SECRET).is_none(), &self.country),
            got => match data_of(got) {
                Ok(value) => {
                    seat::note_agreed(&mut app.auth, value.as_ref(), kept(store, INVITE_SECRET).is_some());
                    app.gate.clear_terms();
                    app.auth.entry.agree_to(&self.version);
                    Next::Done(Reply::Agreed {
                        ok: true,
                        message: String::new(),
                        retry: false,
                    })
                }
                Err(failure) if refused_version(&failure) && !self.retried => carry::retry_terms(app),
                Err(failure) if failure.code == "PHONE_REQUIRED" && !self.country.is_empty() => Next::Done(Reply::Agreed {
                    ok: false,
                    message: catalog_text(&app.language, "auth.country.needsPhone", &[]),
                    retry: false,
                }),
                Err(_) => Next::Done(Reply::Agreed {
                    ok: false,
                    message: phone_failure_line_in(&app.language, PhoneAuthFailure::Unknown),
                    retry: false,
                }),
            },
        }
    }
}

#[derive(Debug)]
pub struct AgreeGate {
    saved: bool,
    version: String,
}

impl AgreeGate {
    pub fn new(version: &str) -> AgreeGate {
        AgreeGate {
            saved: false,
            version: crate::shared::api::contract::read::known_notice(version).into(),
        }
    }
}

#[derive(Debug)]
pub struct AiNotice;

impl Flow for AiNotice {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            return get_consents();
        }
        match data_of(got) {
            Ok(value) => {
                let consents = value.unwrap_or(Value::Null);
                Next::Done(Reply::Answer(Ok(shapes::AiNotice {
                    version: crate::shared::api::contract::read::notice_version(&consents).into(),
                    offered: crate::shared::api::contract::read::update_offered(&consents),
                }
                .to_value())))
            }
            Err(failure) => Next::Done(Reply::Answer(Err(failure))),
        }
    }
}

impl Flow for AgreeGate {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let done = |ok: bool| Next::Done(Reply::Answer(Ok(shapes::Done { ok }.to_value())));
        if got == Got::Start {
            return put_consents(true, &self.version);
        }
        if data_of(got).is_err() {
            return done(false);
        }
        if !self.saved {
            self.saved = true;
            return allow_read_files();
        }
        app.gate.clear_consent();
        done(true)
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

fn forget(app: &mut App, store: &mut Store) {
    app.user_id.clear();
    app.startup.wipe();
    app.crash.clear();
    app.library.kept_home.clear();
    let auth = &mut app.auth;
    auth.push.forget(store);
    auth.profile_default_pending = false;
    auth.held = None;
    (auth.redeem_next, auth.seat_at_terms) = (None, None);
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
    ClearingCache,
    ClearingDiagnostics,
    ClearingCrash,
    ClearingDrafts,
}

#[derive(Debug, Default)]
pub struct SignOut(SignOutStep);

impl SignOut {
    fn clear(&mut self, app: &mut App, store: &mut Store) -> Next {
        forget(app, store);
        let mut clearing = ClearShared::default();
        let need = clearing.step(Got::Start);
        self.0 = SignOutStep::Clearing(clearing);
        need.map_or(Next::Done(Reply::SignedOut), Next::Need)
    }

    fn log_out(&mut self, app: &mut App, store: &mut Store, push_token: Option<String>) -> Next {
        match Sessions::load(store) {
            Some(session) => {
                self.0 = SignOutStep::LoggingOut;
                let mut body = json!({ "refreshToken": session.refresh_token, "app": PUSH_APP });
                if let Some(token) = push_token {
                    body["pushToken"] = json!(token);
                }
                post_logout(body)
            }
            None => self.clear(app, store),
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
                Next::Done(Reply::Released(token)) => self.log_out(app, store, token),
                Next::Done(_) => self.log_out(app, store, None),
                need => {
                    self.0 = SignOutStep::Releasing(release);
                    need
                }
            },
            (SignOutStep::LoggingOut, _) => self.clear(app, store),
            (SignOutStep::Clearing(mut clearing), got) => match clearing.step(got) {
                Some(need) => {
                    self.0 = SignOutStep::Clearing(clearing);
                    Next::Need(need)
                }
                None => {
                    self.0 = SignOutStep::ClearingCache;
                    Next::Need(crate::app::cache::clear())
                }
            },
            (SignOutStep::ClearingCache, _) => {
                self.0 = SignOutStep::ClearingDiagnostics;
                Next::Need(diagnostics::clear())
            }
            (SignOutStep::ClearingDiagnostics, _) => {
                self.0 = SignOutStep::ClearingCrash;
                Next::Need(crate::app::crash::clear())
            }
            (SignOutStep::ClearingCrash, _) => {
                self.0 = SignOutStep::ClearingDrafts;
                Next::Need(crate::app::drafts::clear())
            }
            (SignOutStep::ClearingDrafts, _) => Next::Done(Reply::SignedOut),
        }
    }
}

#[derive(Debug, Default)]
pub struct AccountDeleted {
    clearing: Option<ClearShared>,
    cache_cleared: bool,
    diagnostics_cleared: bool,
    crash_cleared: bool,
    drafts_cleared: bool,
}

impl Flow for AccountDeleted {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        if self.clearing.is_none() {
            forget(app, store);
        }
        let clearing = self.clearing.get_or_insert_with(ClearShared::default);
        if let Some(need) = clearing.step(got) {
            return Next::Need(need);
        }
        if !self.cache_cleared {
            self.cache_cleared = true;
            return Next::Need(crate::app::cache::clear());
        }
        if !self.diagnostics_cleared {
            self.diagnostics_cleared = true;
            return Next::Need(diagnostics::clear());
        }
        if !self.crash_cleared {
            self.crash_cleared = true;
            return Next::Need(crate::app::crash::clear());
        }
        if !self.drafts_cleared {
            self.drafts_cleared = true;
            return Next::Need(crate::app::drafts::clear());
        }
        Next::Done(Reply::SignedOut)
    }
}

mod carry;

#[cfg(test)]
mod tests;
