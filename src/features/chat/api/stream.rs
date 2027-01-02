use exact_runner::Request;
use serde_json::{json, Value as Json};

pub use crate::shared::infra::http::{envelope, with_status};

use crate::app::flow::{Need, Next};
use crate::app::App;
use crate::features::chat::constants::*;
use crate::features::chat::ServerError;
use crate::shared::infra::constants::{
    ACCEPT_HEADER, ACCEPT_LANGUAGE_HEADER, AUTHORIZATION_HEADER, CLIENT_APP, CLIENT_APP_HEADER, CLIENT_VERSION_HEADER, CONTENT_TYPE_HEADER,
    IDEMPOTENCY_KEY_HEADER, JSON_TYPE, TIME_ZONE_HEADER,
};
use crate::shared::infra::http::{url_of, Method, Options};

use crate::shared::utils::text::encode_uri_component;

pub fn bot_path(bot: &str, rest: &str) -> String {
    format!("bots/{}/{rest}", encode_uri_component(bot))
}

pub fn transcript_need(bot: &str, cursor: Option<&str>) -> Need {
    let mut query = vec![("limit".to_string(), TRANSCRIPT_PAGE_SIZE.to_string())];
    if let Some(cursor) = cursor {
        query.push(("cursor".into(), cursor.into()));
    }
    Need::Api(
        Method::Get,
        bot_path(bot, "transcript"),
        Options {
            query,
            headers: vec![(A2UI_VERSION_HEADER.into(), A2UI_VERSION.into())],
            ..Options::default()
        },
    )
}

pub fn code_sessions_need() -> Need {
    Need::Api(Method::Get, "code/sessions".into(), Options::default())
}

pub fn stream_request(app: &App, path: &str, query: Vec<(String, String)>, send: Option<(&Json, &str)>, token: Option<&str>, now: f64) -> Request {
    let method = if send.is_some() { Method::Post } else { Method::Get };
    let base = app.route.base(app.route.way(method, path, true, now), &app.auth.base);
    let mut request = Request::get(&url_of(&base, path, &query));
    let mut headers = vec![
        (ACCEPT_HEADER.to_string(), EVENT_STREAM.to_string()),
        (CLIENT_APP_HEADER.to_string(), CLIENT_APP.to_string()),
        (CLIENT_VERSION_HEADER.to_string(), app.version.clone()),
        (ACCEPT_LANGUAGE_HEADER.to_string(), app.language.clone()),
        (A2UI_VERSION_HEADER.to_string(), A2UI_VERSION.to_string()),
    ];
    if !app.time_zone.is_empty() {
        headers.push((TIME_ZONE_HEADER.to_string(), app.time_zone.clone()));
    }
    if let Some((body, key)) = send {
        request.method = "POST".into();
        request.body = body.to_string().into_bytes();
        headers.push((CONTENT_TYPE_HEADER.into(), JSON_TYPE.into()));
        if !key.is_empty() {
            headers.push((IDEMPOTENCY_KEY_HEADER.into(), key.into()));
        }
    }
    if let Some(token) = token.filter(|t| !t.is_empty()) {
        headers.push((AUTHORIZATION_HEADER.into(), format!("Bearer {token}")));
    }
    request.headers = headers;
    request
}

pub fn reply_error(response: &exact_runner::Response) -> Option<ServerError> {
    let body: Json = serde_json::from_slice(&response.body).ok()?;
    let error = body.get("error")?;
    let code = error.get("code")?.as_str()?.to_string();
    let mut details = error.get("details").filter(|d| d.is_object()).cloned().unwrap_or_else(|| json!({}));
    let retry = response
        .headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("retry-after"))
        .and_then(|(_, v)| v.trim().parse::<f64>().ok())
        .unwrap_or(f64::NAN);
    if details.get("retryAfterSec").is_none() && retry > 0.0 {
        details["retryAfterSec"] = json!(retry);
    }
    Some(ServerError {
        code,
        message: error.get("message").and_then(Json::as_str).unwrap_or_default().into(),
        user_message: error.get("userMessage").and_then(Json::as_str).unwrap_or_default().into(),
        details: Some(details),
    })
}

fn need(method: Method, path: String, body: Option<Json>) -> Next {
    Next::Need(Need::Api(method, path, Options { body, ..Options::default() }))
}

pub fn post_approval(path: String, body: Json) -> Next {
    need(Method::Post, path, Some(body))
}

pub fn post_operation_input(operation_id: &str) -> Next {
    need(
        Method::Post,
        format!("operations/{}/input", encode_uri_component(operation_id)),
        Some(json!({ "fields": { "done": true } })),
    )
}

pub fn post_cancel(bot: &str) -> Next {
    need(Method::Post, bot_path(bot, "stream/cancel"), None)
}

pub fn delete_transcript(bot: &str) -> Next {
    need(Method::Delete, bot_path(bot, "transcript"), None)
}

pub fn read_consents() -> Next {
    need(Method::Get, "me/consents".into(), None)
}

pub fn put_consents(ai_transfer: bool, version: &str) -> Next {
    let mut body = json!({ "aiTransfer": ai_transfer });
    if ai_transfer {
        body["aiTransferVersion"] = json!(version);
    }
    need(Method::Put, "me/consents".into(), Some(body))
}

pub fn put_transfer_declined(version: &str) -> Next {
    need(Method::Put, "me/consents".into(), Some(json!({ "aiTransferDeclinedVersion": version })))
}

pub fn allow_read_files() -> Next {
    need(Method::Patch, "me/settings".into(), Some(json!({ "allowAiReadMyFiles": true })))
}
