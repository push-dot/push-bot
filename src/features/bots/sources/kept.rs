use exact_runner::Store;
use serde_json::{json, Value as Json};

use super::*;
use crate::app::cache::{self, CacheRead};
use crate::app::flow::{Got, Next};
use crate::shared::api::errors::redact_secrets;
use crate::shared::infra::secret::Sessions;

fn pick(from: &Json, fields: &[&str]) -> serde_json::Map<String, Json> {
    fields
        .iter()
        .filter_map(|field| {
            let value = match from.get(field)? {
                Json::String(text) => Json::String(redact_secrets(text)),
                value @ (Json::Bool(_) | Json::Number(_)) => value.clone(),
                _ => return None,
            };
            Some((field.to_string(), value))
        })
        .collect()
}

fn kept_bot(bot: &Json) -> Json {
    let mut kept = pick(
        bot,
        &[
            "id",
            "kind",
            "displayName",
            "color",
            "notificationsMuted",
            "revision",
            "lastActivityAt",
            "unread",
        ],
    );
    for (name, fields) in [
        ("activity", &["phase", "since", "label", "cardTitle"][..]),
        ("lastMessage", &["preview"][..]),
        ("outcome", &["kind"][..]),
    ] {
        if let Some(part) = bot.get(name).filter(|part| part.is_object()) {
            kept.insert(name.into(), Json::Object(pick(part, fields)));
        }
    }
    Json::Object(kept)
}

pub(super) fn bots_part(body: &Json) -> Option<Json> {
    let bots = body.get("data")?.as_array()?;
    Some(json!({ "data": bots.iter().map(kept_bot).collect::<Vec<_>>() }))
}

pub(super) fn agenda_part(body: &Json) -> Option<Json> {
    let counts = pick(body.get("data")?.get("counts")?, &["needsMe", "inProgress", "doneToday"]);
    Some(json!({ "data": { "counts": counts, "sections": [] } }))
}

fn notice_part(body: &Json) -> Option<Json> {
    Some(json!({ "data": body.get("data").map(|data| Json::Object(pick(data, &["key", "title"]))) }))
}

pub(super) fn notice() -> impl Flow {
    let steps = Steps::new(vec![get_notice().whole()], |_, store, _, mut got| notice_data(store, got.remove(0)));
    Keeping::new("notice", notice_part, steps)
}

pub(super) fn notice_view(store: &Store, envelope: &Json) -> shapes::NoticeData {
    let dismissed = kept(store, NOTICE_SECRET);
    match visible_notice(envelope.get("data"), dismissed.as_deref()) {
        Some(notice) => shapes::NoticeData {
            shown: true,
            key: notice.key,
            title: keep_hangul_words(&notice.title),
        },
        None => shapes::NoticeData::default(),
    }
}

pub(super) fn bots_view(app: &App, now: &Local, envelope: &Json, all: &[Bot]) -> shapes::BotsData {
    let language = app_language(app).to_string();
    let view = home_view(&language, all, now);
    let limit = envelope.get("limit").and_then(read::bot_limit).map(|l| limit_copy(&language, &l));
    shapes::BotsData {
        loaded: true,
        failed: false,
        has_push: view.push.is_some(),
        push: view.push.as_ref().map(row_view).unwrap_or_else(empty_row),
        companies: view.companies.iter().map(row_view).collect(),
        poll_ms: poll_ms_of(all).unwrap_or_default(),
        has_limit: limit.is_some(),
        limit_title: limit.as_ref().map(|l| l.title.clone()).unwrap_or_default(),
        limit_body: limit.as_ref().map(|l| l.body.clone()).unwrap_or_default(),
        limit_rows: limit
            .map(|l| {
                l.rows
                    .into_iter()
                    .map(|r| shapes::LimitRowView {
                        plan: r.plan,
                        value: r.value,
                        current: r.current,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        company_names: company_names(all),
        existing: all
            .iter()
            .filter_map(|b| {
                b.posting_id.as_ref().map(|p| shapes::ExistingBot {
                    posting_id: p.clone(),
                    bot_id: b.id.clone(),
                })
            })
            .collect(),
        company_count: with_commas(company_names(all).len() as i64),
    }
}

#[derive(Default)]
pub(super) struct HomeKept {
    cache: CacheRead,
}

impl HomeKept {
    fn answer(&self, app: &mut App, store: &Store, now: f64) -> Next {
        let entry = |name| self.cache.kept_entry(app, cache::HOME, name).cloned();
        let (bots, agenda, notice) = (entry("bots"), entry("agenda"), entry("notice"));
        let zone = app.time_zone(store);
        let saved_line = bots
            .as_ref()
            .map(|e| cache::updated_line_in(app_language(app), e.saved_at, zone))
            .unwrap_or_default();
        let data = bots.filter(|e| listed(e.view.get("data"))).map(|e| {
            let all = bots_of(app, e.view.get("data"));
            bots_view(app, &zone.at(now), &e.view, &all)
        });
        let agenda = agenda.and_then(|e| agenda_page(e.view.get("data")?)).map(|(page, _)| agenda_data_shape(page));
        let notice = notice.map(|e| notice_view(store, &e.view));
        Next::Done(Reply::Answer(Ok(shapes::BotsHomeKept {
            data: data.unwrap_or_else(|| shapes::BotsData {
                push: empty_row(),
                ..Default::default()
            }),
            agenda_data: agenda.unwrap_or_default(),
            notice: notice.unwrap_or_default(),
            saved_line,
        }
        .to_value())))
    }
}

impl Flow for HomeKept {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            if app.user_id.is_empty() && Sessions::load(store).is_none() {
                return self.answer(app, store, now);
            }
            return Next::Need(self.cache.start(app));
        }
        if let Some(need) = self.cache.advance(app, now, &got) {
            return Next::Need(need);
        }
        self.answer(app, store, now)
    }
}
