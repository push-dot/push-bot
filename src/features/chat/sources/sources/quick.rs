use super::super::owned::ChatFlow;
use super::{answer, flag, text};
use crate::app::flow::Reply;
use crate::app::steps::{Fetch, Fetched, Steps};
use crate::app::App;
use crate::features::chat::api as wire;
use crate::features::chat::api::{documents, get_hub_profile, need_fetch};
use crate::features::chat::constants::OPTIONAL_KEYS;
use crate::features::chat::{doc_choices, items_of, picked_of, quick_start_of, start_of, QsInput, QsItem, QsSources, HUB_DOC_ID, NEEDS};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::list;
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::{app_language, app_text};
use exact_runner::{Store, Value};
use serde_json::Value as Json;

fn needs_of(key: &str) -> &'static [&'static str] {
    NEEDS.iter().find(|(k, _)| *k == key).map_or(&[], |(_, needs)| needs)
}

fn sources_of(key: &str, got: &[Fetched]) -> Result<QsSources, ApiFailure> {
    let needs = needs_of(key);
    if !needs.is_empty() && got.iter().all(Result::is_err) && !OPTIONAL_KEYS.contains(&key) {
        return Err(got.iter().find_map(|g| g.clone().err()).expect("a failure"));
    }
    let mut s = QsSources::default();
    for (need, fetched) in needs.iter().zip(got) {
        let Ok(v) = fetched else { continue };
        let v = v.clone().unwrap_or_default();
        match *need {
            "bookmarks" => s.bookmarks = Some(list(Some(&v), wire::posting)),
            "recent" => s.recent = Some(list(Some(&v), wire::posting)),
            "applications" => s.applications = Some(list(Some(&v), |a| Some(crate::features::applications::application(a)))),
            "offers" => s.offers = Some(list(Some(&v), wire::offer)),
            "follows" => s.follows = Some(list(Some(&v), wire::person)),
            _ => s.profile = wire::profile(&v),
        }
    }
    Ok(s)
}

fn qs_item(i: &QsItem) -> shapes::QsItem {
    shapes::QsItem {
        id: i.id.clone(),
        over: i.over.clone(),
        title: i.title.clone(),
        sub: i.sub.clone(),
        meta: i.meta.clone(),
        body: i.body.clone(),
        badge: i.badge.clone(),
        solid: i.solid,
        mark: i.mark.clone(),
        mark_icon: i.mark_icon.clone(),
        color: i.color.clone(),
        seg: i.seg as f64,
        selected: i.selected,
    }
}

pub(super) fn quick(app: &mut App, store: &Store, now: f64, bot: &str, key: &str, got: Vec<Fetched>) -> Result<Value, ApiFailure> {
    let language = app_language(app).to_string();
    let qs = quick_start_of(&language, key).expect("a sheet");
    let needs = needs_of(key).len();
    let (lists, docs) = got.split_at(needs.min(got.len()));
    let s = sources_of(key, lists)?;
    let docs = match docs.first() {
        Some(fetched) => {
            let v = fetched.clone()?.unwrap_or_default();
            doc_choices(&language, &list(Some(&v), wire::doc))
        }
        None => vec![],
    };
    let data = items_of(&language, key, &s, &app.time_zone(store).at(now));
    app.chat().quick.insert(format!("{bot}/{key}"), data.clone());
    let view = shapes::QuickView {
        loaded: true,
        failed: false,
        key: qs.key.into(),
        title: qs.title.into(),
        description: qs.description.into(),
        layout: qs.layout.into(),
        action: qs.action.into(),
        multi: qs.multi,
        list_label: qs.list_label.into(),
        doc_label: qs.doc_label.into(),
        custom: qs.custom.into(),
        segments: data.segments,
        empties: data.empties,
        items: data.items.iter().map(qs_item).collect(),
        docs: docs.into_iter().map(|(id, name)| shapes::QsDoc { id, name }).collect(),
    };
    app.chat().quick_views.insert(format!("{bot}/{key}"), view.clone());
    Ok(view.to_value())
}

pub fn quick_fetches(key: &str, with_docs: bool) -> Vec<Fetch> {
    let mut fetches: Vec<Fetch> = needs_of(key).iter().map(|n| need_fetch(n)).collect();
    if with_docs {
        fetches.push(documents());
    }
    fetches
}

pub struct QuickStartSend {
    bot: String,
    key: String,
    ids: Vec<String>,
    input: QsInput,
    doc_id: String,
    known: bool,
    go_seq: u64,
    steps: Option<Steps>,
}

fn split_list(text: &str) -> Vec<String> {
    if text.is_empty() {
        vec![]
    } else {
        text.split(',').map(str::to_string).collect()
    }
}

pub(super) fn quick_start_send(app: &mut App, args: &[Value]) -> QuickStartSend {
    let go_seq = args.get(9).and_then(Value::as_number).map(|n| n as u64).unwrap_or(0);
    let (bot, key) = (text(args, 0), text(args, 1));
    let reads_hub = quick_start_of(app_language(app), &key).is_some_and(|q| q.reads_hub);
    let doc_id = Some(text(args, 6))
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| if reads_hub { HUB_DOC_ID.into() } else { String::new() });
    let known = app.chat().quick.contains_key(&format!("{bot}/{key}"));
    QuickStartSend {
        ids: split_list(&text(args, 2)),
        input: QsInput {
            url: text(args, 3),
            chips: split_list(&text(args, 4)),
            option: flag(args, 5),
            task: text(args, 7),
            custom: text(args, 8),
            ..QsInput::default()
        },
        bot,
        key,
        doc_id,
        known,
        go_seq,
        steps: None,
    }
}

impl ChatFlow for QuickStartSend {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, _app: &mut App, _now: f64) -> crate::app::flow::Next {
        crate::app::flow::Next::Done(Reply::Answer(answer(shapes::DoneShapes { ok: false })))
    }

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        if self.steps.is_none() {
            let mut fetches = if self.known { vec![] } else { quick_fetches(&self.key, false) };
            let needs = fetches.len();
            if self.doc_id == HUB_DOC_ID {
                fetches.push(get_hub_profile());
            } else if !self.doc_id.is_empty() {
                fetches.push(documents());
            }
            let refresh = self.go_seq;
            let (bot, key, ids, doc_id, known) = (self.bot.clone(), self.key.clone(), self.ids.clone(), self.doc_id.clone(), self.known);
            let mut input = std::mem::take(&mut self.input);
            self.steps = Some(Steps::new(fetches, move |app, store, now, got| {
                let refused = || answer(shapes::DoneShapes { ok: false });
                let (lists, docs) = got.split_at(needs);
                let data = match known {
                    true => app.chat().quick.get(&format!("{bot}/{key}")).cloned().unwrap_or_default(),
                    false => match sources_of(&key, lists) {
                        Ok(s) => items_of(app_language(app), &key, &s, &app.unwatched_time_zone().at(now)),
                        Err(_) => return refused(),
                    },
                };
                input.picked = picked_of(&data.items, &ids);
                if doc_id == HUB_DOC_ID {
                    input.document_id = docs
                        .first()
                        .and_then(|d| d.clone().ok().flatten())
                        .and_then(|v| v.get(0).and_then(|d| d.get("id")).and_then(Json::as_str).map(str::to_string))
                        .unwrap_or_default();
                    input.doc = app_text(app, "chat.quickStart.hubDoc", &[]);
                } else if !doc_id.is_empty() {
                    let Ok(listed) = docs.first().cloned().unwrap_or(Ok(None)) else {
                        return refused();
                    };
                    let found = doc_choices(app_language(app), &list(listed.as_ref(), wire::doc))
                        .into_iter()
                        .find(|(id, _)| *id == doc_id);
                    input.doc = found.as_ref().map(|(_, name)| name.clone()).unwrap_or_default();
                    input.document_id = found.map(|(id, _)| id).unwrap_or_default();
                }
                let Some(sent) = start_of(app_language(app), &key, &input) else {
                    return refused();
                };
                let upload_key = super::core::upload_key(app, store, &bot);
                let mut body = super::core::outgoing(app, &bot, &sent.message, Some((sent.intent, sent.document_id)), now);
                body.upload_key = upload_key;
                body.key = app.auth.key(store);
                let ready_key = format!("{bot}/{key}/{refresh}");
                app.chat().quick_ready.insert(ready_key, body);
                answer(shapes::DoneShapes { ok: true })
            }));
        }
        self.steps.as_mut().expect("asked").step(app, store, now, got)
    }
}
