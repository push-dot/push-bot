use serde_json::{json, Value as Json};

use crate::app::flow::{api, Got, Need, Next};
use crate::app::steps::{Fetch, Fetched};
use crate::shared::infra::http::{data, Method, Options};
use crate::shared::utils::text::encode_uri_component;

pub fn get_profile() -> Fetch {
    Fetch::new(Method::Get, "me/profile")
}

pub fn get_settings() -> Fetch {
    Fetch::new(Method::Get, "me/settings")
}

pub fn get_google_integration() -> Fetch {
    Fetch::new(Method::Get, "integrations/google")
}

pub fn get_notion_integration() -> Fetch {
    Fetch::new(Method::Get, "integrations/notion")
}

pub fn get_notion_connect() -> Next {
    api(Method::Get, "integrations/notion/connect", None)
}

pub fn delete_notion() -> Fetch {
    Fetch::new(Method::Delete, "integrations/notion")
}

pub fn post_notion_import(page_id: &str) -> Fetch {
    Fetch::new(Method::Post, "integrations/notion/import").body(json!({ "pageId": page_id }))
}

pub const GOOGLE_REDIRECT_URI: &str = "push://integrations/google/callback";

pub fn post_google_connect(code_challenge: &str) -> Next {
    api(
        Method::Post,
        "integrations/google/connect",
        Some(json!({
            "codeChallenge": code_challenge,
            "codeChallengeMethod": "S256",
            "redirectUri": GOOGLE_REDIRECT_URI,
        })),
    )
}

pub fn post_google_complete(integration_code: &str, code_verifier: &str) -> Next {
    api(
        Method::Post,
        "integrations/google/complete",
        Some(json!({ "integrationCode": integration_code, "codeVerifier": code_verifier })),
    )
}

pub fn patch_settings(body: Json) -> Fetch {
    Fetch::new(Method::Patch, "me/settings").body(body)
}

pub fn get_memories() -> Fetch {
    Fetch::new(Method::Get, "me/memories")
}

pub fn patch_memory(id: &str, text: &str, expected_updated_at: &str) -> Fetch {
    let mut body = json!({ "text": text });
    if !expected_updated_at.is_empty() {
        body["expectedUpdatedAt"] = json!(expected_updated_at);
    }
    Fetch::new(Method::Patch, format!("me/memories/{}", encode_uri_component(id))).body(body)
}

pub fn delete_memory(id: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("me/memories/{}", encode_uri_component(id)))
}

pub fn delete_memories() -> Fetch {
    Fetch::new(Method::Delete, "me/memories")
}

pub fn delete_conversation_memories() -> Fetch {
    Fetch::new(Method::Delete, "me/conversation-memories")
}

pub fn patch_profile(body: Json) -> Fetch {
    Fetch::new(Method::Patch, "me/profile").body(body)
}

pub fn post_invite() -> Fetch {
    Fetch::new(Method::Post, "me/bot-access/invites")
}

pub fn get_consents() -> Fetch {
    Fetch::new(Method::Get, "me/consents")
}

pub fn put_consents(body: Json) -> Fetch {
    Fetch::new(Method::Put, "me/consents").body(body)
}

pub fn put_terms_consent(body: Json) -> Fetch {
    Fetch::new(Method::Put, "me/consents/terms").body(body)
}

pub fn get_contact() -> Next {
    api(Method::Get, "me/contact", None)
}

pub fn get_phone() -> Fetch {
    Fetch::new(Method::Get, "me/contact")
}

pub fn post_phone_send(phone: &str) -> Next {
    api(Method::Post, "auth/phone/send", Some(json!({ "phone": phone })))
}

pub fn post_phone_verify(phone: &str, code: &str) -> Next {
    api(Method::Post, "auth/phone/verify", Some(json!({ "phone": phone, "code": code })))
}

pub fn get_me() -> Next {
    api(Method::Get, "auth/me", None)
}

pub fn delete_me(apple_authorization_code: Option<&str>) -> Next {
    let body = apple_authorization_code
        .filter(|code| !code.is_empty())
        .map(|code| json!({ "appleAuthorizationCode": code }));
    api(Method::Delete, "me", body)
}

pub fn get_bot_access() -> Next {
    api(Method::Get, "me/bot-access", None)
}

pub fn get_invites() -> Next {
    api(Method::Get, "me/bot-access/invites", None)
}

pub fn read_all(got: Got) -> Vec<Fetched> {
    match got {
        Got::All(answers) => answers.into_iter().map(|answer| answer.and_then(|response| data(&response))).collect(),
        _ => vec![],
    }
}

pub fn profile_list_gather() -> Next {
    Next::Need(Need::All(vec![
        (Method::Get, "me/profile".into(), Options::default()),
        (
            Method::Get,
            "materials".into(),
            Options {
                query: vec![("tab".into(), "doc".into())],
                ..Options::default()
            },
        ),
        (
            Method::Get,
            "applications".into(),
            Options {
                query: vec![("limit".into(), "50".into())],
                ..Options::default()
            },
        ),
    ]))
}

pub fn profile_documents(ids: &[String]) -> Next {
    Next::Need(Need::All(
        ids.iter()
            .map(|id| (Method::Get, format!("documents/{}", encode_uri_component(id)), Options::default()))
            .collect(),
    ))
}

pub fn profile_applications(ids: &[String]) -> Next {
    Next::Need(Need::All(
        ids.iter()
            .map(|id| (Method::Get, format!("applications/{}", encode_uri_component(id)), Options::default()))
            .collect(),
    ))
}
