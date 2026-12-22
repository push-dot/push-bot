mod overlay;

pub use overlay::overlay;

use std::collections::HashMap;

use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

use super::api::{
    agenda_page, allow_read_files, delete_bot, delete_routine, delete_site_grant, get_agenda, get_bot, get_bots, get_notice, get_routines, patch_bot, post_bot,
    post_bot_read, post_link_preview, post_suggestion_action, post_suggestion_outcome, post_task_status, put_consents, routines as read_routines, search_bots,
    search_postings, task_status, AgendaItem as AgendaWireItem, AgendaPage, AgendaSection as AgendaWireSection, AgendaTask, RoutineWire,
};
use crate::app::diagnostics::{note_dropped, DropLog};
use crate::app::flow::{Flow, Reply};
use crate::app::runtime::Start;
use crate::app::steps::{Fetch, Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::bots::constants::{BOT_SUFFIX, CONSENT_REQUIRED_CODE, CONSENT_SAVE_FAILED};
use crate::features::bots::visible_notice;
use crate::features::bots::{agenda_title, palette_of, Palette};
use crate::features::bots::{as_link, color_a11y, limit_copy, link_result, posting_row, LinkResult, PostingRow};
use crate::features::bots::{bot_reply_of, ok_bot_reply, BotReply};
use crate::features::bots::{bot_row, home_view, poll_ms_of, row_time, to_bots, Bot, BotRow};
use crate::features::bots::{company_names, profile_groups, to_profile, ProfileGroupsInput};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{self, list, list_counted};
use crate::shared::api::contract::{BotColor, BotKind};
use crate::shared::api::errors::{is_aborted, malformed_failure, ApiFailure, ErrorKind};
use crate::shared::infra::constants::NOTICE_SECRET;
use crate::shared::infra::language::app_language;
use crate::shared::infra::secret::kept;
use crate::shared::utils::links::posting_links;
use crate::shared::utils::number::with_commas;
use crate::shared::utils::text::{js_trim, keep_hangul_words};
use crate::shared::utils::time::{Local, Zone};

pub const SOURCES: [&str; 23] = [
    "bots",
    "botSwatches",
    "botSearch",
    "patchBot",
    "markBotRead",
    "deleteBot",
    "botProfile",
    "botLimitTitles",
    "newSearch",
    "createBot",
    "createBotConsented",
    "newBotOpened",
    "takeCreateOutcome",
    "revokeSite",
    "currentNotice",
    "dismissNotice",
    "botRoutines",
    "deleteRoutine",
    "agenda",
    "moreAgenda",
    "setTaskStatus",
    "suggestionAction",
    "suggestionOutcome",
];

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

fn swatches(language: &str) -> Vec<shapes::SwatchView> {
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
                a11y: color_a11y(language, index),
            }
        })
        .collect()
}

fn routine_shape(routine: RoutineWire) -> shapes::RoutineView {
    shapes::RoutineView {
        id: routine.id,
        kind: routine.kind,
        interval_minutes: routine.interval_minutes,
        enabled: routine.enabled,
        next_run_at: routine.next_run_at.unwrap_or_default(),
    }
}

fn agenda_action_shape(action: super::api::SuggestionAction) -> shapes::AgendaAction {
    shapes::AgendaAction {
        id: action.id,
        label: action.label,
    }
}

fn agenda_item_shape(item: AgendaWireItem) -> shapes::AgendaItem {
    let (suggestion_id, item_key, body, source_kind, source_id, actions) = match item.suggestion {
        Some(suggestion) => {
            let actions = suggestion
                .actions
                .iter()
                .filter(|action| {
                    action.method == "POST"
                        && (action.id == "done" || action.id == "dismiss")
                        && action.path == format!("/api/v1/me/suggestions/{}/{}", suggestion.id, action.id)
                })
                .cloned()
                .map(agenda_action_shape)
                .collect();
            (
                suggestion.id,
                suggestion.item_key,
                suggestion.body,
                suggestion.source_kind,
                suggestion.source_id,
                actions,
            )
        }
        None => (String::new(), String::new(), String::new(), String::new(), String::new(), Vec::new()),
    };
    let can_open = match item.source.as_str() {
        "task" | "operation" | "suggestion" => !item.bot_id.is_empty(),
        "vault_request" => !item.bot_id.is_empty() && !item.request_id.is_empty(),
        "application_check" => true,
        _ => false,
    };
    let (can_finish, can_stop, can_reopen) = if item.source == "task" {
        match item.status.as_str() {
            "open" | "waiting" => (true, true, false),
            "done" | "canceled" => (false, false, true),
            _ => (false, false, false),
        }
    } else {
        (false, false, false)
    };
    shapes::AgendaItem {
        id: item.id,
        target_id: item.target_id,
        source: item.source.clone(),
        title: agenda_title(&item.source, &item.title),
        section: item.section,
        at: item.at,
        bot_id: item.bot_id,
        conversation_id: item.conversation_id,
        request_id: item.request_id,
        application_id: item.application_id,
        company: item.company,
        status: item.status,
        revision: item.revision,
        can_open,
        can_finish,
        can_stop,
        can_reopen,
        suggestion_id,
        item_key,
        body,
        source_kind,
        source_id,
        actions,
    }
}

fn agenda_section_shape(section: AgendaWireSection) -> shapes::AgendaSection {
    shapes::AgendaSection {
        section: section.section,
        items: section.items.into_iter().map(agenda_item_shape).collect(),
        next_cursor: section.next_cursor.unwrap_or_default(),
        ok: true,
        error: String::new(),
    }
}

fn agenda_data_shape(page: AgendaPage) -> shapes::AgendaData {
    shapes::AgendaData {
        loaded: true,
        failed: false,
        counts: shapes::AgendaCounts {
            needs_me: page.needs_me,
            in_progress: page.in_progress,
            done_today: page.done_today,
        },
        sections: page.sections.into_iter().map(agenda_section_shape).collect(),
    }
}

fn task_reply_shape(task: AgendaTask, unchanged: bool) -> shapes::TaskStatusReply {
    let item = AgendaWireItem {
        id: task.id.clone(),
        target_id: task.id,
        source: "task".into(),
        title: task.title,
        status: task.status,
        revision: task.revision,
        bot_id: task.bot_id,
        conversation_id: task.conversation_id,
        ..Default::default()
    };
    shapes::TaskStatusReply {
        ok: true,
        error: String::new(),
        conflict: false,
        unchanged,
        item: agenda_item_shape(item),
    }
}

fn task_failure(failure: &ApiFailure) -> shapes::TaskStatusReply {
    shapes::TaskStatusReply {
        ok: false,
        error: failure.user_message.clone().unwrap_or_default(),
        conflict: failure.status == 409,
        unchanged: false,
        item: Default::default(),
    }
}

fn bots_of(app: &App, data: Option<&Json>) -> Vec<Bot> {
    bots_of_counted(app, data).0
}

fn bots_of_counted(app: &App, data: Option<&Json>) -> (Vec<Bot>, usize) {
    let (dtos, dropped) = list_counted(data, read::bot);
    (to_bots(&dtos, zone(app)), dropped)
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
        Err(failure) if is_aborted(&failure) || (!shown && failure.kind == ErrorKind::Network) => {
            return Ok(bots_failed(false));
        }
        Err(failure) => return rethrown(failure).map(bots_failed),
    };
    if app.auth.sessions.sign_in() == asked {
        sync(app).listed = true;
    }
    let (all, dropped) = bots_of_counted(app, envelope.get("data"));
    if dropped > 0 {
        note_dropped(app, "chat", dropped);
    }
    let language = app_language(app).to_string();
    let view = home_view(&language, &all, now);
    let limit = envelope.get("limit").and_then(read::bot_limit).map(|l| limit_copy(&language, &l));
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
        company_count: with_commas(company_names(&all).len() as i64),
    }
    .to_value())
}

fn bots_failed(failed: bool) -> Value {
    shapes::BotsData {
        failed,
        push: empty_row(),
        company_count: "0".into(),
        ..Default::default()
    }
    .to_value()
}

fn search_data(app: &App, now: &Local, search: Fetched, home: Fetched) -> Result<Value, ApiFailure> {
    let language = app_language(app);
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
            row: row_view(&bot_row(language, &bot, now)),
            line: keep_hangul_words(&read::text(row, "line")),
        })
    });
    let messages: Vec<shapes::SearchMessageView> = list(data.get("messages"), |m| {
        let at = zone(app).parse(&read::text(m, "at"))?;
        let time = row_time(language, &at, now);
        let bot = read::bot_ref(m.get("bot").unwrap_or(&Json::Null));
        let done = home
            .iter()
            .find(|b| b.id == bot.id)
            .is_some_and(|b| bot_row(language, b, now).mascot.as_str() == "done");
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
            let count = total("botTotal").to_string();
            crate::shared::utils::catalog::catalog_text(language, "bot.search.botCount", &[("n", &count)])
        },
        message_title: if messages.is_empty() {
            String::new()
        } else {
            let count = total("messageTotal").to_string();
            crate::shared::utils::catalog::catalog_text(language, "bot.search.conversationCount", &[("n", &count)])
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

fn profile_data(app: &App, id: &str, detail: Fetched, home: Option<Fetched>) -> Result<Value, ApiFailure> {
    let language = app_language(app);
    let failed = |failed: bool| shapes::ProfileData { failed, ..Default::default() }.to_value();
    let detail = match detail {
        Ok(detail) => detail.unwrap_or_default(),
        Err(failure) => return rethrown(failure).map(failed),
    };
    let Some(profile) = read::bot_detail(&detail).and_then(|d| to_profile(language, &d, zone(app))) else {
        return Ok(failed(true));
    };
    let companies = home
        .and_then(|h| h.ok().flatten())
        .map(|e| company_names(&bots_of(app, e.get("data"))))
        .unwrap_or_default();
    let bot = &profile.bot;
    let posting = profile.posting.as_ref();
    let groups = profile_groups(
        language,
        &ProfileGroupsInput {
            kind: bot.kind,
            has_posting: posting.is_some(),
            deadline: posting.and_then(|p| p.deadline),
            fit_score: profile.fit_score,
            material_count: profile.material_count,
            company_count: companies.len() as f64,
            allowed_count: profile.allowed_sites.as_ref().map_or(0.0, |s| s.len() as f64),
        },
    );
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
        swatches: swatches(app_language(app)),
        companies,
    }
    .to_value())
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
    let language = app_language(app);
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
        let (status, row) = match link_result(language, &read::link_preview(&value), zone(app)) {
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
        .map(|p| posting_view(posting_row(language, p, zone(app))))
        .collect();
    Ok(shapes::NewSearchData {
        empty: rows.is_empty(),
        rows,
        ..no_search()
    }
    .to_value())
}

fn notice_data(store: &Store, got: Fetched) -> Result<Value, ApiFailure> {
    let envelope = match got {
        Ok(envelope) => envelope.unwrap_or_default(),
        Err(failure) => {
            rethrown(failure)?;
            return Ok(shapes::NoticeData::default().to_value());
        }
    };
    let dismissed = kept(store, NOTICE_SECRET);
    Ok(match visible_notice(envelope.get("data"), dismissed.as_deref()) {
        Some(notice) => shapes::NoticeData {
            shown: true,
            key: notice.key,
            title: keep_hangul_words(&notice.title),
        },
        None => shapes::NoticeData::default(),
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

fn write_reply(language: &str, got: &Fetched) -> BotReply {
    match got {
        Ok(_) => ok_bot_reply(),
        Err(failure) => bot_reply_of(language, Some(failure)),
    }
}

fn write(fetch: Fetch) -> Steps {
    Steps::new(vec![fetch], |app, _, _, got| {
        Ok(reply_value(
            got.first().map(|got| write_reply(app_language(app), got)).unwrap_or_else(ok_bot_reply),
        ))
    })
}

fn create_reply(app: &App, got: &Fetched) -> shapes::CreateReply {
    let reply = write_reply(app_language(app), got);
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

fn local(app: &App, store: &Store, now: f64) -> Local {
    app.time_zone(store).at(now)
}

fn flow(flow: impl Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(flow))))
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

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    let id = text(args, 0);
    match source {
        "botSwatches" => now_value(Value::List(swatches(app_language(app)).iter().map(ContractValue::to_value).collect())),
        "bots" => {
            let asked = app.auth.sessions.sign_in();
            flow(DropLog::new(Steps::new(vec![get_bots().whole()], move |app, store, now, mut got| {
                let now = local(app, store, now);
                bots_data(app, &now, got.remove(0), asked)
            })))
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
                Steps::new(vec![search_bots(&query).whole(), get_bots().whole()], |app, store, now, mut got| {
                    let home = if got.len() > 1 { got.remove(1) } else { Ok(None) };
                    search_data(app, &local(app, store, now), got.remove(0), home)
                })
                .parallel(),
            )
        }
        "botProfile" => {
            if id.is_empty() {
                return now_value(shapes::ProfileData::default().to_value());
            }
            let mut fetches = vec![get_bot(&id).or_stop()];
            if id == "push" {
                fetches.push(get_bots().whole());
            }
            flow(
                Steps::new(fetches, move |app, store, _, mut got| {
                    let _ = app.time_zone(store);
                    let home = (got.len() > 1).then(|| got.remove(1));
                    profile_data(app, &id, got.remove(0), home)
                })
                .parallel(),
            )
        }
        "botLimitTitles" => {
            let ids: Vec<String> = id.split(',').filter(|i| !i.is_empty()).map(str::to_string).collect();
            let fetches = ids.iter().map(|i| get_bot(i)).collect();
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
                                .and_then(|d| to_profile(app_language(app), &d, zone(app)))
                                .and_then(|p| p.posting.map(|p| p.title))
                                .unwrap_or_default(),
                        })
                        .collect();
                    Ok(shapes::LimitTitles { rows }.to_value())
                })
                .parallel(),
            )
        }
        "newSearch" => {
            let query = js_trim(&id).to_string();
            if query.is_empty() {
                return now_value(no_search().to_value());
            }
            let url = as_link(&query);
            let link = url.is_some();
            let fetch = match url {
                Some(url) => post_link_preview(&url),
                None => search_postings(&query).whole(),
            };
            flow(Steps::new(vec![fetch], move |app, store, _, mut got| {
                let _ = app.time_zone(store);
                new_search_data(app, link, got.remove(0))
            }))
        }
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
            flow(Steps::new(vec![patch_bot(&id, body)], move |app, store, _, got| {
                let _ = app.time_zone(store);
                let got = &got[0];
                if let Ok(Some(bot)) = got {
                    let revision = read::number(bot, "revision");
                    sync(app).revisions.insert(id, revision);
                }
                Ok(reply_value(write_reply(app_language(app), got)))
            }))
        }
        "deleteBot" => flow(write(delete_bot(&id))),
        "botRoutines" => flow(Steps::new(vec![get_routines(&id)], |_, _, _, mut got| {
            let items = match got.remove(0) {
                Ok(Some(body)) => read_routines(&body).into_iter().map(routine_shape).collect(),
                _ => Vec::new(),
            };
            Ok(shapes::BotRoutines {
                loaded: true,
                error: String::new(),
                items,
            }
            .to_value())
        })),
        "deleteRoutine" => flow(write(delete_routine(&id))),
        "markBotRead" => flow(write(post_bot_read(&id))),
        "revokeSite" => flow(write(delete_site_grant(&id, &text(args, 1)))),
        "currentNotice" => flow(Steps::new(vec![get_notice().whole()], |_, store, _, mut got| notice_data(store, got.remove(0)))),
        "dismissNotice" => {
            if !id.is_empty() {
                let _ = store.set(NOTICE_SECRET, &id);
            }
            now_value(reply_value(ok_bot_reply()))
        }
        "createBot" => flow(Steps::new(vec![post_bot(&id, &text(args, 1))], |app, store, _, got| {
            let _ = app.time_zone(store);
            Ok(create_reply(app, &got[0]).to_value())
        })),
        "createBotConsented" => {
            let opened = app.bots.form_opens;
            let reference = args.get(2).and_then(Value::as_bool).unwrap_or_default();
            let fetches = vec![
                put_consents(true, reference).or_stop(),
                allow_read_files().or_stop(),
                post_bot(&id, &text(args, 1)),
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
                if got[0].is_ok() {
                    app.gate.clear_consent();
                }
                let reply = create_reply(app, &got[2]);
                if !reply.ok && reply.code != CONSENT_REQUIRED_CODE && opened == app.bots.form_opens {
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
        "agenda" => {
            let tab = {
                let tab = text(args, 0);
                if tab.is_empty() {
                    "all".to_string()
                } else {
                    tab
                }
            };
            let cursor = text(args, 1);
            flow(DropLog::new(Steps::new(vec![get_agenda(&tab, &cursor)], move |app, _, _, mut got| {
                match got.remove(0) {
                    Ok(Some(data)) => match agenda_page(&data) {
                        Some((page, dropped)) => {
                            if dropped > 0 {
                                note_dropped(app, "chat", dropped);
                            }
                            Ok(agenda_data_shape(page).to_value())
                        }
                        None => Err(malformed_failure(200)),
                    },
                    Ok(None) => Err(malformed_failure(200)),
                    Err(_) => Ok(shapes::AgendaData {
                        loaded: false,
                        failed: true,
                        ..Default::default()
                    }
                    .to_value()),
                }
            })))
        }
        "moreAgenda" => {
            let section = text(args, 0);
            let cursor = text(args, 1);
            let wanted = section.clone();
            flow(DropLog::new(Steps::new(vec![get_agenda(&section, &cursor)], move |app, _, _, mut got| {
                let reply = match got.remove(0) {
                    Ok(Some(data)) => match agenda_page(&data) {
                        Some((page, dropped)) => {
                            if dropped > 0 {
                                note_dropped(app, "chat", dropped);
                            }
                            page.sections
                                .into_iter()
                                .find(|item| item.section == wanted)
                                .map(agenda_section_shape)
                                .unwrap_or_else(|| shapes::AgendaSection {
                                    section: wanted.clone(),
                                    ok: true,
                                    ..Default::default()
                                })
                        }
                        None => shapes::AgendaSection {
                            section: wanted.clone(),
                            ok: false,
                            ..Default::default()
                        },
                    },
                    Ok(None) => shapes::AgendaSection {
                        section: wanted.clone(),
                        ok: false,
                        ..Default::default()
                    },
                    Err(failure) => shapes::AgendaSection {
                        section: wanted.clone(),
                        ok: false,
                        error: failure.user_message.clone().unwrap_or_default(),
                        ..Default::default()
                    },
                };
                Ok(reply.to_value())
            })))
        }
        "setTaskStatus" => {
            let id = text(args, 0);
            let status = text(args, 1);
            let revision = number(args, 2);
            if id.is_empty() || !["open", "done", "canceled"].contains(&status.as_str()) {
                return now_value(
                    shapes::TaskStatusReply {
                        ok: false,
                        ..Default::default()
                    }
                    .to_value(),
                );
            }
            flow(Steps::new(vec![post_task_status(&id, &status, revision)], move |_, _, _, mut got| {
                let reply = match got.remove(0) {
                    Ok(Some(data)) => match task_status(&data) {
                        Some(parsed) => task_reply_shape(parsed.task, parsed.unchanged),
                        None => shapes::TaskStatusReply {
                            ok: false,
                            ..Default::default()
                        },
                    },
                    Ok(None) => shapes::TaskStatusReply {
                        ok: false,
                        ..Default::default()
                    },
                    Err(failure) => task_failure(&failure),
                };
                Ok(reply.to_value())
            }))
        }
        "suggestionAction" => {
            let id = text(args, 0);
            let action = text(args, 1);
            if id.is_empty() || (action != "done" && action != "dismiss") {
                return now_value(
                    shapes::SuggestionReply {
                        ok: false,
                        error: String::new(),
                    }
                    .to_value(),
                );
            }
            flow(Steps::new(vec![post_suggestion_action(&id, &action)], move |_, _, _, mut got| {
                let reply = match got.remove(0) {
                    Ok(_) => shapes::SuggestionReply {
                        ok: true,
                        error: String::new(),
                    },
                    Err(failure) => shapes::SuggestionReply {
                        ok: false,
                        error: failure.user_message.clone().unwrap_or_default(),
                    },
                };
                Ok(reply.to_value())
            }))
        }
        "suggestionOutcome" => {
            let id = text(args, 0);
            let item_key = text(args, 1);
            let outcome = text(args, 2);
            if id.is_empty() || item_key.is_empty() || !["started", "accepted", "dismissed"].contains(&outcome.as_str()) {
                return now_value(
                    shapes::SuggestionReply {
                        ok: false,
                        error: String::new(),
                    }
                    .to_value(),
                );
            }
            let key = format!("{id}:{outcome}");
            flow(Steps::new(
                vec![post_suggestion_outcome(&item_key, &outcome, &key)],
                move |app, _, _, mut got| {
                    let reply = match got.remove(0) {
                        Ok(_) => shapes::SuggestionReply {
                            ok: true,
                            error: String::new(),
                        },
                        Err(failure) => {
                            app.log(format!("suggestion outcome {outcome} failed: {}", failure.log_reason()));
                            shapes::SuggestionReply {
                                ok: false,
                                error: String::new(),
                            }
                        }
                    };
                    Ok(reply.to_value())
                },
            ))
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
