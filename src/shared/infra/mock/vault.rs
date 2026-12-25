use exact_runner::{Message, Response};
use serde_json::{json, Value};

use super::{DAY, HOUR};
use crate::shared::utils::time::iso_string;

fn plain(status: u16, body: Value) -> Response {
    Response {
        status,
        headers: vec![],
        body: if body.is_null() { vec![] } else { body.to_string().into_bytes() },
    }
}

fn vault_site(domain: &str, name: &str) -> Value {
    json!({ "domain": domain, "name": name })
}

fn vault_request(kind: &str, request_id: &str, body: Value) -> Value {
    let mut frame = json!({ "type": kind, "requestId": request_id, "expiresAt": "2099-01-01T00:00:00Z", "botId": "mock-vault" });
    frame.as_object_mut().expect("an object").extend(body.as_object().expect("an object").clone());
    frame
}

fn secure_input(request_id: &str, kind: &str, label: &str, site: Value, mode: &str, identity: bool, status: &str) -> Value {
    vault_request(
        "request_secure_input",
        request_id,
        json!({ "kind": kind, "label": label, "site": site, "mode": mode, "identity": identity, "status": status }),
    )
}

fn pending_vault_requests() -> Vec<Value> {
    vec![
        secure_input(
            "mock-login",
            "login",
            "새벽항해 채용 로그인",
            vault_site("example.com", "새벽항해 채용"),
            "persistent",
            false,
            "pending",
        ),
        secure_input(
            "mock-otp",
            "otp",
            "인증 코드",
            vault_site("example.com", "너울길모빌리티 채용"),
            "ephemeral",
            false,
            "pending",
        ),
        vault_request(
            "request_secret_use",
            "mock-use",
            json!({ "secretRef": "mock-secret-1", "site": vault_site("example.com", "새벽항해 채용"), "label": "새벽항해 채용 로그인", "status": "pending" }),
        ),
    ]
}

pub(super) fn vault_frames(at: &str) -> Vec<Message> {
    let mut frames = vec![
        secure_input(
            "mock-done",
            "login",
            "프로그래머스 로그인",
            vault_site("programmers.co.kr", "프로그래머스"),
            "persistent",
            false,
            "done",
        ),
        secure_input("mock-canceled", "secret", "API 키", Value::Null, "persistent", false, "canceled"),
        secure_input(
            "mock-expired",
            "otp",
            "인증 코드",
            vault_site("remember.co.kr", "리멤버"),
            "ephemeral",
            false,
            "expired",
        ),
        secure_input("mock-refused", "secret", "주민등록번호", Value::Null, "persistent", false, "pending"),
        vault_request(
            "request_secret_use",
            "mock-approved",
            json!({ "secretRef": "mock-secret-2", "site": vault_site("example.com", "새벽항해 채용"), "label": "새벽항해 채용 로그인", "status": "approved" }),
        ),
        json!({ "type": "secret_in_chat", "messageId": "mock-message" }),
    ];
    frames.extend(pending_vault_requests());
    frames.push(json!({ "type": "done", "operation": null }));
    frames
        .into_iter()
        .enumerate()
        .map(|(i, mut frame)| {
            let fields = frame.as_object_mut().expect("an object");
            fields.insert("seq".into(), json!(i as f64 + 1.0));
            fields.insert("at".into(), json!(at));
            fields.insert("turn".into(), json!("mock-vault-turn"));
            Message {
                data: frame.to_string(),
                ..Message::default()
            }
        })
        .collect()
}

pub(super) fn vault_response(method: &str, path: &str, now: f64) -> Option<Response> {
    let rest = path.strip_prefix("vault/")?;
    Some(match (method, rest) {
        ("GET", "requests") => plain(200, json!({ "data": { "items": pending_vault_requests() } })),
        ("GET", "secrets") => plain(
            200,
            json!({ "data": { "items": [
                { "secretRef": "mock-secret-1", "kind": "login", "label": "새벽항해 채용 로그인", "site": vault_site("example.com", "새벽항해 채용"), "mode": "persistent", "createdAt": iso_string(now - 3.0 * DAY), "lastUsedAt": iso_string(now - 2.0 * HOUR) },
                { "secretRef": "mock-secret-2", "kind": "secret", "label": "여권번호", "site": null, "mode": "persistent", "createdAt": iso_string(now - 9.0 * DAY), "lastUsedAt": null }
            ] } }),
        ),
        ("GET", "sites") => plain(
            200,
            json!({ "data": { "googleConnected": true, "googleEmail": "push.user@gmail.com", "items": [
                { "domain": "example.com", "name": "새벽항해 채용", "method": "password", "connectedAt": iso_string(now - 3.0 * DAY), "lastLoginAt": iso_string(now - 2.0 * HOUR) },
                { "domain": "example.com", "name": "너울길모빌리티 채용", "method": "google", "connectedAt": iso_string(now - 5.0 * DAY), "lastLoginAt": null }
            ] } }),
        ),
        ("POST", "secrets") => plain(201, json!({ "data": { "secretRef": "mock-secret-new", "status": "saved" } })),
        ("DELETE", _) => plain(204, Value::Null),
        ("POST", _) | ("PATCH", _) => plain(200, json!({ "data": {} })),
        _ => return None,
    })
}
