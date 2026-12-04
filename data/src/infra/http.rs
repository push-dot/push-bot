use exact_runner::Request;

pub const API_ORIGIN: &str = env!("PUSH_BOT_API_ORIGIN");

use super::constants::{A2UI_VERSION, A2UI_VERSION_HEADER, API_PATH, CLIENT_APP, CLIENT_APP_HEADER, IDEMPOTENCY_KEY_HEADER, STREAM_SUFFIX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Patch,
    Put,
    Delete,
}

impl Method {
    pub const fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Patch => "PATCH",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Call<'a> {
    pub path: &'a str,
    pub body: Option<&'a str>,
    pub token: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
    pub a2ui: bool,
}

pub fn base_url(origin: &str) -> String {
    format!("{origin}{API_PATH}")
}

pub fn needs_idempotency_key(method: Method, path: &str) -> bool {
    method == Method::Post && !path.ends_with(STREAM_SUFFIX)
}

pub fn request(base: &str, method: Method, call: &Call) -> Request {
    let url = format!("{base}/{}", call.path.trim_start_matches('/'));
    let mut request = match call.body {
        Some(body) => Request {
            method: method.as_str().into(),
            ..Request::post_json(&url, body)
        },
        None => Request {
            method: method.as_str().into(),
            ..Request::get(&url)
        },
    };
    request = request.header(CLIENT_APP_HEADER, CLIENT_APP);
    if let Some(token) = call.token {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    if let Some(key) = call.idempotency_key.filter(|_| needs_idempotency_key(method, call.path)) {
        request = request.header(IDEMPOTENCY_KEY_HEADER, key);
    }
    if call.a2ui {
        request = request.header(A2UI_VERSION_HEADER, A2UI_VERSION);
    }
    request
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://api.test/api/v1";

    fn header<'a>(r: &'a Request, name: &str) -> Option<&'a str> {
        r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    #[test]
    fn the_base_url_is_the_origin_and_the_api_path() {
        assert_eq!(base_url("https://api.test"), BASE);
    }

    #[test]
    fn a_post_carries_the_client_app_json_bearer_and_idempotency_key() {
        let call = Call {
            path: "bots",
            body: Some("{}"),
            token: Some("old"),
            idempotency_key: Some("key-1"),
            a2ui: false,
        };
        let r = request(BASE, Method::Post, &call);
        assert_eq!(
            (r.method.as_str(), r.url.as_str(), r.body.as_slice()),
            ("POST", "https://api.test/api/v1/bots", b"{}".as_slice())
        );
        assert_eq!(header(&r, "X-Client-App"), Some("push-bot"));
        assert_eq!(header(&r, "content-type"), Some("application/json"));
        assert_eq!(header(&r, "Authorization"), Some("Bearer old"));
        assert_eq!(header(&r, "Idempotency-Key"), Some("key-1"));
        assert_eq!(header(&r, "A2UI-Version"), None);
    }

    #[test]
    fn only_a_post_that_is_not_a_stream_takes_an_idempotency_key() {
        let keyed = |method, path| {
            header(
                &request(
                    BASE,
                    method,
                    &Call {
                        path,
                        idempotency_key: Some("k"),
                        ..Call::default()
                    },
                ),
                "Idempotency-Key",
            )
            .is_some()
        };
        assert!(keyed(Method::Post, "me/bot-access"));
        assert!(!keyed(Method::Post, "bots/b1/messages/stream"));
        assert!(!keyed(Method::Patch, "me/profile"));
        assert!(!keyed(Method::Get, "bots"));
    }

    #[test]
    fn signed_out_sends_no_authorization_and_a_get_has_no_body() {
        let r = request(
            BASE,
            Method::Get,
            &Call {
                path: "/bots/b1/transcript",
                a2ui: true,
                ..Call::default()
            },
        );
        assert_eq!((r.method.as_str(), r.url.as_str()), ("GET", "https://api.test/api/v1/bots/b1/transcript"));
        assert!(r.body.is_empty());
        assert_eq!(header(&r, "Authorization"), None);
        assert_eq!(header(&r, "A2UI-Version"), Some("1.0"));
    }
}
