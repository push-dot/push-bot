use serde_json::{json, Value};

use crate::app::flow::{api, Next};
use crate::features::auth::constants::PUSH_APP;
use crate::shared::infra::http::Method;
use crate::shared::utils::constants::{AI_TRANSFER_VERSION, LEGAL_VERSION};

pub fn get_consents() -> Next {
    api(Method::Get, "me/consents", None)
}

pub fn put_terms(marketing: bool) -> Next {
    api(
        Method::Put,
        "me/consents/terms",
        Some(json!({ "age14": true, "serviceTerms": true, "privacy": true, "marketing": marketing, "termsVersion": LEGAL_VERSION })),
    )
}

pub fn put_reference_consent() -> Next {
    api(
        Method::Put,
        "me/consents",
        Some(json!({ "referenceData": true, "aiTransferVersion": AI_TRANSFER_VERSION })),
    )
}

pub fn allow_read_files() -> Next {
    api(Method::Patch, "me/settings", Some(json!({ "allowAiReadMyFiles": true })))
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
    api(Method::Post, "auth/phone/verify", Some(json!({ "phone": phone, "code": code })))
}

pub fn post_logout(body: Value) -> Next {
    api(Method::Post, "auth/logout", Some(body))
}

pub fn encode_component(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn device_of(token: &str) -> String {
    format!("me/devices/{}", encode_component(token))
}

pub fn post_device(token: &str, platform: &str) -> Next {
    api(
        Method::Post,
        "me/devices",
        Some(json!({ "token": token, "platform": platform, "app": PUSH_APP })),
    )
}

pub fn delete_device(token: &str) -> Next {
    api(Method::Delete, device_of(token), None)
}
