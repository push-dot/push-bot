use std::collections::HashMap;

use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

use crate::app::App;
use crate::auth::sources::failed as data_failed;
use crate::contract::read::{self, list};
use crate::contract::{BotColor, BotKind};
use crate::domain::bots::{as_link, color_a11y, limit_copy, link_result, posting_row, LinkResult, PostingRow};
use crate::domain::bots::{bell_label, notification_rows, unread_count, TargetKind};
use crate::domain::bots::{bot_reply_of, ok_bot_reply, BotReply};
use crate::domain::bots::{bot_row, home_view, poll_ms_of, row_time, to_bots, Bot, BotRow};
use crate::domain::bots::{company_names, profile_groups, to_profile, ProfileGroupsInput};
use crate::domain::bots::{palette_of, Palette};
use crate::domain::bots::{schedule_body, schedule_row, schedule_save_error, ScheduleDraft};
use crate::domain::bots::{BOT_SUFFIX, POSTING_SEARCH_LIMIT};
use crate::domain::errors::{malformed_failure, ApiFailure, ErrorKind};
use crate::domain::links::posting_links;
use crate::domain::text::{encode_uri_component, js_trim, keep_hangul_words};
use crate::domain::time::{Local, Zone};
use crate::infra::flow::{Flow, Reply};
use crate::infra::http::Method;
use crate::infra::runtime::Start;
use crate::infra::steps::{Fetch, Fetched, Steps};
use crate::shapes::{self, ContractValue};

pub const SOURCES: [&str; 21] = [
    "bots",
    "botSwatches",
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

const NOTIFICATION_LIMIT: u32 = 50;
const BOT_PREFIX: &str = "Bot ";
const CONVERSATIONS: &str = "대화 ";
const CONSENT_SAVE_FAILED: &str = "CONSENT_SAVE_FAILED";
const CONSENT_REQUIRED: &str = "CONSENT_REQUIRED";
const SCHEDULE: &str = "SCHEDULE";

#[derive(Debug, Default)]
pub struct Bots {
    sign_in: u64,
    revisions: HashMap<String, f64>,
    outcome: Option<shapes::CreateReply>,
    form_opens: u64,
    listed: bool,
}

fn zone(app: &App) -> Zone {
    app.zone
}

fn bot_path(id: &str) -> String {
    format!("bots/{}", encode_uri_component(id))
}

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn number(args: &[Value], at: usize) -> f64 {
    args.get(at).and_then(Value::as_number).unwrap_or_default()
}

fn rethrown(failure: ApiFailure) -> Result<bool, ApiFailure> {
    if failure.kind == ErrorKind::Unauthorized {
        Err(failure)
    } else {
        Ok(true)
    }
}

fn row_view(row: &BotRow) -> shapes::BotRowView {
    shapes::BotRowView {
        id: row.id.clone(),
        name: row.name.clone(),
        push: row.push,
        mascot: row.mascot.as_str().into(),
        unread_dot: row.unread_dot,
        read_mascot: row.read_mascot.as_str().into(),
        read_a11y: row.read_a11y.clone(),
        line: row.line.clone(),
        time: row.time.clone(),
        a11y: row.a11y.clone(),
        muted: row.muted,
        revision: row.revision,
        body: row.palette.body.into(),
        fold_dark: row.palette.fold_dark.into(),
        fold_light: row.palette.fold_light.into(),
    }
}

fn empty_row() -> shapes::BotRowView {
    let gray = palette_of(Some(BotColor::Gray));
    shapes::BotRowView {
        mascot: "idle".into(),
        read_mascot: "idle".into(),
        body: gray.body.into(),
        fold_dark: gray.fold_dark.into(),
        fold_light: gray.fold_light.into(),
        ..Default::default()
    }
}

fn swatches() -> Vec<shapes::SwatchView> {
    BotColor::ALL
        .iter()
        .enumerate()
        .map(|(index, color)| {
            let p = palette_of(Some(*color));
            shapes::SwatchView {
                name: color.as_str().into(),
                body: p.body.into(),
                fold_dark: p.fold_dark.into(),
                fold_light: p.fold_light.into(),
                a11y: color_a11y(index),
            }
        })
        .collect()
}

fn bots_of(app: &App, data: Option<&Json>) -> Vec<Bot> {
    let dtos = list(data, read::bot);
    to_bots(&dtos, zone(app))
}

fn listed(data: Option<&Json>) -> bool {
    data.is_some_and(Json::is_array)
}

fn bots_data(app: &mut App, now: &Local, got: Fetched, asked: u64) -> Result<Value, ApiFailure> {
    let shown = sync(app).listed;
    let envelope = match got {
        Ok(Some(envelope)) if listed(envelope.get("data")) => envelope,
        Ok(_) if shown => return Err(malformed_failure(200)),
        Ok(_) => return Ok(bots_failed(true)),
        Err(failure) if shown => return Err(failure),
        Err(failure) => return rethrown(failure).map(bots_failed),
    };
    if app.auth.sessions.sign_in() == asked {
        sync(app).listed = true;
    }
    let all = bots_of(app, envelope.get("data"));
    let view = home_view(&all, now);
    let limit = envelope.get("limit").and_then(read::bot_limit).map(|l| limit_copy(&l));
    Ok(shapes::BotsData {
        loaded: true,
        failed: false,
        has_push: view.push.is_some(),
        push: view.push.as_ref().map(row_view).unwrap_or_else(empty_row),
        companies: view.companies.iter().map(row_view).collect(),
        poll_ms: poll_ms_of(&all).unwrap_or_default(),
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
        company_names: company_names(&all),
        existing: all
            .iter()
            .filter_map(|b| {
                b.posting_id.as_ref().map(|p| shapes::ExistingBot {
                    posting_id: p.clone(),
                    bot_id: b.id.clone(),
                })
            })
            .collect(),
        swatches: swatches(),
    }
    .to_value())
}

fn bots_failed(failed: bool) -> Value {
    shapes::BotsData {
        failed,
        push: empty_row(),
        swatches: swatches(),
        ..Default::default()
    }
    .to_value()
}

fn search_data(app: &App, now: &Local, search: Fetched, home: Fetched) -> Result<Value, ApiFailure> {
    let data = match search {
        Ok(envelope) => envelope.and_then(|e| e.get("data").cloned()).unwrap_or_default(),
        Err(failure) => {
            return rethrown(failure).map(|failed| shapes::SearchData { failed, ..Default::default() }.to_value());
        }
    };
    if !listed(data.get("bots")) || !listed(data.get("messages")) {
        return Ok(shapes::SearchData {
            failed: true,
            ..Default::default()
        }
        .to_value());
    }
    let home = home
        .ok()
        .flatten()
        .filter(|e| listed(e.get("data")))
        .map(|e| bots_of(app, e.get("data")))
        .unwrap_or_default();
    let bots: Vec<shapes::SearchBotView> = list(data.get("bots"), |row| {
        let dto = read::bot(row)?;
        let bot = to_bots(&[dto], zone(app)).pop()?;
        Some(shapes::SearchBotView {
            row: row_view(&bot_row(&bot, now)),
            line: keep_hangul_words(&read::text(row, "line")),
        })
    });
    let messages: Vec<shapes::SearchMessageView> = list(data.get("messages"), |m| {
        let at = zone(app).parse(&read::text(m, "at"))?;
        let time = row_time(&at, now);
        let bot = read::bot_ref(m.get("bot").unwrap_or(&Json::Null));
        let done = home.iter().find(|b| b.id == bot.id).is_some_and(|b| bot_row(b, now).mascot.as_str() == "done");
        let palette = if bot.kind == BotKind::Push {
            palette_of(None)
        } else {
            palette_of(Some(bot.color.unwrap_or(BotColor::Gray)))
        };
        let snippet = read::text(m, "snippet");
        Some(shapes::SearchMessageView {
            a11y: format!("{}{BOT_SUFFIX}, {snippet}, {time}", bot.display_name),
            bot_id: bot.id,
            message_id: read::text(m, "messageId"),
            name: bot.display_name,
            snippet: keep_hangul_words(&snippet),
            time,
            done,
            body: palette.body.into(),
            fold_dark: palette.fold_dark.into(),
            fold_light: palette.fold_light.into(),
        })
    });
    let total = |name: &str| read::number(&data, name);
    Ok(shapes::SearchData {
        loaded: true,
        failed: false,
        bot_title: if bots.is_empty() {
            String::new()
        } else {
            format!("{BOT_PREFIX}{}", total("botTotal"))
        },
        message_title: if messages.is_empty() {
            String::new()
        } else {
            format!("{CONVERSATIONS}{}", total("messageTotal"))
        },
        empty: bots.is_empty() && messages.is_empty(),
        bots,
        messages,
    }
    .to_value())
}

fn paint(p: Palette) -> (String, String, String) {
    (p.body.into(), p.fold_dark.into(), p.fold_light.into())
}

fn profile_data(app: &App, id: &str, detail: Fetched, schedules: Fetched, home: Option<Fetched>) -> Result<Value, ApiFailure> {
    let failed = |failed: bool| shapes::ProfileData { failed, ..Default::default() }.to_value();
    let detail = match detail {
        Ok(detail) => detail.unwrap_or_default(),
        Err(failure) => return rethrown(failure).map(failed),
    };
    let Some(profile) = read::bot_detail(&detail).and_then(|d| to_profile(&d, zone(app))) else {
        return Ok(failed(true));
    };
    let companies = home
        .and_then(|h| h.ok().flatten())
        .map(|e| company_names(&bots_of(app, e.get("data"))))
        .unwrap_or_default();
    let schedules = schedules
        .ok()
        .flatten()
        .filter(|s| !s.is_null())
        .map(|s| list(Some(&s), read::schedule).len() as f64);
    let bot = &profile.bot;
    let posting = profile.posting.as_ref();
    let groups = profile_groups(&ProfileGroupsInput {
        kind: bot.kind,
        has_posting: posting.is_some(),
        deadline: posting.and_then(|p| p.deadline),
        fit_score: profile.fit_score,
        material_count: profile.material_count,
        company_count: companies.len() as f64,
        allowed_count: profile.allowed_sites.as_ref().map_or(0.0, |s| s.len() as f64),
        schedule_count: schedules,
    });
    let links = posting.map(|p| posting_links(&p.id));
    let (body, fold_dark, fold_light) = paint(palette_of(bot.color));
    let _ = id;
    Ok(shapes::ProfileData {
        loaded: true,
        failed: false,
        id: bot.id.clone(),
        name: keep_hangul_words(&bot.name),
        sub: posting.map(|p| p.title.clone()).unwrap_or_default(),
        push: bot.kind == BotKind::Push,
        has_posting: posting.is_some(),
        posting_id: posting.map(|p| p.id.clone()).unwrap_or_default(),
        app_url: links.as_ref().map(|l| l.app.clone()).unwrap_or_default(),
        web_url: links.map(|l| l.web).unwrap_or_default(),
        muted: bot.muted,
        revision: bot.revision,
        color_name: bot.color.map(|c| c.as_str().to_string()).unwrap_or_default(),
        body,
        fold_dark,
        fold_light,
        groups: groups
            .into_iter()
            .map(|rows| shapes::ProfileGroupView {
                key: rows.first().map(|r| r.id.as_str().to_string()).unwrap_or_default(),
                rows: rows
                    .into_iter()
                    .map(|r| shapes::ProfileRowView {
                        id: r.id.as_str().into(),
                        label: r.label,
                        value: r.value,
                    })
                    .collect(),
            })
            .collect(),
        sites: profile
            .allowed_sites
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(|s| shapes::SiteView {
                id: s.id,
                host: s.host,
                line: s.line,
            })
            .collect(),
        swatches: swatches(),
        companies,
    }
    .to_value())
}

fn schedules_data(got: Fetched) -> Result<Value, ApiFailure> {
    match got {
        Ok(rows) if !listed(rows.as_ref()) => Ok(shapes::SchedulesData {
            failed: true,
            ..Default::default()
        }
        .to_value()),
        Ok(rows) => Ok(shapes::SchedulesData {
            loaded: true,
            failed: false,
            rows: list(rows.as_ref(), read::schedule)
                .iter()
                .map(schedule_row)
                .map(|r| shapes::ScheduleView {
                    id: r.id,
                    prompt: r.prompt,
                    timing: r.timing,
                    error: r.error,
                    enabled: r.enabled,
                })
                .collect(),
        }
        .to_value()),
        Err(failure) => rethrown(failure).map(|failed| shapes::SchedulesData { failed, ..Default::default() }.to_value()),
    }
}

fn posting_view(row: PostingRow) -> shapes::PostingRowView {
    shapes::PostingRowView {
        posting_id: row.posting_id,
        company: row.company,
        title: row.title,
        meta: row.meta,
        line: row.line,
        host: row.host,
    }
}

fn no_search() -> shapes::NewSearchData {
    shapes::NewSearchData {
        loaded: true,
        link_status: "idle".into(),
        ..Default::default()
    }
}

fn new_search_data(app: &App, link: bool, got: Fetched) -> Result<Value, ApiFailure> {
    let value = match got {
        Ok(value) => value.unwrap_or_default(),
        Err(failure) => {
            let failed = rethrown(failure)?;
            return Ok(shapes::NewSearchData {
                loaded: false,
                failed,
                is_link: link,
                link_status: if link { "error" } else { "idle" }.into(),
                ..no_search()
            }
            .to_value());
        }
    };
    if link {
        let (status, row) = match link_result(&read::link_preview(&value), zone(app)) {
            LinkResult::Found(row) => ("found", posting_view(row)),
            LinkResult::NotAPosting => ("not_a_posting", Default::default()),
        };
        return Ok(shapes::NewSearchData {
            is_link: true,
            link_status: status.into(),
            link: row,
            ..no_search()
        }
        .to_value());
    }
    if !listed(value.get("data")) {
        return Ok(shapes::NewSearchData {
            loaded: false,
            failed: true,
            ..no_search()
        }
        .to_value());
    }
    let rows: Vec<shapes::PostingRowView> = list(value.get("data"), read::posting)
        .iter()
        .map(|p| posting_view(posting_row(p, zone(app))))
        .collect();
    Ok(shapes::NewSearchData {
        empty: rows.is_empty(),
        rows,
        ..no_search()
    }
    .to_value())
}

fn notifications_data(now: &Local, got: Fetched) -> Result<Value, ApiFailure> {
    let envelope = match got {
        Ok(envelope) => envelope.unwrap_or_default(),
        Err(failure) => {
            let failed = rethrown(failure)?;
            return Ok(shapes::NotificationsData {
                failed,
                label: bell_label(0),
                ..Default::default()
            }
            .to_value());
        }
    };
    if !listed(envelope.get("data")) {
        return Ok(shapes::NotificationsData {
            failed: true,
            label: bell_label(0),
            ..Default::default()
        }
        .to_value());
    }
    let items = list(envelope.get("data"), read::notification);
    let unread = unread_count(&items);
    Ok(shapes::NotificationsData {
        loaded: true,
        failed: false,
        unread: unread as f64,
        label: bell_label(unread),
        rows: notification_rows(&items, now)
            .into_iter()
            .map(|r| {
                let links = (r.target_kind == TargetKind::Posting).then(|| posting_links(&r.target_id));
                shapes::NotificationRowView {
                    id: r.id,
                    group: r.group,
                    group_start: r.group_start,
                    title: r.title,
                    body: r.body,
                    time: r.time,
                    unread: r.unread,
                    a11y: r.a11y,
                    target_kind: r.target_kind.as_str().into(),
                    target_id: r.target_id,
                    path: r.path,
                    app_url: links.as_ref().map(|l| l.app.clone()).unwrap_or_default(),
                    web_url: links.map(|l| l.web).unwrap_or_default(),
                }
            })
            .collect(),
    }
    .to_value())
}

fn reply_value(reply: BotReply) -> Value {
    shapes::Reply {
        ok: reply.ok,
        code: reply.code,
        title: reply.title,
        body: reply.body,
    }
    .to_value()
}

fn write_reply(got: &Fetched) -> BotReply {
    match got {
        Ok(_) => ok_bot_reply(),
        Err(failure) => bot_reply_of(Some(failure)),
    }
}

fn write(fetch: Fetch) -> Steps {
    Steps::new(vec![fetch], |_, _, _, got| {
        Ok(reply_value(got.first().map(write_reply).unwrap_or_else(ok_bot_reply)))
    })
}

fn create_reply(app: &App, got: &Fetched) -> shapes::CreateReply {
    let reply = write_reply(got);
    let bot_id = match got {
        Ok(Some(bot)) => read::bot(bot).and_then(|b| to_bots(&[b], zone(app)).pop()).map(|b| b.id).unwrap_or_default(),
        _ => String::new(),
    };
    shapes::CreateReply {
        ok: reply.ok,
        code: reply.code,
        title: reply.title,
        body: reply.body,
        bot_id,
    }
}

fn create_fetch(posting_id: &str, color: &str) -> Fetch {
    Fetch::new(Method::Post, "bots").body(json!({ "postingId": posting_id, "color": color }))
}

fn local(app: &App, store: &Store, now: f64) -> Local {
    app.time_zone(store).at(now)
}

fn flow(steps: Steps) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(steps) as Box<dyn Flow>)))
}

fn now_value(value: Value) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Now(value)))
}

fn sync(app: &mut App) -> &mut Bots {
    let sign_in = app.auth.sessions.sign_in();
    let bots = &mut app.bots;
    if bots.sign_in != sign_in {
        bots.sign_in = sign_in;
        bots.revisions.clear();
        bots.listed = false;
    }
    bots
}

pub fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    let id = text(args, 0);
    match source {
        "botSwatches" => now_value(Value::List(swatches().iter().map(ContractValue::to_value).collect())),
        "bots" => {
            let asked = app.auth.sessions.sign_in();
            flow(Steps::new(vec![Fetch::new(Method::Get, "bots").whole()], move |app, store, now, mut got| {
                let now = local(app, store, now);
                bots_data(app, &now, got.remove(0), asked)
            }))
        }
        "botSearch" => {
            let query = js_trim(&id).to_string();
            if query.is_empty() {
                return now_value(
                    shapes::SearchData {
                        loaded: true,
                        ..Default::default()
                    }
                    .to_value(),
                );
            }
            flow(
                Steps::new(
                    vec![
                        Fetch::new(Method::Get, "bots/search").query("q", &query).whole(),
                        Fetch::new(Method::Get, "bots").whole(),
                    ],
                    |app, store, now, mut got| {
                        let home = if got.len() > 1 { got.remove(1) } else { Ok(None) };
                        search_data(app, &local(app, store, now), got.remove(0), home)
                    },
                )
                .parallel(),
            )
        }
        "botProfile" => {
            if id.is_empty() {
                return now_value(shapes::ProfileData::default().to_value());
            }
            let mut fetches = vec![
                Fetch::new(Method::Get, bot_path(&id)).or_stop(),
                Fetch::new(Method::Get, format!("{}/schedules", bot_path(&id))),
            ];
            if id == "push" {
                fetches.push(Fetch::new(Method::Get, "bots").whole());
            }
            flow(
                Steps::new(fetches, move |app, store, _, mut got| {
                    let _ = app.time_zone(store);
                    let home = (got.len() > 2).then(|| got.remove(2));
                    let schedules = if got.len() > 1 { got.remove(1) } else { Ok(None) };
                    profile_data(app, &id, got.remove(0), schedules, home)
                })
                .parallel(),
            )
        }
        "botLimitTitles" => {
            let ids: Vec<String> = id.split(',').filter(|i| !i.is_empty()).map(str::to_string).collect();
            let fetches = ids.iter().map(|i| Fetch::new(Method::Get, bot_path(i))).collect();
            flow(
                Steps::new(fetches, move |app, store, _, got| {
                    let _ = app.time_zone(store);
                    let rows = ids
                        .into_iter()
                        .zip(got)
                        .map(|(id, got)| shapes::LimitTitle {
                            id,
                            title: got
                                .ok()
                                .flatten()
                                .and_then(|d| read::bot_detail(&d))
                                .and_then(|d| to_profile(&d, zone(app)))
                                .and_then(|p| p.posting.map(|p| p.title))
                                .unwrap_or_default(),
                        })
                        .collect();
                    Ok(shapes::LimitTitles { rows }.to_value())
                })
                .parallel(),
            )
        }
        "botSchedules" => {
            if id.is_empty() {
                return now_value(shapes::SchedulesData::default().to_value());
            }
            flow(Steps::new(
                vec![Fetch::new(Method::Get, format!("{}/schedules", bot_path(&id)))],
                |_, _, _, mut got| schedules_data(got.remove(0)),
            ))
        }
        "newSearch" => {
            let query = js_trim(&id).to_string();
            if query.is_empty() {
                return now_value(no_search().to_value());
            }
            let url = as_link(&query);
            let link = url.is_some();
            let fetch = match url {
                Some(url) => Fetch::new(Method::Post, "bots/link-preview").body(json!({ "url": url })),
                None => Fetch::new(Method::Get, "postings")
                    .query("q", &query)
                    .query("limit", POSTING_SEARCH_LIMIT)
                    .whole(),
            };
            flow(Steps::new(vec![fetch], move |app, store, _, mut got| {
                let _ = app.time_zone(store);
                new_search_data(app, link, got.remove(0))
            }))
        }
        "botNotifications" => flow(Steps::new(
            vec![Fetch::new(Method::Get, "me/notifications")
                .query("source", "bot")
                .query("limit", NOTIFICATION_LIMIT)
                .whole()],
            |app, store, now, mut got| notifications_data(&local(app, store, now), got.remove(0)),
        )),
        "patchBot" => {
            let revision = number(args, 1).max(sync(app).revisions.get(&id).copied().unwrap_or_default());
            let mut body = json!({ "expectedRevision": revision });
            match text(args, 2).as_str() {
                "" => {}
                muted => body["notificationsMuted"] = json!(muted == "true"),
            }
            match text(args, 3) {
                color if color.is_empty() => {}
                color => body["color"] = json!(color),
            }
            flow(Steps::new(
                vec![Fetch::new(Method::Patch, bot_path(&id)).body(body)],
                move |app, store, _, got| {
                    let _ = app.time_zone(store);
                    let got = &got[0];
                    if let Ok(Some(bot)) = got {
                        let revision = read::number(bot, "revision");
                        sync(app).revisions.insert(id, revision);
                    }
                    Ok(reply_value(write_reply(got)))
                },
            ))
        }
        "deleteBot" => flow(write(Fetch::new(Method::Delete, bot_path(&id)))),
        "markBotRead" => flow(write(Fetch::new(Method::Post, format!("{}/read", bot_path(&id))))),
        "revokeSite" => flow(write(Fetch::new(
            Method::Delete,
            format!("{}/site-grants/{}", bot_path(&id), encode_uri_component(&text(args, 1))),
        ))),
        "setScheduleEnabled" => {
            let enabled = args.get(2).and_then(Value::as_bool).unwrap_or_default();
            flow(write(
                Fetch::new(Method::Patch, format!("{}/schedules/{}", bot_path(&id), encode_uri_component(&text(args, 1)))).body(json!({ "enabled": enabled })),
            ))
        }
        "deleteSchedule" => flow(write(Fetch::new(
            Method::Delete,
            format!("{}/schedules/{}", bot_path(&id), encode_uri_component(&text(args, 1))),
        ))),
        "readNotification" => flow(write(Fetch::new(Method::Post, "me/notifications/read").body(json!({ "ids": [id] })))),
        "readAllNotifications" => {
            let unread: Vec<String> = id.split(',').filter(|i| !i.is_empty()).map(str::to_string).collect();
            if unread.is_empty() {
                return now_value(reply_value(ok_bot_reply()));
            }
            flow(write(Fetch::new(Method::Post, "me/notifications/read").body(json!({ "ids": unread }))))
        }
        "createBot" => flow(Steps::new(vec![create_fetch(&id, &text(args, 1))], |app, store, _, got| {
            let _ = app.time_zone(store);
            Ok(create_reply(app, &got[0]).to_value())
        })),
        "createBotConsented" => {
            let opened = app.bots.form_opens;
            let fetches = vec![
                Fetch::new(Method::Put, "me/consents").body(json!({ "referenceData": true })).or_stop(),
                Fetch::new(Method::Patch, "me/settings").body(json!({ "allowAiReadMyFiles": true })).or_stop(),
                create_fetch(&id, &text(args, 1)),
            ];
            flow(Steps::new(fetches, move |app, store, _, got| {
                let _ = app.time_zone(store);
                if got.len() < 3 {
                    return Ok(shapes::CreateReply {
                        ok: false,
                        code: CONSENT_SAVE_FAILED.into(),
                        ..Default::default()
                    }
                    .to_value());
                }
                let reply = create_reply(app, &got[2]);
                if !reply.ok && reply.code != CONSENT_REQUIRED && opened == app.bots.form_opens {
                    app.bots.outcome = Some(reply.clone());
                }
                Ok(reply.to_value())
            }))
        }
        "newBotOpened" => {
            app.bots.form_opens += 1;
            app.bots.outcome = None;
            now_value(reply_value(ok_bot_reply()))
        }
        "takeCreateOutcome" => {
            let taken = app.bots.outcome.take().unwrap_or(shapes::CreateReply {
                ok: true,
                ..Default::default()
            });
            now_value(taken.to_value())
        }
        "createSchedule" => {
            let draft = ScheduleDraft {
                prompt: text(args, 1),
                cadence: text(args, 2),
                hour: number(args, 3),
                weekday: number(args, 4),
            };
            let refused = |body: String| {
                reply_value(BotReply {
                    ok: false,
                    code: SCHEDULE.into(),
                    title: String::new(),
                    body,
                })
            };
            match schedule_body(&draft) {
                None => now_value(refused(schedule_save_error(None))),
                Some(body) => flow(Steps::new(
                    vec![Fetch::new(Method::Post, format!("{}/schedules", bot_path(&id))).body(body)],
                    move |_, _, _, got| {
                        Ok(match &got[0] {
                            Ok(_) => reply_value(ok_bot_reply()),
                            Err(failure) => refused(schedule_save_error(Some(failure))),
                        })
                    },
                )),
            }
        }
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a bots answer")),
    }
}
