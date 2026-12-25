use std::collections::{BTreeMap, HashSet};

use exact_runner::Store;

use crate::app::drafts::Claim;
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::sent::{self, Kept};
use crate::app::steps::Steps;
use crate::app::App;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::Turn;
use crate::shared::utils::constants::DAY_MS;
use crate::shared::utils::text::same_message_text;

use super::owned::ChatFlow;

#[derive(Debug, Default)]
pub struct ChatKept {
    user: String,
    entries: BTreeMap<String, Kept>,
}

const KEEP_AS_ROW_MS: f64 = 29.0 * DAY_MS;
const DRAFT: &str = "draft";

fn route(bot: &str, key: &str) -> String {
    format!("chat:{bot}:{key}")
}

fn bot_of(route: &str) -> &str {
    route.strip_prefix("chat:").and_then(|rest| rest.rsplit_once(':')).map_or("", |(bot, _)| bot)
}

fn saved_draft(entries: &BTreeMap<String, Kept>, bot: &str) -> String {
    entries.get(&route(bot, DRAFT)).map(|kept| kept.text.clone()).unwrap_or_default()
}

fn desired(app: &mut App, now: f64) -> BTreeMap<String, Kept> {
    let chat = app.chat();
    let mut entries: BTreeMap<String, Kept> = chat
        .kept
        .entries
        .iter()
        .filter(|(route, _)| route.ends_with(":draft") || !chat.sessions.restored(bot_of(route)))
        .map(|(route, kept)| (route.clone(), kept.clone()))
        .collect();
    for (bot, session) in chat.sessions.each() {
        if session.own.is_none() && !session.returned.is_empty() {
            session.own = Some(saved_draft(&chat.kept.entries, bot));
        }
        let Some(own) = session.own.as_deref() else {
            continue;
        };
        let field: Vec<&str> = session
            .returned
            .iter()
            .map(|(_, text)| text.as_str())
            .chain([own])
            .filter(|text| !text.trim().is_empty())
            .collect();
        let route = route(bot, DRAFT);
        if field.is_empty() {
            entries.remove(&route);
        } else {
            let mut kept = Kept::message(now, &field.join("\n"), vec![]);
            kept.raw = None;
            kept.key = DRAFT.into();
            if let Some(same) = chat.kept.entries.get(&route).filter(|old| old.text == kept.text) {
                kept = same.clone();
            }
            entries.insert(route, kept);
        }
    }
    for (bot, key, mut kept) in chat.sessions.unconfirmed() {
        let route = route(&bot, &key);
        if let Some(first) = chat.kept.entries.get(&route) {
            kept.known = first.known.clone();
            kept.at = first.at;
            kept.files = first.files;
        }
        entries.insert(route, kept);
    }
    entries
}

pub fn restore(app: &mut App, bot: &str, turns: &[Turn], now: f64) {
    let user = app.user_id.clone();
    let chat = app.chat();
    if user.is_empty() || chat.kept.user != user || chat.sessions.restored(bot) {
        return;
    }
    let live: HashSet<String> = chat.sessions.of(bot).unconfirmed().into_iter().map(|(key, _)| key).collect();
    let mut entries: Vec<&Kept> = chat
        .kept
        .entries
        .iter()
        .filter(|(route, kept)| !route.ends_with(":draft") && bot_of(route) == bot && !live.contains(&kept.key))
        .map(|(_, kept)| kept)
        .collect();
    entries.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut held: HashSet<String> = HashSet::new();
    let mut rows = vec![];
    let mut back = vec![];
    for kept in entries {
        let turn = turns.iter().find(|turn| {
            !held.contains(&turn.id) && !kept.known.contains(&turn.id) && turn.user.as_ref().is_some_and(|user| same_message_text(&user.text, &kept.text))
        });
        if let Some(turn) = turn {
            held.insert(turn.id.clone());
        } else if kept.files || now - kept.at > KEEP_AS_ROW_MS {
            if !kept.text.trim().is_empty() {
                back.push(kept.text.clone());
            }
        } else {
            rows.push(kept.clone());
        }
    }
    let saved = saved_draft(&chat.kept.entries, bot);
    if !back.is_empty() {
        chat.sessions.of(bot).own.get_or_insert(saved);
    }
    for text in back {
        chat.sessions.give_text(bot, text);
    }
    chat.sessions.of(bot).restore(rows, held);
}

pub struct ForgetBot {
    bot: String,
    delete: Steps,
    forgotten: bool,
}

impl ForgetBot {
    pub fn new(bot: String, delete: Steps) -> ForgetBot {
        ForgetBot { bot, delete, forgotten: false }
    }
}

impl ChatFlow for ForgetBot {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let next = Flow::step(&mut self.delete, app, store, now, got);
        if let Next::Done(Reply::Answer(Ok(value))) = &next {
            if shapes::Reply::from_value(value).is_some_and(|reply| reply.ok) {
                app.chat().sessions.forget(&self.bot);
                self.forgotten = true;
            }
        }
        next
    }

    fn again(&mut self, _app: &mut App, _now: f64) -> Option<Next> {
        self.forgotten.then(|| {
            let reply = shapes::Reply {
                ok: true,
                code: String::new(),
                title: String::new(),
                body: String::new(),
            };
            Next::Done(Reply::Answer(Ok(reply.to_value())))
        })
    }
}

fn loaded(app: &mut App) -> bool {
    let user = app.user_id.clone();
    !user.is_empty() && app.chat().kept.user == user
}

enum Change {
    Read,
    Save(String),
    Seen(f64, String),
}

pub struct Field {
    bot: String,
    change: Change,
}

impl Field {
    pub fn read(bot: &str) -> Field {
        Field {
            bot: bot.into(),
            change: Change::Read,
        }
    }

    pub fn save(bot: &str, text: String) -> Field {
        Field {
            bot: bot.into(),
            change: Change::Save(text),
        }
    }

    pub fn seen(bot: &str, seq: f64, text: String) -> Field {
        Field {
            bot: bot.into(),
            change: Change::Seen(seq, text),
        }
    }

    fn reply(&self, app: &mut App) -> Next {
        let value = match self.change {
            Change::Read if !loaded(app) => shapes::ChatDraft {
                text: String::new(),
                ready: false,
            }
            .to_value(),
            Change::Read => {
                let chat = app.chat();
                let saved = saved_draft(&chat.kept.entries, &self.bot);
                let text = chat.sessions.of(&self.bot).own.get_or_insert(saved).clone();
                shapes::ChatDraft { text, ready: true }.to_value()
            }
            Change::Save(_) | Change::Seen(..) => shapes::Done { ok: true }.to_value(),
        };
        Next::Done(Reply::Answer(Ok(value)))
    }
}

impl ChatFlow for Field {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let s = app.chat().sessions.of(&self.bot);
        match &self.change {
            Change::Read => {}
            Change::Save(text) => s.own = Some(text.clone()),
            Change::Seen(seq, text) => {
                s.returned.retain(|(held, _)| held > seq);
                s.own = Some(text.clone());
            }
        }
        self.reply(app)
    }

    fn again(&mut self, app: &mut App, _now: f64) -> Option<Next> {
        Some(self.reply(app))
    }
}

#[derive(Debug, Default)]
enum Stage {
    #[default]
    Idle,
    Claiming(Claim),
    Reading(String),
    MakingDir(String),
    Writing,
}

pub enum Step {
    Go(Got),
    Wait(Next),
    Written,
}

#[derive(Debug, Default)]
pub struct Persist {
    at: Stage,
}

impl Persist {
    pub fn step(&mut self, app: &mut App, now: f64, got: Got) -> Step {
        match std::mem::take(&mut self.at) {
            Stage::Idle => {
                let user = app.user_id.clone();
                if got == Got::Start && !user.is_empty() && app.chat().kept.user != user {
                    let (claim, need) = Claim::new(&user);
                    self.at = Stage::Claiming(claim);
                    return Step::Wait(Next::Need(need));
                }
                Step::Go(got)
            }
            Stage::Claiming(mut claim) => {
                if app.user_id != claim.user {
                    return Step::Go(Got::Start);
                }
                let need = match claim.step(&got) {
                    Some(need) => {
                        self.at = Stage::Claiming(claim);
                        need
                    }
                    None => {
                        let need = sent::read(&claim.user, sent::CHAT);
                        self.at = Stage::Reading(claim.user);
                        need
                    }
                };
                Step::Wait(Next::Need(need))
            }
            Stage::Reading(user) => {
                if app.user_id == user {
                    let entries = sent::all(&got, &user);
                    app.chat().kept = ChatKept { user, entries };
                }
                Step::Go(Got::Start)
            }
            Stage::MakingDir(user) => {
                if app.user_id != user || app.chat().kept.user != user {
                    return Step::Written;
                }
                let entries = desired(app, now);
                let kept = &mut app.chat().kept;
                kept.entries = entries;
                let need = sent::write_all(&kept.user, sent::CHAT, &kept.entries);
                self.at = Stage::Writing;
                Step::Wait(Next::Need(need))
            }
            Stage::Writing => Step::Written,
        }
    }

    pub fn dirty(&self, app: &mut App, now: f64) -> bool {
        let user = app.user_id.clone();
        !user.is_empty() && app.chat().kept.user == user && desired(app, now) != app.chat().kept.entries
    }

    pub fn write(&mut self, user: &str) -> Next {
        self.at = Stage::MakingDir(user.into());
        Next::Need(sent::make_dir())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::app::flow::Got;
    use crate::app::world::{signed_in, World};
    use crate::shared::testing::reply;

    fn world() -> World {
        let mut w = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
        w.app.user_id = "u1".into();
        w
    }

    #[test]
    fn an_account_change_while_the_file_is_read_loads_nothing_for_the_new_account() {
        let mut w = world();
        let mut persist = Persist::default();
        assert!(matches!(persist.step(&mut w.app, 0.0, Got::Start), Step::Wait(_)));
        w.app.user_id = "u2".into();
        while matches!(persist.step(&mut w.app, 0.0, Got::Storage(Ok(json!({})))), Step::Wait(_)) {}
        assert_ne!(w.app.chat().kept.user, "u2");
    }

    #[test]
    fn a_sign_out_while_the_folder_is_made_writes_no_file() {
        let mut w = world();
        w.app.chat().kept.user = "u1".into();
        let mut persist = Persist::default();
        let _ = persist.write("u1");
        w.app.user_id.clear();
        w.app.chat().kept = ChatKept::default();
        assert!(!matches!(persist.step(&mut w.app, 0.0, Got::Storage(Ok(json!({})))), Step::Wait(_)));
    }
}
