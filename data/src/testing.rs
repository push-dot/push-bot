use exact_runner::Store;

pub use crate::terms::documents;

pub const GRANTS: &str = "secret.keep session\nsecret.keep invite\nsecret.keep push-token";

pub fn store(kept: &[(&str, &str)]) -> Store {
    Store::new(GRANTS, kept.iter().map(|(name, value)| (name.to_string(), value.as_bytes().to_vec())))
}

#[test]
fn a_fake_store_keeps_what_it_was_given_and_refuses_ungranted_names() {
    let mut s = store(&[("session", "{}")]);
    assert_eq!(s.get("session"), Some("{}"));
    assert!(s.set("invite", "abc").is_ok());
    assert_eq!(s.get("invite"), Some("abc"));
    assert!(s.set("elsewhere", "x").is_err());
}

pub fn reply(status: u16, body: serde_json::Value) -> exact_runner::Outcome {
    exact_runner::Outcome::Response(exact_runner::Response {
        status,
        headers: vec![],
        body: if body.is_null() { vec![] } else { body.to_string().into_bytes() },
    })
}

pub fn offline(message: &str) -> exact_runner::Outcome {
    exact_runner::Outcome::Failed {
        kind: exact_runner::FailureKind::Network,
        message: message.into(),
    }
}

pub fn header<'a>(request: &'a exact_runner::Request, name: &str) -> Option<&'a str> {
    request.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

pub fn body_of(request: &exact_runner::Request) -> serde_json::Value {
    serde_json::from_slice(&request.body).unwrap_or_default()
}
