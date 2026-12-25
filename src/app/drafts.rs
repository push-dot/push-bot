use std::collections::BTreeMap;

use exact_runner::{Store, Value};
use serde_json::{json, Value as Json};

use super::flow::{Flow, Got, Need, Next, Reply};
use super::App;
use crate::shapes::{self, ContractValue};
use crate::shared::utils::resident_number::mask_resident_numbers;
use crate::shared::utils::text::encode_uri_component;

pub const DIR: &str = "app:/data/drafts";
pub const LAST_USER: &str = "app:/data/drafts/last-user.json";
pub const MAX_DRAFT_CHARS: usize = 20_000;

const MAX_DRAFTS: usize = 200;
const MAX_SESSION_ID: usize = 256;
const ALLOWED: [&str; 2] = ["userId", "drafts"];

#[derive(Debug, Clone, Default, PartialEq)]
struct DraftFile {
    user: String,
    drafts: BTreeMap<String, String>,
}

impl DraftFile {
    fn to_json(&self) -> Json {
        json!({ "userId": self.user, "drafts": self.drafts })
    }

    fn from_json(value: &Json, user: &str) -> Option<DraftFile> {
        let object = value.as_object()?;
        if object.keys().any(|key| !ALLOWED.contains(&key.as_str())) {
            return None;
        }
        if object.get("userId")?.as_str()? != user {
            return None;
        }
        let drafts = object.get("drafts")?.as_object()?;
        if drafts.len() > MAX_DRAFTS {
            return None;
        }
        let mut kept = BTreeMap::new();
        for (session, text) in drafts {
            if session.is_empty() || session.len() > MAX_SESSION_ID {
                return None;
            }
            kept.insert(session.clone(), truncate_chars(text.as_str()?, MAX_DRAFT_CHARS));
        }
        Some(DraftFile {
            user: user.into(),
            drafts: kept,
        })
    }
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn user_path(user: &str) -> String {
    format!("{DIR}/{}.json", encode_uri_component(user))
}

fn read_last_user() -> Need {
    Need::Storage("fs.readFile", json!({ "path": LAST_USER }))
}

fn read_user(user: &str) -> Need {
    Need::Storage("fs.readFile", json!({ "path": user_path(user) }))
}

fn write_user(user: &str, file: &DraftFile) -> Need {
    Need::Storage("fs.atomicWriteFile", json!({ "path": user_path(user), "text": file.to_json().to_string() }))
}

fn write_last_user(user: &str) -> Need {
    Need::Storage(
        "fs.atomicWriteFile",
        json!({ "path": LAST_USER, "text": json!({ "userId": user }).to_string() }),
    )
}

fn make_dir() -> Need {
    Need::Storage("fs.mkdir", json!({ "path": DIR }))
}

pub fn clear() -> Need {
    Need::Storage("fs.rm", json!({ "path": DIR }))
}

fn stored_json(got: &Got) -> Option<Json> {
    let value = match got {
        Got::Storage(Ok(value)) => value,
        _ => return None,
    };
    let bytes = exact_runner::agent::unbase64(value.get("base64")?.as_str()?)?;
    serde_json::from_slice(&bytes).ok()
}

fn stored_user(got: &Got) -> String {
    stored_json(got)
        .and_then(|value| value.get("userId")?.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn answer(value: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(value.to_value())))
}

fn draft_answer(text: String) -> Next {
    answer(shapes::CodeDraft { text })
}

fn done(ok: bool) -> Next {
    answer(shapes::Done { ok })
}

#[derive(Debug)]
enum ClaimAt {
    Marker,
    Cleared,
    Made,
    Done,
}

#[derive(Debug)]
pub struct Claim {
    pub user: String,
    at: ClaimAt,
}

impl Claim {
    pub fn new(user: &str) -> (Claim, Need) {
        let claim = Claim {
            user: user.into(),
            at: ClaimAt::Marker,
        };
        (claim, read_last_user())
    }

    pub fn step(&mut self, got: &Got) -> Option<Need> {
        match self.at {
            ClaimAt::Marker => {
                let last = stored_user(got);
                if last == self.user {
                    None
                } else if last.is_empty() {
                    self.at = ClaimAt::Made;
                    Some(make_dir())
                } else {
                    self.at = ClaimAt::Cleared;
                    Some(clear())
                }
            }
            ClaimAt::Cleared => {
                self.at = ClaimAt::Made;
                Some(make_dir())
            }
            ClaimAt::Made => {
                self.at = ClaimAt::Done;
                Some(write_last_user(&self.user))
            }
            ClaimAt::Done => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Start,
    LastUser,
    Clear,
    Read,
    MakeDir,
    Write,
    WriteMarker,
    Done,
}

pub struct ReadDraft {
    session: String,
    stage: Stage,
    user: String,
}

impl ReadDraft {
    pub fn new(session: &str) -> ReadDraft {
        ReadDraft {
            session: session.into(),
            stage: Stage::Start,
            user: String::new(),
        }
    }
}

impl Flow for ReadDraft {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match self.stage {
            Stage::Start => {
                self.stage = Stage::LastUser;
                Next::Need(read_last_user())
            }
            Stage::LastUser => {
                let last = stored_user(&got);
                if !app.user_id.is_empty() {
                    if !last.is_empty() && last != app.user_id {
                        self.user = app.user_id.clone();
                        self.stage = Stage::Clear;
                        return Next::Need(clear());
                    }
                    self.user = app.user_id.clone();
                } else {
                    self.user = last;
                    if self.user.is_empty() {
                        self.stage = Stage::Done;
                        return draft_answer(String::new());
                    }
                }
                self.stage = Stage::Read;
                Next::Need(read_user(&self.user))
            }
            Stage::Clear => {
                self.stage = Stage::Done;
                draft_answer(String::new())
            }
            Stage::Read => {
                let text = stored_json(&got)
                    .and_then(|value| DraftFile::from_json(&value, &self.user))
                    .and_then(|file| file.drafts.get(&self.session).cloned())
                    .unwrap_or_default();
                self.stage = Stage::Done;
                draft_answer(text)
            }
            Stage::Done => draft_answer(String::new()),
            _ => draft_answer(String::new()),
        }
    }
}

pub struct SaveDraft {
    session: String,
    text: String,
    stage: Stage,
    user: String,
    marker: bool,
    pending: Option<DraftFile>,
}

impl SaveDraft {
    pub fn new(session: &str, text: &str) -> SaveDraft {
        SaveDraft {
            session: session.into(),
            text: text.into(),
            stage: Stage::Start,
            user: String::new(),
            marker: false,
            pending: None,
        }
    }
}

impl Flow for SaveDraft {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match self.stage {
            Stage::Start => {
                if self.session.is_empty() || self.session.len() > MAX_SESSION_ID {
                    self.stage = Stage::Done;
                    return done(false);
                }
                self.stage = Stage::LastUser;
                Next::Need(read_last_user())
            }
            Stage::LastUser => {
                let last = stored_user(&got);
                if !app.user_id.is_empty() {
                    self.user = app.user_id.clone();
                    if !last.is_empty() && last != self.user {
                        self.marker = true;
                        self.stage = Stage::Clear;
                        return Next::Need(clear());
                    }
                    self.marker = last != self.user;
                } else {
                    if last.is_empty() {
                        self.stage = Stage::Done;
                        return done(false);
                    }
                    self.user = last;
                }
                self.stage = Stage::Read;
                Next::Need(read_user(&self.user))
            }
            Stage::Clear => {
                self.stage = Stage::Read;
                Next::Need(read_user(&self.user))
            }
            Stage::Read => {
                let mut file = stored_json(&got)
                    .and_then(|value| DraftFile::from_json(&value, &self.user))
                    .unwrap_or_else(|| DraftFile {
                        user: self.user.clone(),
                        drafts: BTreeMap::new(),
                    });
                let text = truncate_chars(&mask_resident_numbers(&self.text, now).text, MAX_DRAFT_CHARS);
                if text.is_empty() {
                    file.drafts.remove(&self.session);
                } else {
                    file.drafts.insert(self.session.clone(), text);
                }
                self.pending = Some(file);
                self.stage = Stage::MakeDir;
                Next::Need(make_dir())
            }
            Stage::MakeDir => {
                self.stage = Stage::Write;
                Next::Need(write_user(&self.user, self.pending.as_ref().expect("a draft file")))
            }
            Stage::Write => {
                if self.marker {
                    self.stage = Stage::WriteMarker;
                    Next::Need(write_last_user(&self.user))
                } else {
                    self.stage = Stage::Done;
                    done(true)
                }
            }
            Stage::WriteMarker | Stage::Done => {
                self.stage = Stage::Done;
                done(true)
            }
        }
    }
}

pub fn start(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    match source {
        "codeDraft" => Some(Box::new(ReadDraft::new(&text(0)))),
        "codeSaveDraft" => Some(Box::new(SaveDraft::new(&text(0), &text(1)))),
        "codeClearDraft" => Some(Box::new(SaveDraft::new(&text(0), ""))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::world::{signed_in, World};
    use crate::shared::testing::reply;

    fn run(world: &mut World, source: &str, args: &[Value]) -> Reply {
        let flow = start(source, args).expect("a draft source");
        let id = world.spawn_boxed(flow);
        world.settle();
        world.done.remove(&id).expect("the draft flow finished")
    }

    fn text_of(reply: Reply) -> String {
        match reply {
            Reply::Answer(Ok(value)) => shapes::CodeDraft::from_value(&value).expect("a draft").text,
            other => panic!("expected a draft answer, got {other:?}"),
        }
    }

    fn saved(reply: Reply) -> bool {
        match reply {
            Reply::Answer(Ok(value)) => shapes::Done::from_value(&value).expect("done").ok,
            other => panic!("expected a done answer, got {other:?}"),
        }
    }

    #[test]
    fn a_long_draft_round_trips_for_the_same_user_without_a_network_call() {
        let long = "가".repeat(MAX_DRAFT_CHARS + 500);
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.app.user_id = "u1".into();
        assert!(saved(run(&mut world, "codeSaveDraft", &[Value::str("s1"), Value::str(&long)])));
        assert!(world.calls.is_empty(), "{:?}", world.paths());
        let stored = world.stored.get("app:/data/drafts/u1.json").expect("the draft file");
        let file: Json = serde_json::from_slice(stored).unwrap();
        assert_eq!(file["userId"], "u1");
        assert_eq!(file["drafts"]["s1"].as_str().unwrap().chars().count(), MAX_DRAFT_CHARS);
        assert_eq!(text_of(run(&mut world, "codeDraft", &[Value::str("s1")])), "가".repeat(MAX_DRAFT_CHARS));
        assert!(world.calls.is_empty(), "{:?}", world.paths());
    }

    #[test]
    fn a_draft_is_restored_after_a_restart_and_cleared_by_session() {
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.app.user_id = "u1".into();
        assert!(saved(run(&mut world, "codeSaveDraft", &[Value::str("s1"), Value::str("긴 지시")])));
        let stored = world.stored.clone();
        let mut restarted = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        restarted.app.user_id = "u1".into();
        restarted.stored = stored;
        assert_eq!(text_of(run(&mut restarted, "codeDraft", &[Value::str("s1")])), "긴 지시");
        assert!(saved(run(&mut restarted, "codeClearDraft", &[Value::str("s1")])));
        assert_eq!(text_of(run(&mut restarted, "codeDraft", &[Value::str("s1")])), "");
        let file: Json = serde_json::from_slice(restarted.stored.get("app:/data/drafts/u1.json").unwrap()).unwrap();
        assert!(file["drafts"].get("s1").is_none());
    }

    #[test]
    fn drafts_are_kept_per_session() {
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.app.user_id = "u1".into();
        assert!(saved(run(&mut world, "codeSaveDraft", &[Value::str("s1"), Value::str("하나")])));
        assert!(saved(run(&mut world, "codeSaveDraft", &[Value::str("s2"), Value::str("둘")])));
        assert_eq!(text_of(run(&mut world, "codeDraft", &[Value::str("s1")])), "하나");
        assert_eq!(text_of(run(&mut world, "codeDraft", &[Value::str("s2")])), "둘");
        assert!(saved(run(&mut world, "codeClearDraft", &[Value::str("s1")])));
        assert_eq!(text_of(run(&mut world, "codeDraft", &[Value::str("s1")])), "");
        assert_eq!(text_of(run(&mut world, "codeDraft", &[Value::str("s2")])), "둘");
    }

    #[test]
    fn another_user_cannot_read_the_draft_and_the_old_file_is_removed() {
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.app.user_id = "u1".into();
        assert!(saved(run(&mut world, "codeSaveDraft", &[Value::str("s1"), Value::str("비밀")])));
        let stored = world.stored.clone();
        let mut other = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        other.app.user_id = "u2".into();
        other.stored = stored;
        assert_eq!(text_of(run(&mut other, "codeDraft", &[Value::str("s1")])), "");
        assert!(!other.stored.keys().any(|path| path.starts_with(DIR)), "{:?}", other.stored.keys());
    }

    #[test]
    fn signing_out_removes_every_draft() {
        let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
        world.app.user_id = "u1".into();
        assert!(saved(run(&mut world, "codeSaveDraft", &[Value::str("s1"), Value::str("긴 지시")])));
        assert_eq!(world.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
        assert!(!world.stored.keys().any(|path| path.starts_with(DIR)), "{:?}", world.stored.keys());
    }
}
