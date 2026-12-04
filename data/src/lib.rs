pub mod app;
pub mod auth;
pub mod bots;
pub mod contract;
pub mod domain;
pub mod infra;
pub mod terms;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

#[allow(dead_code, clippy::all)]
mod shapes {
    include!(concat!(env!("OUT_DIR"), "/shapes.rs"));
}

use exact_runner::{Answer, DataError, DataSource, Dispatch, InFlight, Outcome, Overlaid, Store, Target, Value, Write};

use crate::app::App;
use crate::infra::expo::Expo;
use crate::infra::http::{base_url, API_ORIGIN};
use crate::infra::runtime::Runtime;

#[cfg(not(push_bot_preview))]
pub const RUST_SOURCES: &[&str] = &["termsDocument"];
pub const PREVIEW_SOURCES: &[&str] = &[
    "termsDocument",
    "access",
    "sendCode",
    "verifyCode",
    "agreeTerms",
    "recheck",
    "signOut",
    "openLink",
    "pushRegister",
    "bots",
    "botSearch",
    "botNotifications",
    "patchBot",
    "markBotRead",
    "deleteBot",
    "botProfile",
    "botSchedules",
    "botLimitTitles",
    "newSearch",
    "createBot",
    "createBotConsented",
    "newBotOpened",
    "takeCreateOutcome",
    "revokeSite",
    "createSchedule",
    "setScheduleEnabled",
    "deleteSchedule",
    "readNotification",
    "readAllNotifications",
];
#[cfg(push_bot_preview)]
pub const RUST_SOURCES: &[&str] = PREVIEW_SOURCES;

pub struct PushBot(Runtime);

impl Default for PushBot {
    fn default() -> PushBot {
        let expo = Expo {
            project_id: env!("PUSH_BOT_EAS_PROJECT_ID").into(),
            development: env!("APNS_SANDBOX") == "1",
        };
        let mut drawn = 0u64;
        let keys = move |store: &Store| {
            drawn += 1;
            infra::http::request_key(store, drawn)
        };
        PushBot(Runtime::new(App::new(base_url(API_ORIGIN), keys, expo)))
    }
}

fn shape(source: &str, reply: infra::flow::Reply) -> Result<Value, DataError> {
    if bots::SOURCES.contains(&source) {
        bots::shape(reply)
    } else {
        auth::sources::shape(reply)
    }
}

fn untargeted(source: &str, args: &[Value]) -> Target {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    format!("{args:?}").hash(&mut hasher);
    Target::Sent(usize::MAX, hasher.finish())
}

impl DataSource for PushBot {
    fn grants(&self) -> &str {
        concat!(
            "net.fetch ",
            env!("PUSH_BOT_API_ORIGIN"),
            "\nnet.fetch https://exp.host\nsecret.keep session\nsecret.keep invite\nsecret.keep push-token\nfs.read app:/cache/share\nfs.write app:/cache/share"
        )
    }

    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        match source {
            "termsDocument" => Ok(terms::terms_document(args)),
            _ => Err(DataError::UnknownSource(source.into())),
        }
    }

    fn answer(&mut self, store: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        self.answer_for(untargeted(source, args), store, source, args)
    }

    fn parse(&mut self, store: &mut Store, source: &str, args: &[Value], outcome: Outcome) -> Result<Answer, DataError> {
        self.parse_for(untargeted(source, args), store, source, args, outcome)
    }

    fn answer_for(&mut self, target: Target, store: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        let app = &mut self.0.app;
        match auth::sources::start(app, store, source, args).or_else(|| bots::start(app, store, source, args)) {
            Some(start) => self.0.start(target, store, source, start?, shape),
            None => self.query(source, args).map(Answer::Now),
        }
    }

    fn parse_for(&mut self, target: Target, store: &mut Store, _source: &str, _args: &[Value], outcome: Outcome) -> Result<Answer, DataError> {
        self.0.parse(target, store, outcome, shape)
    }

    fn overlay(&mut self, source: &str, args: &[Value], answer: &Value, writes: &[Write<'_>]) -> Result<Option<Overlaid>, DataError> {
        Ok(bots::overlay(source, args, answer, writes))
    }

    fn dispatch(&mut self, token: u64, _store: &Store) -> Dispatch {
        self.0.dispatch(token)
    }

    fn release(&mut self, store: &Store) -> Vec<(u64, Dispatch)> {
        self.0.released(store)
    }

    fn discard(&mut self, token: u64) {
        self.0.discard(token);
    }

    fn forgotten(&mut self, _store: &Store, in_flight: &[InFlight<'_>]) {
        self.0.forgotten(in_flight);
    }
}
