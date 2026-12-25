use serde_json::{json, Value as Json};

use crate::app::flow::{api, Got, Need, Next};
use crate::app::steps::{Fetch, Fetched};
use crate::shared::api::errors::{malformed_failure, ApiFailure};
use crate::shared::infra::http::{data, with_status, Method, Options};
use crate::shared::utils::text::encode_uri_component;

pub fn get_profile() -> Fetch {
    Fetch::new(Method::Get, "me/profile")
}

fn usage_query(bucket: &str, from: &str, to: &str, tz: &str) -> Vec<(String, String)> {
    vec![
        ("bucket".into(), bucket.into()),
        ("from".into(), from.into()),
        ("to".into(), to.into()),
        ("tz".into(), tz.into()),
    ]
}

pub fn usage_summary_request(bucket: &str, from: &str, to: &str, tz: &str) -> (Method, String, Options) {
    (
        Method::Get,
        "ai/usage/summary".into(),
        Options {
            query: usage_query(bucket, from, to, tz),
            ..Options::default()
        },
    )
}

pub fn usage_csv_request(bucket: &str, from: &str, to: &str, tz: &str, path: &str) -> (Method, String, Options) {
    let mut query = usage_query(bucket, from, to, tz);
    query.push(("format".into(), "csv".into()));
    (
        Method::Get,
        "ai/usage/summary".into(),
        Options {
            query,
            body_to: Some(path.into()),
            ..Options::default()
        },
    )
}

pub fn usage_summary_next(bucket: &str, from: &str, to: &str, tz: &str) -> Next {
    let (method, path, options) = usage_summary_request(bucket, from, to, tz);
    Next::Need(Need::Api(method, path, options))
}

pub fn usage_csv_next(bucket: &str, from: &str, to: &str, tz: &str, path: &str) -> Next {
    let (method, path, options) = usage_csv_request(bucket, from, to, tz, path);
    Next::Need(Need::Api(method, path, options))
}

pub fn usage_summary_response(got: Got) -> Result<(u16, Option<Json>), ApiFailure> {
    match got {
        Got::Api(result) => result.and_then(|response| with_status(&response)),
        _ => Err(malformed_failure(0)),
    }
}

pub fn usage_csv_written(got: Got) -> bool {
    matches!(got, Got::Api(Ok(response)) if (200..300).contains(&response.status) && response.body_written().is_some())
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

pub fn get_notion_pages() -> Fetch {
    Fetch::new(Method::Get, "integrations/notion/pages")
}

pub fn get_notion_pages_next() -> Next {
    Next::Need(Need::Api(Method::Get, "integrations/notion/pages".into(), Options::default()))
}

pub fn put_notion_pages_next(page_ids: &[String]) -> Next {
    Next::Need(Need::Api(
        Method::Put,
        "integrations/notion/pages".into(),
        Options {
            body: Some(json!({ "pageIds": page_ids })),
            ..Options::default()
        },
    ))
}

pub fn put_notion_pages(page_ids: &[String]) -> Fetch {
    Fetch::new(Method::Put, "integrations/notion/pages").body(json!({ "pageIds": page_ids }))
}

pub fn get_notion_search(query: &str, cursor: &str) -> Fetch {
    let mut fetch = Fetch::new(Method::Get, "integrations/notion/search").query("limit", 50);
    if !query.is_empty() {
        fetch = fetch.query("q", query);
    }
    if !cursor.is_empty() {
        fetch = fetch.query("cursor", cursor);
    }
    fetch.whole()
}

pub fn delete_notion_page(page_id: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("integrations/notion/pages/{}", encode_uri_component(page_id)))
}

pub fn delete_google() -> Fetch {
    Fetch::new(Method::Delete, "integrations/google")
}

pub fn sync_google() -> Fetch {
    Fetch::new(Method::Post, "integrations/google/sync").lenient()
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
pub const DRIVE_REDIRECT_URI: &str = "push://integrations/drive/callback";

pub fn get_drive_integration() -> Fetch {
    Fetch::new(Method::Get, "integrations/drive")
}

pub fn post_drive_connect(code_challenge: &str) -> Next {
    api(
        Method::Post,
        "integrations/drive/connect",
        Some(json!({
            "redirectUri": DRIVE_REDIRECT_URI,
            "codeChallenge": code_challenge,
        })),
    )
}

pub fn post_drive_exchange(code: &str, code_verifier: &str) -> Next {
    api(
        Method::Post,
        "integrations/drive/exchange",
        Some(json!({ "code": code, "codeVerifier": code_verifier })),
    )
}

pub fn post_drive_import(file_id: &str) -> Fetch {
    Fetch::new(Method::Post, "integrations/drive/import").body(json!({ "fileId": file_id }))
}

pub fn delete_drive() -> Fetch {
    Fetch::new(Method::Delete, "integrations/drive")
}

pub fn delete_drive_file(file_id: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("integrations/drive/files/{}", encode_uri_component(file_id)))
}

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

pub fn post_google_sync() -> Next {
    api(Method::Post, "integrations/google/sync", None)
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

pub fn get_memory_topics() -> Fetch {
    Fetch::new(Method::Get, "me/memory-topics")
}

pub fn delete_memory_topic(id: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("me/memory-topics/{}", encode_uri_component(id)))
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

pub fn put_ai_transfer_off() -> Fetch {
    Fetch::new(Method::Put, "me/consents")
        .body(json!({ "aiTransfer": false }))
        .timeout(crate::features::my::AI_TRANSFER_OFF_TIMEOUT_MS as u32)
}

pub fn put_ai_transfer_agree() -> Fetch {
    Fetch::new(Method::Put, "me/consents").body(json!({
        "aiTransfer": true,
        "aiTransferVersion": crate::shared::utils::constants::AI_TRANSFER_VERSION,
    }))
}

pub fn put_connection_consent(service: &str, language: &str) -> Next {
    api(
        Method::Put,
        format!("me/consents/connections/{service}"),
        Some(json!({ "version": crate::features::my::CONNECTION_CONSENT_VERSION, "language": language })),
    )
}

pub fn put_terms_consent(body: Json) -> Fetch {
    Fetch::new(Method::Put, "me/consents/terms").body(body)
}

pub fn get_profile_next() -> Next {
    api(Method::Get, "me/profile", None)
}

pub fn patch_profile_next(body: Json) -> Next {
    api(Method::Patch, "me/profile", Some(body))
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
