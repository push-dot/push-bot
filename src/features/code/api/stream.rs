use exact_runner::Request;
use serde_json::Value as Json;

use crate::app::flow::{Need, Next};
use crate::app::App;
use crate::features::code::api::{
    action_approve_path, action_discard_path, actions_path, active_stream_path, approve_path, cancel_path, discard_path, message_stream_path, publish_path,
    seq_text, session_path, sessions_path,
};
use crate::shared::infra::constants::{
    ACCEPT_HEADER, ACCEPT_LANGUAGE_HEADER, AUTHORIZATION_HEADER, CLIENT_APP, CLIENT_APP_HEADER, CLIENT_VERSION_HEADER, CONTENT_TYPE_HEADER, JSON_TYPE,
    TIME_ZONE_HEADER,
};
use crate::shared::infra::http::{url_of, Method, Options};

const EVENT_STREAM: &str = "text/event-stream";

pub fn post_create(body: Json, key: &str) -> Next {
    Next::Need(Need::Api(
        Method::Post,
        sessions_path().into(),
        Options {
            body: Some(body),
            headers: vec![("Idempotency-Key".into(), key.into())],
            ..Options::default()
        },
    ))
}

pub fn open_need(id: &str) -> Next {
    Next::Need(Need::All(vec![
        (Method::Get, session_path(id), Options::default()),
        (Method::Get, publish_path(id), Options::default()),
        (Method::Get, actions_path(id), Options::default()),
    ]))
}

pub fn post_cancel(id: &str) -> Next {
    Next::Need(Need::Api(
        Method::Post,
        cancel_path(id),
        Options {
            body: Some(serde_json::json!({})),
            ..Options::default()
        },
    ))
}

pub fn delete_need(id: &str) -> Next {
    Next::Need(Need::Api(Method::Delete, session_path(id), Options::default()))
}

pub fn get_publish_need(id: &str) -> Next {
    Next::Need(Need::Api(Method::Get, publish_path(id), Options::default()))
}

pub fn approve_need(id: &str) -> Next {
    Next::Need(Need::Api(
        Method::Post,
        approve_path(id),
        Options {
            body: Some(serde_json::json!({})),
            ..Options::default()
        },
    ))
}

pub fn discard_need(id: &str) -> Next {
    Next::Need(Need::Api(
        Method::Post,
        discard_path(id),
        Options {
            body: Some(serde_json::json!({})),
            ..Options::default()
        },
    ))
}

pub fn get_actions_need(id: &str) -> Next {
    Next::Need(Need::Api(Method::Get, actions_path(id), Options::default()))
}

pub fn action_approve_need(id: &str, action_id: &str) -> Next {
    Next::Need(Need::Api(
        Method::Post,
        action_approve_path(id, action_id),
        Options {
            body: Some(serde_json::json!({})),
            ..Options::default()
        },
    ))
}

pub fn action_discard_need(id: &str, action_id: &str) -> Next {
    Next::Need(Need::Api(
        Method::Post,
        action_discard_path(id, action_id),
        Options {
            body: Some(serde_json::json!({})),
            ..Options::default()
        },
    ))
}

pub fn message_stream(app: &App, id: &str, body: &Json, token: Option<&str>, now: f64) -> Request {
    stream_request(app, &message_stream_path(id), vec![], Some(body), token, None, now)
}

pub fn active_stream(app: &App, id: &str, seq: f64, token: Option<&str>, now: f64) -> Request {
    let after = seq_text(seq);
    stream_request(
        app,
        &active_stream_path(id),
        vec![("after".into(), after.clone())],
        None,
        token,
        Some(&after),
        now,
    )
}

fn stream_request(
    app: &App,
    path: &str,
    query: Vec<(String, String)>,
    body: Option<&Json>,
    token: Option<&str>,
    last_event: Option<&str>,
    now: f64,
) -> Request {
    let method = if body.is_some() { Method::Post } else { Method::Get };
    let base = app.route.base(app.route.way(method, path, true, now), &app.auth.base);
    let mut request = Request::get(&url_of(&base, path, &query));
    let mut headers = vec![
        (ACCEPT_HEADER.to_string(), EVENT_STREAM.to_string()),
        (CLIENT_APP_HEADER.to_string(), CLIENT_APP.to_string()),
        (CLIENT_VERSION_HEADER.to_string(), app.version.clone()),
        (ACCEPT_LANGUAGE_HEADER.to_string(), app.language.clone()),
    ];
    if !app.time_zone.is_empty() {
        headers.push((TIME_ZONE_HEADER.to_string(), app.time_zone.clone()));
    }
    if let Some(body) = body {
        request.method = "POST".into();
        request.body = body.to_string().into_bytes();
        headers.push((CONTENT_TYPE_HEADER.into(), JSON_TYPE.into()));
    }
    if let Some(token) = token.filter(|t| !t.is_empty()) {
        headers.push((AUTHORIZATION_HEADER.into(), format!("Bearer {token}")));
    }
    if let Some(seq) = last_event {
        headers.push(("Last-Event-ID".into(), seq.into()));
    }
    request.headers = headers;
    request
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::testing::header;

    #[test]
    fn a_code_stream_carries_the_client_version() {
        let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
        app.set_client_version("1.10.0");
        app.set_language("en");
        let request = message_stream(&app, "s1", &Json::Object(Default::default()), Some("t"), 0.0);
        assert_eq!(header(&request, "X-Client-Version"), Some("1.10.0"));
        assert_eq!(header(&request, "X-Client-App"), Some("push-bot"));
        assert_eq!(header(&request, "Accept-Language"), Some("en"));
    }

    #[test]
    fn a_code_stream_carries_the_time_zone_only_after_it_is_set() {
        let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
        let before = message_stream(&app, "s1", &Json::Object(Default::default()), Some("t"), 0.0);
        assert_eq!(header(&before, "X-Time-Zone"), None);
        app.set_time_zone("America/New_York");
        let after = message_stream(&app, "s1", &Json::Object(Default::default()), Some("t"), 0.0);
        assert_eq!(header(&after, "X-Time-Zone"), Some("America/New_York"));
    }
}
