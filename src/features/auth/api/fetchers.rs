use serde_json::{json, Value};

use crate::app::flow::{api, Got, Need, Next};
use crate::features::auth::constants::{AUTH_CALLBACK, PUSH_APP};
use crate::features::auth::Provider;
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::http::{data, Method, Options};
use crate::shared::utils::constants::AI_TRANSFER_VERSION;

pub fn get_consents() -> Next {
    api(Method::Get, "me/consents", None)
}

pub fn get_entry() -> Next {
    Next::Need(Need::All(vec![
        (Method::Get, "me/consents".into(), Options::default()),
        (Method::Get, "me/bot-access".into(), Options::default()),
    ]))
}

pub fn entry_answers(got: Got) -> Vec<Result<Option<Value>, ApiFailure>> {
    match got {
        Got::All(answers) => answers.into_iter().map(|answer| answer.and_then(|response| data(&response))).collect(),
        _ => vec![],
    }
}

pub fn put_terms(marketing: bool, version: &str, join: bool, country: &str) -> Next {
    let mut body = json!({ "age14": true, "serviceTerms": true, "privacy": true, "marketing": marketing, "termsVersion": version });
    if join {
        body["joinBot"] = json!(true);
    }
    if !country.is_empty() {
        body["country"] = json!(country);
    }
    api(Method::Put, "me/consents/terms", Some(body))
}

pub fn put_terms_early(version: &str, join: bool) -> Next {
    let mut body = json!({ "age14": true, "serviceTerms": true, "privacy": true, "termsVersion": version });
    if join {
        body["joinBot"] = json!(true);
    }
    api(Method::Put, "me/consents/terms", Some(body))
}

pub fn get_legal() -> Next {
    api(Method::Get, "legal", None)
}

pub fn put_consents(ai_transfer: bool) -> Next {
    let mut body = json!({ "aiTransfer": ai_transfer });
    if ai_transfer {
        body["aiTransferVersion"] = json!(AI_TRANSFER_VERSION);
    }
    api(Method::Put, "me/consents", Some(body))
}

pub fn allow_read_files() -> Next {
    api(Method::Patch, "me/settings", Some(json!({ "allowAiReadMyFiles": true })))
}

pub fn hide_new_profile() -> Next {
    api(Method::Patch, "me/settings", Some(json!({ "profilePublic": false })))
}

pub fn get_bot_access() -> Next {
    api(Method::Get, "me/bot-access", None)
}

pub fn post_bot_access() -> Next {
    api(Method::Post, "me/bot-access", None)
}

pub fn post_redeem(code: &str) -> Next {
    api(Method::Post, "me/bot-access/redeem", Some(json!({ "code": code })))
}

pub fn post_phone_send(phone: &str) -> Next {
    api(Method::Post, "auth/phone/send", Some(json!({ "phone": phone })))
}

pub fn post_phone_verify(phone: &str, code: &str) -> Next {
    api(
        Method::Post,
        "auth/phone/verify",
        Some(json!({ "phone": phone, "code": code, "profilePublic": false })),
    )
}

pub fn get_oauth_start(provider: Provider, challenge: &str) -> Next {
    api(
        Method::Get,
        format!(
            "auth/{}/start?codeChallenge={}&codeChallengeMethod=S256&redirectUri={}",
            provider.name(),
            encode_component(challenge),
            encode_component(AUTH_CALLBACK)
        ),
        None,
    )
}

pub fn post_exchange(code: &str, verifier: &str) -> Next {
    api(
        Method::Post,
        "auth/exchange",
        Some(json!({ "code": code, "codeVerifier": verifier, "profilePublic": false })),
    )
}

pub fn post_apple_native(identity_token: &str, nonce: &str, full_name: Value) -> Next {
    api(
        Method::Post,
        "auth/apple/native",
        Some(json!({ "identityToken": identity_token, "nonce": nonce, "fullName": full_name, "profilePublic": false })),
    )
}

pub fn post_contact_phone(phone: &str, code: &str) -> Next {
    api(Method::Post, "me/contact/phone", Some(json!({ "phone": phone, "code": code })))
}

pub fn put_contact_country(country: &str) -> Next {
    api(Method::Put, "me/contact/country", Some(json!({ "country": country })))
}

const LEAVE_TIMEOUT_MS: u32 = 8_000;

fn leaving(path: &str, body: Value) -> Next {
    let options = Options {
        body: Some(body),
        timeout_ms: Some(LEAVE_TIMEOUT_MS),
        ..Options::default()
    };
    Next::Need(Need::Api(Method::Post, path.into(), options))
}

pub fn post_logout(body: Value) -> Next {
    leaving("auth/logout", body)
}

pub fn encode_component(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn post_device(token: &str, platform: &str) -> Next {
    api(
        Method::Post,
        "me/devices",
        Some(json!({ "token": token, "platform": platform, "app": PUSH_APP })),
    )
}

pub fn delete_device(token: &str) -> Next {
    leaving("me/devices/unregister", json!({ "token": token }))
}
