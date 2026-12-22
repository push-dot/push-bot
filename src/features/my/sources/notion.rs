use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_runner::{Store, Value};
use serde_json::{json, Value as Json};

use super::consent::consent_is_current;
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::my::api::{get_notion_connect, get_notion_pages_next, notion_integration, put_notion_pages_next};
use crate::features::my::{ago_text_in, consent_version_is_current, CONNECTION_CONSENT_NEEDED_TEXT, CONNECTION_CONSENT_REQUIRED, CONNECTION_CONSENT_TEXT};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{malformed_failure, ApiFailure};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::Zone;

pub const CALLBACK: &str = "push://integrations/notion/callback";
pub const CONNECT_FAILED: &str = "my.notion.connectFailed";
pub const CONNECT_CANCELLED: &str = "my.notion.connectCancelled";
pub const DISCONNECT_FAILED: &str = "my.notion.disconnectFailed";
pub const IMPORT_FAILED: &str = "my.notion.importFailed";
pub const SEARCH_FAILED: &str = "my.notion.searchFailed";
pub const DELETE_FAILED: &str = "my.notion.deleteFailed";
pub const TOO_MANY: &str = "my.notion.tooMany";
pub const RECONNECT_REQUIRED: &str = "NOTION_RECONNECT_REQUIRED";
pub const MAX_PAGES: usize = 100;
pub const IMPORT_GUARD_MS: f64 = 120_000.0;

fn text(v: &Json, key: &str) -> String {
    v.get(key).and_then(Json::as_str).unwrap_or_default().to_string()
}

fn reply(ok: bool, error: &str) -> Value {
    shapes::ReplyShapes { ok, error: error.into() }.to_value()
}

fn done(app: &App, ok: bool, error_key: &str) -> Next {
    let error = if error_key.is_empty() { String::new() } else { app_text(app, error_key, &[]) };
    Next::Done(Reply::Answer(Ok(reply(ok, &error))))
}

fn connect_failed(app: &App, failure: &ApiFailure) -> Next {
    if failure.code == CONNECTION_CONSENT_REQUIRED {
        let key = if consent_is_current(failure) {
            CONNECTION_CONSENT_NEEDED_TEXT
        } else {
            CONNECTION_CONSENT_TEXT
        };
        let error = catalog_text(&app.language, key, &[]);
        Next::Done(Reply::Answer(Ok(reply(false, &error))))
    } else {
        done(app, false, CONNECT_FAILED)
    }
}

fn query_param(callback: &str, name: &str) -> Option<String> {
    url::Url::parse(callback)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
}

pub fn normalize_id(id: &str) -> String {
    id.replace('-', "").to_lowercase()
}

fn failure_text(language: &str, failure: &ApiFailure, fallback_key: &str) -> (String, bool, bool) {
    let consent = failure.code == CONNECTION_CONSENT_REQUIRED;
    let reconnect = !consent && failure.code == RECONNECT_REQUIRED;
    let to_connections = !consent && (failure.code == "FEATURE_DISABLED" || failure.code == "NOT_CONNECTED");
    let message = if consent {
        let key = if consent_is_current(failure) {
            CONNECTION_CONSENT_NEEDED_TEXT
        } else {
            CONNECTION_CONSENT_TEXT
        };
        catalog_text(language, key, &[])
    } else {
        failure.user_message.clone().unwrap_or_else(|| catalog_text(language, fallback_key, &[]))
    };
    (message, reconnect, to_connections)
}

pub fn integration_value(got: Fetched) -> Result<Value, ApiFailure> {
    let mut value = shapes::NotionConnection {
        enabled: false,
        connected: false,
        needs_reauth: false,
        page_ids: Vec::new(),
        consent_required: false,
        consent_version: String::new(),
        consent_current: false,
    };
    match got {
        Ok(Some(body)) => {
            let wire = notion_integration(&body);
            value.enabled = wire.enabled;
            value.connected = wire.connected;
            value.needs_reauth = wire.needs_reauth;
            value.page_ids = wire.page_ids;
            value.consent_required = wire.consent_required;
            value.consent_version = wire.consent_version;
            value.consent_current = wire.consent_required && consent_version_is_current(&value.consent_version);
            Ok(value.to_value())
        }
        Ok(None) => Ok(value.to_value()),
        Err(failure) if failure.status == 404 => Ok(value.to_value()),
        Err(failure) => Err(failure),
    }
}

fn page_row(v: &Json, language: &str, now: f64, zone: Zone) -> Option<shapes::NotionPageRow> {
    let id = v.get("id")?.as_str()?.to_string();
    if id.is_empty() {
        return None;
    }
    let last_edited_at = text(v, "lastEditedAt");
    let edited = if last_edited_at.is_empty() {
        String::new()
    } else {
        ago_text_in(language, &last_edited_at, now, zone)
    };
    Some(shapes::NotionPageRow {
        key: normalize_id(&id),
        id,
        title: text(v, "title"),
        untitled: v.get("untitled").and_then(Json::as_bool).unwrap_or_default(),
        edited,
        last_edited_at,
        picked: v.get("picked").and_then(Json::as_bool).unwrap_or_default(),
        source_id: v.get("sourceId").and_then(Json::as_str).unwrap_or_default().to_string(),
        url: v.get("url").and_then(Json::as_str).unwrap_or_default().to_string(),
    })
}

pub fn search_value(app: &App, zone: Zone, now: f64, seq: u64, append: bool, stale: bool, got: Fetched) -> Value {
    let mut value = shapes::NotionSearchReply {
        ok: false,
        error: String::new(),
        reconnect: false,
        to_connections: false,
        seq: seq as f64,
        stale,
        append,
        pages: Vec::new(),
        has_more: false,
        next_cursor: String::new(),
    };
    match got {
        Ok(Some(body)) => match body.get("data").and_then(Json::as_array) {
            Some(rows) => {
                let page = body.get("page");
                value.ok = true;
                value.pages = rows.iter().filter_map(|row| page_row(row, &app.language, now, zone)).collect();
                value.has_more = page.and_then(|p| p.get("hasMore")).and_then(Json::as_bool).unwrap_or_default();
                value.next_cursor = page.and_then(|p| p.get("nextCursor")).and_then(Json::as_str).unwrap_or_default().to_string();
            }
            None => value.error = app_text(app, SEARCH_FAILED, &[]),
        },
        Ok(None) => value.ok = true,
        Err(failure) => {
            let (error, reconnect, to_connections) = failure_text(&app.language, &failure, SEARCH_FAILED);
            value.error = error;
            value.reconnect = reconnect;
            value.to_connections = to_connections;
        }
    }
    value.to_value()
}

pub fn import_row(language: &str, page_id: &str, key: &str, got: Fetched) -> Value {
    let mut value = shapes::NotionImportRow {
        page_id: page_id.into(),
        ok: false,
        error: String::new(),
        reconnect: false,
        to_connections: false,
        skipped: false,
        source_id: String::new(),
        title: String::new(),
        text: String::new(),
        key: key.into(),
    };
    match got {
        Ok(Some(body)) => {
            value.ok = true;
            value.source_id = text(&body, "sourceId");
            value.title = text(&body, "title");
            value.text = text(&body, "text");
        }
        Ok(None) => value.ok = true,
        Err(failure) => {
            let (error, reconnect, to_connections) = failure_text(language, &failure, IMPORT_FAILED);
            value.error = error;
            value.reconnect = reconnect;
            value.to_connections = to_connections;
        }
    }
    value.to_value()
}

pub struct NotionImportPage {
    page_id: String,
    steps: Steps,
}

impl NotionImportPage {
    pub fn new(page_id: String, steps: Steps) -> NotionImportPage {
        NotionImportPage { page_id, steps }
    }
}

impl Flow for NotionImportPage {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let next = self.steps.step(app, store, now, got);
        if matches!(&next, Next::Done(_)) {
            app.notion_importing.retain(|(id, _)| id != &self.page_id);
        }
        next
    }

    fn cancel(&mut self, app: &mut App) {
        self.steps.cancel(app);
    }
}

pub fn disconnect_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply(true, ""),
        Err(_) => reply(false, &catalog_text(language, DISCONNECT_FAILED, &[])),
    }
}

pub fn delete_page_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply(true, ""),
        Err(failure) => {
            let (error, _, _) = failure_text(language, &failure, DELETE_FAILED);
            reply(false, &error)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Start,
    Authorizing,
    Done,
}

#[derive(Debug)]
pub struct NotionConnect {
    step: Step,
    state: String,
}

impl NotionConnect {
    pub fn new() -> NotionConnect {
        NotionConnect {
            step: Step::Start,
            state: String::new(),
        }
    }
}

impl Flow for NotionConnect {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, Step::Done) {
            Step::Start => {
                self.step = Step::Authorizing;
                get_notion_connect()
            }
            Step::Authorizing => match got {
                Got::Api(result) => match data_of(Got::Api(result)) {
                    Ok(Some(body)) => {
                        let url = text(&body, "authorizationUrl");
                        let state = text(&body, "state");
                        if url.is_empty() || state.is_empty() {
                            return done(app, false, CONNECT_FAILED);
                        }
                        self.state = state.clone();
                        self.step = Step::Authorizing;
                        Next::Need(Need::Native(open_auth_session(&url, CALLBACK, &state, false)))
                    }
                    Ok(None) => done(app, false, CONNECT_FAILED),
                    Err(failure) => connect_failed(app, &failure),
                },
                Got::Native(outcome) => match auth_reply(&outcome) {
                    Ok(callback) => {
                        let state = query_param(&callback, "state");
                        if state.as_deref() != Some(self.state.as_str()) {
                            return done(app, false, CONNECT_FAILED);
                        }
                        match query_param(&callback, "status").as_deref() {
                            Some("connected") => done(app, true, ""),
                            Some("error") => match query_param(&callback, "reason").as_deref() {
                                Some("authorization_denied") => done(app, false, CONNECT_CANCELLED),
                                _ => done(app, false, CONNECT_FAILED),
                            },
                            _ => done(app, false, CONNECT_FAILED),
                        }
                    }
                    Err((499, _)) => done(app, false, ""),
                    Err(_) => done(app, false, CONNECT_FAILED),
                },
                _ => done(app, false, CONNECT_FAILED),
            },
            Step::Done => done(app, false, CONNECT_FAILED),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SaveStep {
    Start,
    Put,
    Done,
}

#[derive(Debug)]
pub struct NotionSavePages {
    step: SaveStep,
    pages: Vec<String>,
    removed: Vec<String>,
    union: Vec<String>,
}

impl NotionSavePages {
    pub fn new(pages: Vec<String>, removed: Vec<String>) -> NotionSavePages {
        NotionSavePages {
            step: SaveStep::Start,
            pages,
            removed,
            union: Vec::new(),
        }
    }

    fn finish(&self, app: &App, ok: bool, error: String, reconnect: bool, to_connections: bool, too_many: bool) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::NotionSaveReply {
            ok,
            error,
            reconnect,
            to_connections,
            too_many,
            page_ids: self.union.clone(),
        }
        .to_value())))
    }

    fn failed(&self, app: &App, failure: &ApiFailure) -> Next {
        let (error, reconnect, to_connections) = failure_text(&app.language, failure, IMPORT_FAILED);
        self.finish(app, false, error, reconnect, to_connections, false)
    }
}

impl Flow for NotionSavePages {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match self.step {
            SaveStep::Start => {
                self.step = SaveStep::Put;
                get_notion_pages_next()
            }
            SaveStep::Put => {
                let existing = match data_of(got) {
                    Ok(Some(body)) => body
                        .get("pageIds")
                        .and_then(Json::as_array)
                        .filter(|ids| ids.iter().all(Json::is_string))
                        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect::<Vec<String>>()),
                    Ok(None) => None,
                    Err(failure) => {
                        self.step = SaveStep::Done;
                        return self.failed(app, &failure);
                    }
                };
                let Some(existing) = existing else {
                    self.step = SaveStep::Done;
                    return self.failed(app, &malformed_failure(200));
                };
                let removed: Vec<String> = self.removed.iter().map(|id| normalize_id(id)).collect();
                let mut union: Vec<String> = existing.into_iter().filter(|id| !removed.contains(&normalize_id(id))).collect();
                let mut seen: Vec<String> = union.iter().map(|id| normalize_id(id)).collect();
                for id in &self.pages {
                    let key = normalize_id(id);
                    if !seen.contains(&key) {
                        seen.push(key);
                        union.push(id.clone());
                    }
                }
                self.union = union;
                if self.union.len() > MAX_PAGES {
                    self.step = SaveStep::Done;
                    let error = app_text(app, TOO_MANY, &[]);
                    return self.finish(app, false, error, false, false, true);
                }
                self.step = SaveStep::Done;
                put_notion_pages_next(&self.union)
            }
            SaveStep::Done => match data_of(got) {
                Ok(Some(body)) => {
                    if let Some(ids) = body.get("pageIds").and_then(Json::as_array) {
                        self.union = ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect();
                    }
                    self.finish(app, true, String::new(), false, false, false)
                }
                Ok(None) => self.finish(app, true, String::new(), false, false, false),
                Err(failure) => self.failed(app, &failure),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Response};
    use serde_json::json;

    use super::*;
    use crate::app::runtime::Start;
    use crate::app::world::{World, BASE};
    use crate::shared::api::errors::failure_from;
    use crate::shared::testing::reply;

    fn callback(status: u16, body: &str) -> Outcome {
        Outcome::Response(Response {
            status,
            headers: vec![],
            body: body.as_bytes().to_vec(),
        })
    }

    fn reply_parts(reply: Reply) -> (bool, String) {
        match reply {
            Reply::Answer(Ok(value)) => {
                let parsed = shapes::ReplyShapes::from_value(&value).unwrap();
                (parsed.ok, parsed.error)
            }
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    #[test]
    fn a_missing_or_unplanned_status_route_hides_notion() {
        let missing = shapes::NotionConnection::from_value(&integration_value(Ok(None)).unwrap()).unwrap();
        assert!(!missing.enabled);
        let failure = failure_from(404, Some(&json!({ "error": { "code": "NOT_FOUND" } })), "");
        let hidden = shapes::NotionConnection::from_value(&integration_value(Err(failure)).unwrap()).unwrap();
        assert!(!hidden.enabled);
        assert!(!hidden.connected);
    }

    #[test]
    fn a_failed_status_read_is_not_hidden_as_disabled() {
        let failure = failure_from(500, Some(&json!({ "error": { "code": "INTERNAL" } })), "");
        assert!(integration_value(Err(failure)).is_err());
    }

    #[test]
    fn the_status_carries_needs_reauth_and_the_picked_pages() {
        let body = json!({ "enabled": true, "connected": false, "needsReauth": true, "pageIds": ["a", "b"] });
        let status = shapes::NotionConnection::from_value(&integration_value(Ok(Some(body))).unwrap()).unwrap();
        assert!(status.enabled);
        assert!(!status.connected);
        assert!(status.needs_reauth);
        assert_eq!(status.page_ids, ["a", "b"]);
    }

    #[test]
    fn connect_opens_the_notion_callback_and_reads_connected() {
        let url = "https://api.notion.com/v1/oauth/authorize?client_id=n&state=s1";
        let mut world = World::new(&crate::app::world::signed_in(), move |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/connect" {
                Some(reply(200, json!({ "data": { "authorizationUrl": url, "state": "s1", "expiresAt": "x" } })))
            } else if r.is_auth() {
                Some(callback(200, "push://integrations/notion/callback?status=connected&state=s1"))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let (ok, error) = reply_parts(world.run(NotionConnect::new()));
        assert!(ok, "{error}");
        assert_eq!(world.paths(), ["GET /integrations/notion/connect", "POST exact-auth:"]);
        let auth: Json = world.calls[1].body.clone();
        assert_eq!(auth["url"], url);
        assert_eq!(auth["callback"], CALLBACK);
        assert_eq!(auth["state"], "s1");
    }

    fn connect_reply(url: &str) -> (bool, String) {
        let url = url.to_string();
        let mut world = World::new(&crate::app::world::signed_in(), move |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/connect" {
                Some(reply(
                    200,
                    json!({ "data": { "authorizationUrl": "https://api.notion.com/v1/oauth/authorize", "state": "s1", "expiresAt": "x" } }),
                ))
            } else if r.is_auth() {
                Some(callback(200, &url))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        reply_parts(world.run(NotionConnect::new()))
    }

    #[test]
    fn callback_errors_map_cancel_exchange_and_unknown_reasons() {
        assert_eq!(
            connect_reply("push://integrations/notion/callback?status=error&reason=authorization_denied&state=s1"),
            (false, "Notion 연결을 취소했어요. 다시 시도할 수 있어요".into())
        );
        assert_eq!(
            connect_reply("push://integrations/notion/callback?status=error&reason=exchange_failed&state=s1"),
            (false, "Notion을 연결하지 못했어요. 잠시 뒤에 다시 해 주세요.".into())
        );
        assert_eq!(
            connect_reply("push://integrations/notion/callback?status=error&reason=something_new&state=s1"),
            (false, "Notion을 연결하지 못했어요. 잠시 뒤에 다시 해 주세요.".into())
        );
    }

    #[test]
    fn a_callback_error_with_a_wrong_or_missing_state_is_a_normal_connect_failure() {
        assert_eq!(
            connect_reply("push://integrations/notion/callback?status=error&reason=authorization_denied&state=other"),
            (false, "Notion을 연결하지 못했어요. 잠시 뒤에 다시 해 주세요.".into())
        );
        assert_eq!(
            connect_reply("push://integrations/notion/callback?status=error&reason=authorization_denied"),
            (false, "Notion을 연결하지 못했어요. 잠시 뒤에 다시 해 주세요.".into())
        );
    }

    #[test]
    fn a_cancelled_or_mismatched_callback_does_not_connect() {
        let mut cancelled = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            if r.is_auth() {
                Some(callback(499, "cancelled"))
            } else {
                Some(reply(
                    200,
                    json!({ "data": { "authorizationUrl": "https://api.notion.com/v1/oauth/authorize", "state": "s1", "expiresAt": "x" } }),
                ))
            }
        });
        let (ok, _) = reply_parts(cancelled.run(NotionConnect::new()));
        assert!(!ok);

        let mut mismatched = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            if r.is_auth() {
                Some(callback(200, "push://integrations/notion/callback?status=connected&state=other"))
            } else {
                Some(reply(
                    200,
                    json!({ "data": { "authorizationUrl": "https://api.notion.com/v1/oauth/authorize", "state": "s1", "expiresAt": "x" } }),
                ))
            }
        });
        let (ok, _) = reply_parts(mismatched.run(NotionConnect::new()));
        assert!(!ok);
    }

    #[test]
    fn disconnect_uses_the_contract_route() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion" && r.method == "DELETE" {
                Some(reply(204, json!(null)))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let flow = match crate::features::my::sources::start(&mut world.app, &mut world.store, "notionDisconnect", &[])
            .unwrap()
            .unwrap()
        {
            Start::Flow(flow) => flow,
            _ => panic!("disconnect is a flow"),
        };
        let (ok, error) = reply_parts(world.run(crate::app::kit::Boxed(flow)));
        assert!(ok, "{error}");
        assert_eq!(world.paths(), ["DELETE /integrations/notion"]);
    }

    fn search_flow(world: &mut World, q: &str, cursor: &str, append: bool) -> Box<dyn Flow> {
        match crate::features::my::sources::start(
            &mut world.app,
            &mut world.store,
            "notionSearch",
            &[Value::str(q), Value::str(cursor), Value::Bool(append)],
        )
        .unwrap()
        .unwrap()
        {
            Start::Flow(flow) => flow,
            _ => panic!("search is a flow"),
        }
    }

    fn search_reply(reply: Reply) -> shapes::NotionSearchReply {
        match reply {
            Reply::Answer(Ok(value)) => shapes::NotionSearchReply::from_value(&value).unwrap(),
            other => panic!("expected a search answer, got {other:?}"),
        }
    }

    #[test]
    fn a_late_search_answer_is_stale_and_ids_compare_without_hyphens() {
        let body = json!({"data": [{
            "id": "ABCD-1234",
            "title": "제목 없음",
            "untitled": true,
            "url": null,
            "lastEditedAt": "2026-12-20T00:00:00Z",
            "picked": true,
            "sourceId": null
        }], "page": {"hasMore": true, "nextCursor": "next"}});
        let mut world = World::new(&crate::app::world::signed_in(), move |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path.starts_with("/integrations/notion/search") {
                Some(reply(200, body.clone()))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND" } })))
            }
        });
        let first_flow = search_flow(&mut world, "a", "", false);
        let first = world.spawn_boxed(first_flow);
        let second_flow = search_flow(&mut world, "ab", "", false);
        let second = world.spawn_boxed(second_flow);
        world.settle();
        let first = search_reply(world.done.remove(&first).unwrap());
        let second = search_reply(world.done.remove(&second).unwrap());
        assert!(first.stale);
        assert!(!second.stale);
        assert_eq!(second.pages[0].key, "abcd1234");
        assert_eq!(second.pages[0].id, "ABCD-1234");
        assert!(second.pages[0].untitled);
        assert!(second.pages[0].picked);
        assert!(second.has_more);
        assert_eq!(second.next_cursor, "next");
        assert_eq!(
            world.paths(),
            ["GET /integrations/notion/search?limit=50&q=a", "GET /integrations/notion/search?limit=50&q=ab"]
        );
    }

    fn import_route(existing: Json, on_import: impl Fn(&str) -> Outcome + 'static) -> impl FnMut(&exact_runner::Request) -> Option<Outcome> {
        move |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/pages" && r.method == "GET" {
                Some(reply(200, json!({ "data": { "pageIds": existing } })))
            } else if path == "/integrations/notion/pages" && r.method == "PUT" {
                let body: Json = serde_json::from_slice(&r.body).unwrap_or_default();
                Some(reply(200, json!({ "data": { "pageIds": body["pageIds"] } })))
            } else if path == "/integrations/notion/import" {
                let body: Json = serde_json::from_slice(&r.body).unwrap_or_default();
                Some(on_import(body["pageId"].as_str().unwrap_or_default()))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND" } })))
            }
        }
    }

    fn run_source(world: &mut World, source: &str, args: &[Value]) -> Value {
        let flow = match crate::features::my::sources::start(&mut world.app, &mut world.store, source, args)
            .unwrap()
            .unwrap()
        {
            Start::Flow(flow) => flow,
            _ => panic!("{source} is a flow"),
        };
        match world.run(crate::app::kit::Boxed(flow)) {
            Reply::Answer(Ok(value)) => value,
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    fn run_save(world: &mut World, pages: &[&str], removed: &[&str]) -> shapes::NotionSaveReply {
        let args = [
            Value::List(pages.iter().map(|id| Value::str(*id)).collect()),
            Value::List(removed.iter().map(|id| Value::str(*id)).collect()),
        ];
        shapes::NotionSaveReply::from_value(&run_source(world, "notionSavePages", &args)).unwrap()
    }

    fn run_import_row(world: &mut World, page: &str, key: &str) -> shapes::NotionImportRow {
        let value = run_source(world, "notionImportPage", &[Value::str(page), Value::str(key)]);
        shapes::NotionImportRow::from_value(&value).unwrap()
    }

    fn header(call: &crate::app::world::Call, name: &str) -> Option<String> {
        call.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }

    #[test]
    fn the_put_keeps_unseen_picks_and_compares_ids_without_hyphens() {
        let existing = "11111111-1111-1111-1111-111111111111";
        let mut world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([existing]), |_| {
                reply(200, json!({ "data": { "sourceId": "s", "title": "t", "text": "x" } }))
            }),
        );
        let saved = run_save(&mut world, &["11111111111111111111111111111111", "22222222-2222-2222-2222-222222222222"], &[]);
        let expected = json!([existing, "22222222-2222-2222-2222-222222222222"]);
        let put = world.calls.iter().find(|call| call.method == "PUT").expect("put");
        assert_eq!(put.body["pageIds"], expected);
        assert_eq!(json!(saved.page_ids), expected);
    }

    #[test]
    fn the_put_drops_only_the_unpicked_pages_the_screen_names() {
        let mut world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!(["a", "b"]), |_| reply(200, json!({ "data": {} }))),
        );
        let saved = run_save(&mut world, &[], &["A"]);
        assert_eq!(saved.page_ids, ["b"]);

        let mut hyphenated = World::new(
            &crate::app::world::signed_in(),
            import_route(json!(["ABCD-1"]), |_| reply(200, json!({ "data": {} }))),
        );
        let saved = run_save(&mut hyphenated, &[], &["abcd1"]);
        assert!(saved.page_ids.is_empty());
    }

    #[test]
    fn more_than_one_hundred_pages_is_not_sent() {
        let existing: Vec<String> = (0..100).map(|n| format!("id-{n}")).collect();
        let mut world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!(existing), |_| reply(200, json!({ "data": {} }))),
        );
        let saved = run_save(&mut world, &["new-page"], &[]);
        assert!(saved.too_many);
        assert!(!saved.ok);
        assert_eq!(saved.error, "페이지는 100개까지 고를 수 있어요.");
        assert!(!world.paths().iter().any(|path| path.starts_with("PUT") || path.starts_with("POST")));
    }

    #[test]
    fn a_disabled_feature_stops_saving_and_points_back_to_connections() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/pages" && r.method == "GET" {
                Some(reply(
                    403,
                    json!({ "error": { "code": "FEATURE_DISABLED", "message": "x", "userMessage": "Notion이 꺼져 있어요" } }),
                ))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND" } })))
            }
        });
        let saved = run_save(&mut world, &["p1"], &[]);
        assert!(!saved.ok);
        assert!(saved.to_connections);
        assert_eq!(saved.error, "Notion이 꺼져 있어요");
        assert!(!world.paths().iter().any(|path| path.starts_with("PUT")));
    }

    #[test]
    fn a_selection_read_without_a_page_id_list_fails_without_replacing_it() {
        for data in [
            json!({}),
            json!({ "pageIds": null }),
            json!({ "pageIds": "p1" }),
            json!({ "pageIds": ["p1", 2] }),
        ] {
            let body = data.clone();
            let mut world = World::new(&crate::app::world::signed_in(), move |r: &exact_runner::Request| {
                let path = r.url.replace(BASE, "");
                if path == "/integrations/notion/pages" && r.method == "GET" {
                    Some(reply(200, json!({ "data": body.clone() })))
                } else {
                    Some(reply(200, json!({ "data": { "pageIds": [] } })))
                }
            });
            let saved = run_save(&mut world, &["p1"], &[]);
            assert!(!saved.ok, "{data}");
            assert_eq!(saved.error, "Notion 페이지를 가져오지 못했어요.", "{data}");
            assert!(!world.paths().iter().any(|path| path.starts_with("PUT")), "{data}");
        }

        let mut empty = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/pages" && r.method == "GET" {
                Some(reply(204, json!(null)))
            } else {
                Some(reply(200, json!({ "data": { "pageIds": [] } })))
            }
        });
        let saved = run_save(&mut empty, &["p1"], &[]);
        assert!(!saved.ok);
        assert_eq!(saved.error, "Notion 페이지를 가져오지 못했어요.");
        assert!(!empty.paths().iter().any(|path| path.starts_with("PUT")));

        let mut valid = World::new(&crate::app::world::signed_in(), import_route(json!([]), |_| reply(200, json!({ "data": {} }))));
        let saved = run_save(&mut valid, &["p1"], &[]);
        assert!(saved.ok);
        assert_eq!(saved.page_ids, ["p1"]);
        assert!(valid.paths().iter().any(|path| path.starts_with("PUT")));
    }

    #[test]
    fn each_import_row_reports_its_own_result() {
        let mut world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |page| match page {
                "p1" => reply(500, json!({ "error": { "code": "INTERNAL", "message": "x" } })),
                _ => reply(200, json!({ "data": { "sourceId": format!("src-{page}"), "title": page, "text": "x" } })),
            }),
        );
        let failed = run_import_row(&mut world, "p1", "");
        assert!(!failed.ok);
        assert!(!failed.reconnect);
        assert!(!failed.to_connections);
        assert_eq!(failed.error, "Notion 페이지를 가져오지 못했어요.");
        let ok = run_import_row(&mut world, "p2", "");
        assert!(ok.ok);
        assert_eq!(ok.source_id, "src-p2");
    }

    #[test]
    fn reconnect_and_provider_errors_are_classified_for_the_row() {
        let mut reconnect = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |_| {
                reply(
                    409,
                    json!({ "error": { "code": "NOTION_RECONNECT_REQUIRED", "message": "x", "userMessage": "Notion을 다시 연결해 주세요" } }),
                )
            }),
        );
        let row = run_import_row(&mut reconnect, "p1", "");
        assert!(row.reconnect);
        assert!(!row.to_connections);
        assert_eq!(row.error, "Notion을 다시 연결해 주세요");

        let mut not_connected = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |_| reply(403, json!({ "error": { "code": "NOT_CONNECTED", "message": "x" } }))),
        );
        let row = run_import_row(&mut not_connected, "p1", "");
        assert!(row.to_connections);
        assert!(!row.reconnect);

        let mut provider = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |_| reply(502, json!({ "error": { "code": "PROVIDER_ERROR", "message": "x" } }))),
        );
        let row = run_import_row(&mut provider, "p1", "");
        assert!(!row.ok);
        assert!(!row.reconnect);
        assert!(!row.to_connections);
    }

    #[test]
    fn retrying_the_same_page_reuses_its_key_and_reimport_makes_a_new_one() {
        let mut first_world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |_| reply(200, json!({ "data": { "sourceId": "s", "title": "t", "text": "x" } }))),
        );
        let first = run_import_row(&mut first_world, "p1", "");
        assert!(!first.key.is_empty());
        let call = first_world.calls.iter().find(|call| call.method == "POST").unwrap();
        assert_eq!(header(call, "Idempotency-Key").as_deref(), Some(first.key.as_str()));

        let mut retry_world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |_| reply(200, json!({ "data": { "sourceId": "s", "title": "t", "text": "x" } }))),
        );
        let retry = run_import_row(&mut retry_world, "p1", &first.key);
        let call = retry_world.calls.iter().find(|call| call.method == "POST").unwrap();
        assert_eq!(header(call, "Idempotency-Key").as_deref(), Some(first.key.as_str()));
        assert_eq!(retry.key, first.key);

        let mut reimport_world = World::new(
            &crate::app::world::signed_in(),
            import_route(json!([]), |_| reply(200, json!({ "data": { "sourceId": "s", "title": "t", "text": "x" } }))),
        );
        let reimport = run_import_row(&mut reimport_world, "p1", "");
        assert_ne!(reimport.key, first.key);
    }

    fn consent_failure() -> ApiFailure {
        failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree", "details": { "service": "notion", "version": 1 } } })),
            "",
        )
    }

    #[test]
    fn consent_required_uses_the_agreement_text_without_reconnect_or_connections() {
        let (ko, reconnect, to_connections) = failure_text("ko", &consent_failure(), SEARCH_FAILED);
        assert_eq!(ko, catalog_text("ko", CONNECTION_CONSENT_TEXT, &[]));
        assert!(!reconnect);
        assert!(!to_connections);
        let (en, reconnect, to_connections) = failure_text("en", &consent_failure(), SEARCH_FAILED);
        assert_eq!(en, catalog_text("en", CONNECTION_CONSENT_TEXT, &[]));
        assert!(!reconnect);
        assert!(!to_connections);
    }

    #[test]
    fn the_status_reads_consent_required_true_false_and_missing() {
        let read = |body: Json| {
            let value = integration_value(Ok(Some(body))).unwrap();
            shapes::NotionConnection::from_value(&value).unwrap().consent_required
        };
        assert!(read(
            json!({ "enabled": true, "connected": true, "needsReauth": false, "pageIds": [], "consentRequired": true })
        ));
        assert!(!read(
            json!({ "enabled": true, "connected": true, "needsReauth": false, "pageIds": [], "consentRequired": false })
        ));
        assert!(!read(json!({ "enabled": true, "connected": true, "needsReauth": false, "pageIds": [] })));
    }

    #[test]
    fn a_search_consent_failure_ends_with_the_agreement_text() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path.starts_with("/integrations/notion/search") {
                Some(reply(403, json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree" } })))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND" } })))
            }
        });
        let flow = search_flow(&mut world, "q", "", false);
        let found = search_reply(world.run(crate::app::kit::Boxed(flow)));
        assert!(!found.ok);
        assert_eq!(found.error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
        assert!(!found.reconnect);
        assert!(!found.to_connections);
    }

    #[test]
    fn an_import_consent_failure_ends_the_row_with_the_agreement_text() {
        let row = shapes::NotionImportRow::from_value(&import_row("ko", "p1", "k1", Err(consent_failure()))).unwrap();
        assert!(!row.ok);
        assert_eq!(row.error, catalog_text("ko", CONNECTION_CONSENT_TEXT, &[]));
        assert!(!row.reconnect);
        assert!(!row.to_connections);
        assert!(!row.skipped);
    }

    #[test]
    fn a_page_selection_consent_failure_ends_the_save() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/pages" && r.method == "GET" {
                Some(reply(403, json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree" } })))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND" } })))
            }
        });
        let saved = run_save(&mut world, &["p1"], &[]);
        assert!(!saved.ok);
        assert_eq!(saved.error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
        assert!(!saved.reconnect);
        assert!(!saved.to_connections);
    }

    #[test]
    fn a_connect_consent_failure_says_the_agreement_text() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/connect" {
                Some(reply(403, json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree" } })))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND" } })))
            }
        });
        let (ok, error) = reply_parts(world.run(NotionConnect::new()));
        assert!(!ok);
        assert_eq!(error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
    }
}
