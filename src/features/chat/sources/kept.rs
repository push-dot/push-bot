use std::collections::{BTreeMap, BTreeSet};

use crate::app::drafts::Claim;
use crate::app::flow::{Got, Next};
use crate::app::sent::{self, Kept};
use crate::app::App;

#[derive(Debug, Default)]
pub struct ChatKept {
    user: String,
    entries: BTreeMap<String, Kept>,
    waiting: BTreeSet<String>,
}

impl ChatKept {
    pub fn forget(&mut self, bot: &str) {
        self.waiting.retain(|route| bot_of(route) != bot);
    }
}

fn route(bot: &str, key: &str) -> String {
    format!("chat:{bot}:{key}")
}

fn bot_of(route: &str) -> &str {
    route.strip_prefix("chat:").and_then(|rest| rest.rsplit_once(':')).map_or("", |(bot, _)| bot)
}

fn desired(app: &mut App) -> BTreeMap<String, Kept> {
    let chat = app.chat();
    let mut entries: BTreeMap<String, Kept> = chat
        .kept
        .entries
        .iter()
        .filter(|(route, _)| chat.kept.waiting.contains(*route) || !chat.sessions.restored(bot_of(route)))
        .map(|(route, kept)| (route.clone(), kept.clone()))
        .collect();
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

pub fn restore(app: &mut App, bot: &str) {
    let user = app.user_id.clone();
    let chat = app.chat();
    if user.is_empty() || chat.kept.user != user || chat.sessions.restored(bot) {
        return;
    }
    let mut entries: Vec<Kept> = chat
        .kept
        .entries
        .iter()
        .filter(|(route, kept)| !kept.files && bot_of(route) == bot)
        .map(|(_, kept)| kept.clone())
        .collect();
    entries.sort_by(|a, b| a.at.total_cmp(&b.at));
    chat.sessions.of(bot).restore(entries);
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
    pub fn step(&mut self, app: &mut App, got: Got) -> Step {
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
                    let waiting = entries.iter().filter(|(_, kept)| kept.files).map(|(route, _)| route.clone()).collect();
                    app.chat().kept = ChatKept { user, entries, waiting };
                }
                Step::Go(Got::Start)
            }
            Stage::MakingDir(user) => {
                if app.user_id != user || app.chat().kept.user != user {
                    return Step::Written;
                }
                let entries = desired(app);
                let kept = &mut app.chat().kept;
                kept.entries = entries;
                let need = sent::write_all(&kept.user, sent::CHAT, &kept.entries);
                self.at = Stage::Writing;
                Step::Wait(Next::Need(need))
            }
            Stage::Writing => Step::Written,
        }
    }

    pub fn dirty(&self, app: &mut App) -> bool {
        let user = app.user_id.clone();
        !user.is_empty() && app.chat().kept.user == user && desired(app) != app.chat().kept.entries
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
        assert!(matches!(persist.step(&mut w.app, Got::Start), Step::Wait(_)));
        w.app.user_id = "u2".into();
        while matches!(persist.step(&mut w.app, Got::Storage(Ok(json!({})))), Step::Wait(_)) {}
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
        assert!(!matches!(persist.step(&mut w.app, Got::Storage(Ok(json!({})))), Step::Wait(_)));
    }
}
