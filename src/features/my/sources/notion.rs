use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_runner::{Store, Value};
use serde_json::Value as Json;

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::steps::Fetched;
use crate::app::App;
use crate::features::my::api::{get_notion_connect, notion_integration};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;

pub const CALLBACK: &str = "push://integrations/notion/callback";
pub const CONNECT_FAILED: &str = "my.notion.connectFailed";
pub const CONNECT_CANCELLED: &str = "my.notion.connectCancelled";
pub const DISCONNECT_FAILED: &str = "my.notion.disconnectFailed";
pub const IMPORT_FAILED: &str = "my.notion.importFailed";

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

fn query_param(callback: &str, name: &str) -> Option<String> {
    url::Url::parse(callback)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
}

pub fn integration_value(got: Fetched) -> Result<Value, ApiFailure> {
    let mut value = shapes::NotionConnection {
        enabled: false,
        connected: false,
        needs_reauth: false,
        page_ids: Vec::new(),
    };
    match got {
        Ok(Some(body)) => {
            let wire = notion_integration(&body);
            value.enabled = wire.enabled;
            value.connected = wire.connected;
            value.needs_reauth = wire.needs_reauth;
            value.page_ids = wire.page_ids;
            Ok(value.to_value())
        }
        Ok(None) => Ok(value.to_value()),
        Err(failure) if failure.status == 404 => Ok(value.to_value()),
        Err(failure) => Err(failure),
    }
}

pub fn import_value(language: &str, got: Fetched) -> Value {
    let value = match got {
        Ok(Some(body)) => shapes::NotionImport {
            ok: true,
            error: String::new(),
            source_id: text(&body, "sourceId"),
            title: text(&body, "title"),
            text: text(&body, "text"),
        },
        Ok(None) => shapes::NotionImport {
            ok: true,
            error: String::new(),
            source_id: String::new(),
            title: String::new(),
            text: String::new(),
        },
        Err(_) => shapes::NotionImport {
            ok: false,
            error: catalog_text(language, IMPORT_FAILED, &[]),
            source_id: String::new(),
            title: String::new(),
            text: String::new(),
        },
    };
    value.to_value()
}

pub fn disconnect_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply(true, ""),
        Err(_) => reply(false, &catalog_text(language, DISCONNECT_FAILED, &[])),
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
                    _ => done(app, false, CONNECT_FAILED),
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
    fn import_and_disconnect_use_the_contract_routes() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &exact_runner::Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/notion/import" {
                Some(reply(200, json!({ "data": { "sourceId": "src1", "title": "페이지", "text": "본문" } })))
            } else if path == "/integrations/notion" && r.method == "DELETE" {
                Some(reply(204, json!(null)))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let flow = match crate::features::my::sources::start(&mut world.app, &mut world.store, "notionImport", &[Value::str("page1")])
            .unwrap()
            .unwrap()
        {
            Start::Flow(flow) => flow,
            _ => panic!("import is a flow"),
        };
        let imported = match world.run(crate::app::kit::Boxed(flow)) {
            Reply::Answer(Ok(value)) => shapes::NotionImport::from_value(&value).unwrap(),
            other => panic!("expected an answer, got {other:?}"),
        };
        assert!(imported.ok);
        assert_eq!(imported.source_id, "src1");
        assert_eq!(imported.title, "페이지");

        let flow = match crate::features::my::sources::start(&mut world.app, &mut world.store, "notionDisconnect", &[])
            .unwrap()
            .unwrap()
        {
            Start::Flow(flow) => flow,
            _ => panic!("disconnect is a flow"),
        };
        let (ok, error) = reply_parts(world.run(crate::app::kit::Boxed(flow)));
        assert!(ok, "{error}");
        assert_eq!(world.paths(), ["POST /integrations/notion/import", "DELETE /integrations/notion"]);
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
}
