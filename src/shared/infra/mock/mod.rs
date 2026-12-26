mod account;
mod bots;
mod cards;
mod code;
mod materials;
mod stream;
mod transcript;
mod vault;

use std::sync::atomic::{AtomicBool, Ordering};

use exact_runner::Response;
use serde_json::{json, Value};

use crate::shared::api::session::Session;
use crate::shared::infra::secret::Sessions;

use account::{admitted, billing, career_evidence_archived, career_evidence_item, career_evidence_list, consents, legal, memories, profile, settings};
use bots::{bot_json, bot_route, bots, BOTS};
use code::{attachment, code_plugins, code_sessions, github_integration, is_mock_action_id, is_mock_actions, is_mock_publish};
use materials::{applications, document_head, documents, links, material_of, materials, offers, persons, postings, sources};
use vault::vault_response;

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;
const NEVER_EXPIRES: f64 = 4_102_444_800_000.0;

pub fn enabled() -> bool {
    !cfg!(test) && matches!(option_env!("PUSH_BOT_MOCK"), Some("1"))
}

pub fn seed(sessions: &mut Sessions, store: &mut exact_runner::Store) {
    static SEEDED: AtomicBool = AtomicBool::new(false);
    if SEEDED.load(Ordering::Relaxed) {
        return;
    }
    match Sessions::read(store) {
        Ok(None) => {
            let _ = sessions.save(store, &session());
            SEEDED.store(true, Ordering::Relaxed);
        }
        Ok(Some(_)) => SEEDED.store(true, Ordering::Relaxed),
        Err(_) => {}
    }
}

fn session() -> Session {
    Session {
        access_token: "mock-access".into(),
        refresh_token: "mock-refresh".into(),
        access_expires_at: NEVER_EXPIRES,
        user_id: String::new(),
    }
}

pub fn response(method: &str, path: &str, query: &[(String, String)], request_body: Option<&Value>, now: f64) -> Response {
    let path = path.trim_start_matches('/');
    if method == "POST" && path.starts_with("bots/") && path.contains("/approvals/") {
        let card = path.rsplit('/').next().unwrap_or_default();
        let option = request_body.and_then(|body| body.get("optionId")).and_then(Value::as_str).unwrap_or_default();
        let status = if option == "approve" { "APPROVED" } else { "REJECTED" };
        return Response {
            status: 200,
            headers: vec![],
            body: json!({ "data": { "id": card, "status": status, "optionId": option, "jobId": "job-mock" } })
                .to_string()
                .into_bytes(),
        };
    }
    if method == "DELETE" && path == "integrations/github" {
        return Response {
            status: 204,
            headers: vec![],
            body: vec![],
        };
    }
    if method == "GET" && path == "integrations/github/repos" && query.iter().any(|(k, v)| k == "connected" && v == "0") {
        return Response {
            status: 409,
            headers: vec![],
            body: json!({ "error": { "code": "GITHUB_NOT_CONNECTED", "message": "GitHub not connected" } })
                .to_string()
                .into_bytes(),
        };
    }
    if method == "POST" && path == "code/attachments" {
        return Response {
            status: 201,
            headers: vec![],
            body: json!({ "data": attachment(now) }).to_string().into_bytes(),
        };
    }
    if method == "GET" && path.starts_with("code/sessions/") && path.ends_with("/publish") {
        let id = path.trim_start_matches("code/sessions/").trim_end_matches("/publish");
        if !is_mock_publish(id) {
            return Response {
                status: 404,
                headers: vec![],
                body: json!({ "error": { "code": "NO_PUBLISH", "message": "no publish" } }).to_string().into_bytes(),
            };
        }
    }
    if method == "POST" && path.starts_with("code/sessions/") && path.contains("/actions/") {
        let rest = path.trim_start_matches("code/sessions/");
        let mut parts = rest.split('/');
        let session = parts.next().unwrap_or("");
        let _ = parts.next();
        let action_id = parts.next().unwrap_or("");
        let verb = parts.next().unwrap_or("");
        if !is_mock_actions(session) || !is_mock_action_id(action_id) || (verb != "approve" && verb != "discard") {
            return Response {
                status: 404,
                headers: vec![],
                body: json!({ "error": { "code": "NOT_FOUND", "message": "not found" } }).to_string().into_bytes(),
            };
        }
        if session != "mock-actions" {
            return Response {
                status: 409,
                headers: vec![],
                body: json!({ "error": { "code": "ACTION_NOT_PENDING", "message": "already decided" } })
                    .to_string()
                    .into_bytes(),
            };
        }
    }
    if let Some(response) = vault_response(method, path, now) {
        return response;
    }
    if method == "GET" && path.starts_with("code/sessions/") && path.ends_with("/files") {
        let flag = query.iter().find(|(k, _)| k == "query").map(|(_, v)| v.as_str()).unwrap_or("");
        if flag == "__github_not_connected" {
            return Response {
                status: 409,
                headers: vec![],
                body: json!({ "error": { "code": "GITHUB_NOT_CONNECTED", "message": "GitHub not connected" } })
                    .to_string()
                    .into_bytes(),
            };
        }
        if flag == "__empty" {
            return Response {
                status: 200,
                headers: vec![],
                body: json!({ "data": [] }).to_string().into_bytes(),
            };
        }
    }
    Response {
        status: 200,
        headers: vec![],
        body: body(method, path, query, now).to_string().into_bytes(),
    }
}

fn body(method: &str, path: &str, query: &[(String, String)], now: f64) -> Value {
    let path = path.trim_start_matches('/');
    if let Some(rest) = path.strip_prefix("bots/") {
        return bot_route(method, rest, query, now);
    }
    if let Some(body) = github_integration(method, path, query, now) {
        return body;
    }
    if let Some(body) = code_plugins(method, path) {
        return body;
    }
    if let Some(body) = code_sessions(method, path, query, now) {
        return body;
    }
    if method == "GET" {
        if let Some(id) = path.strip_prefix("documents/").filter(|id| !id.is_empty() && !id.contains('/')) {
            return json!({ "data": document_head(id, now) });
        }
    }
    if method == "GET" && path == "career-evidence" {
        return career_evidence_list(now);
    }
    if method == "POST" && path == "career-evidence" {
        return json!({ "data": career_evidence_item("mock-career-new", "USER_PROVIDED", now) });
    }
    if let Some(rest) = path.strip_prefix("career-evidence/") {
        if method == "GET" && !rest.is_empty() && !rest.contains('/') {
            let status = if rest == "mock-career-2" { "USER_PROVIDED" } else { "PENDING" };
            return json!({ "data": career_evidence_item(rest, status, now) });
        }
        if method == "POST" {
            if let Some(id) = rest.strip_suffix("/archive") {
                return json!({ "data": career_evidence_archived(id, now) });
            }
        }
    }
    if let Some(rest) = path.strip_prefix("materials/") {
        let mut parts = rest.split('/');
        let (kind, id) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if method == "GET" && !kind.is_empty() && !id.is_empty() {
            return json!({ "data": material_of(kind, id, now) });
        }
        return json!({ "data": null });
    }
    if let Some(id) = path.strip_prefix("sources/").filter(|id| !id.is_empty() && !id.contains('/')) {
        let file = material_of("file", id, now);
        if method == "GET" {
            return json!({ "data": {
                "id": id,
                "fileName": file["title"],
                "size": file["size"],
                "createdAt": file["updatedAt"],
                "origin": "UPLOAD"
            } });
        }
    }
    match (method, path) {
        ("GET", "me/consents") | ("PUT", "me/consents") | ("PUT", "me/consents/terms") => consents(now),
        ("GET", "legal") => legal(),
        ("GET", "me/bot-access") => admitted(),
        ("POST", "me/bot-access") | ("POST", "me/bot-access/redeem") => admitted(),
        ("GET", "me/bot-access/invites") => json!({ "data": [{ "code": "mock-invite", "url": "push://invite/mock-invite", "usedAt": null }] }),
        ("POST", "me/bot-access/invites") => json!({ "data": { "url": "push://invite/mock-invite" } }),
        ("GET", "me/profile") => profile(),
        ("GET", "me/settings") | ("PATCH", "me/settings") => settings(),
        ("GET", "me/memories") => memories(now),
        ("GET", "me/notice") => json!({ "data": null }),
        ("GET", "me/contact") => json!({ "data": { "phone": "" } }),
        ("GET", "me/offers") => offers(now),
        ("GET", "me/bookmarks") | ("GET", "me/posting-views") | ("GET", "postings") => json!({ "data": postings(now) }),
        ("GET", "me/follows") => json!({ "data": persons() }),
        ("GET", "me/links") => json!({ "data": links(now) }),
        ("GET", "billing") => billing(now),
        ("GET", "bots") => bots(now),
        ("POST", "bots") => json!({ "data": bot_json(&BOTS[1], now) }),
        ("GET", "documents") => json!({ "data": [documents(now)] }),
        ("GET", "sources") => json!({ "data": [sources(now)] }),
        ("GET", "materials") => materials(now, query),
        ("GET", "applications") => applications(now),
        _ => {
            if path.starts_with("me/profile/changes/") {
                return if method == "POST" {
                    json!({ "data": { "undone": true } })
                } else {
                    json!({ "data": { "undone": false } })
                };
            }
            if path.starts_with("documents/") && method == "POST" {
                return json!({ "data": { "documentId": "doc-hub" } });
            }
            json!({ "data": null })
        }
    }
}

pub use stream::{frames, stream_end};

#[cfg(test)]
pub(crate) use cards::{open_code_event, OPEN_CODE_SURFACE_ID};
#[cfg(test)]
use cards::{SITE_SUBMIT_SUMMARY, SITE_SUBMIT_TITLE};
#[cfg(test)]
use exact_runner::Message;
#[cfg(test)]
mod tests;
