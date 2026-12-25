use serde_json::{json, Value};

use super::MINUTE;
use crate::shared::utils::time::iso_string;

fn plugin_view(id: &str, name: &str, description: &str, kind: &str, installed: bool, enabled: bool) -> Value {
    json!({
        "id": id,
        "name": name,
        "description": description,
        "version": if id == "push-app" { "1" } else { "0" },
        "kind": kind,
        "defaultInstalled": id == "push-app",
        "requirements": [],
        "installed": installed,
        "enabled": enabled,
        "installedVersion": if installed { Value::String("1".into()) } else { Value::Null },
        "config": {},
        "ready": installed && enabled,
        "permissions": if id == "push-app" { json!(["tools:push-app"]) } else { json!(["skills"]) },
        "addedPermissions": [],
        "reapprovalRequired": false
    })
}

pub(super) fn github_integration(method: &str, path: &str, query: &[(String, String)], now: f64) -> Option<Value> {
    if ![
        "integrations/github",
        "integrations/github/install",
        "integrations/github/authorize",
        "integrations/github/repos",
    ]
    .contains(&path)
    {
        return None;
    }
    let enabled = query.iter().find(|(k, _)| k == "enabled").is_none_or(|(_, v)| v != "0");
    let connected = query.iter().any(|(k, v)| k == "connected" && v == "1");
    let authorized = connected && query.iter().find(|(k, _)| k == "authorized").is_none_or(|(_, v)| v != "0");
    let user_login = query.iter().find(|(k, _)| k == "login").map(|(_, v)| v.as_str()).unwrap_or("mock-user");
    match (method, path) {
        ("GET", "integrations/github") => Some(json!({ "data": {
            "enabled": enabled,
            "connected": connected,
            "installationId": if connected { json!(1) } else { Value::Null },
            "accountLogin": if connected { json!("mock-user") } else { Value::Null },
            "connectedAt": if connected { json!(iso_string(now)) } else { Value::Null },
            "userAuthorized": authorized,
            "userLogin": if authorized { json!(user_login) } else { Value::Null },
        } })),
        ("POST", "integrations/github/install") => Some(json!({ "data": {
            "installUrl": "https://github.com/apps/mock/installations/new?state=mock-state",
            "state": "mock-state",
            "expiresAt": iso_string(now + 10.0 * MINUTE),
        } })),
        ("POST", "integrations/github/authorize") => Some(json!({ "data": {
            "authorizeUrl": "https://github.com/login/oauth/authorize?state=mock-auth-state",
            "state": "mock-auth-state",
            "expiresAt": iso_string(now + 10.0 * MINUTE),
        } })),
        ("GET", "integrations/github/repos") => Some(json!({ "data": [
            { "fullName": "mock-user/push-bot", "private": false, "defaultBranch": "main" },
            { "fullName": "mock-user/private-repo", "private": true, "defaultBranch": "develop" }
        ] })),
        _ => None,
    }
}

pub(super) fn code_plugins(method: &str, path: &str) -> Option<Value> {
    if method == "GET" && path == "code/plugins" {
        return Some(json!({ "data": [
            plugin_view("pstack", "pstack", "if you want to go fast, go deep first. pstack helps you write less, but higher quality code.", "skill", false, false),
            plugin_view("superpowers", "superpowers", "Core skills library: TDD, debugging, collaboration patterns, and proven techniques", "skill", false, false),
            plugin_view("push-app", "Push App", "Lets the agent use Push app features (postings, profile, calendar, offers) as the signed-in user.", "tools", true, true)
        ] }));
    }
    let rest = path.strip_prefix("code/plugins/")?;
    let mut parts = rest.split('/');
    let id = parts.next().unwrap_or("");
    let action = parts.next().unwrap_or("");
    if method != "POST" || id.is_empty() || parts.next().is_some() {
        return None;
    }
    let (installed, enabled) = match action {
        "install" | "enable" => (true, true),
        "disable" => (true, false),
        "uninstall" => (false, false),
        _ => return None,
    };
    let (name, description, kind) = match id {
        "pstack" => ("pstack", "if you want to go fast, go deep first.", "skill"),
        "superpowers" => ("superpowers", "Core skills library.", "skill"),
        "push-app" => ("Push App", "Lets the agent use Push app features as the signed-in user.", "tools"),
        _ => (id, "", "skill"),
    };
    Some(json!({ "data": plugin_view(id, name, description, kind, installed, enabled) }))
}

pub(super) fn attachment(now: f64) -> Value {
    json!({
        "id": "mock-att-1",
        "name": "mock.png",
        "mediaType": "image/png",
        "kind": "image",
        "sizeBytes": 1024,
        "createdAt": iso_string(now)
    })
}

pub(super) fn code_sessions(method: &str, path: &str, query: &[(String, String)], now: f64) -> Option<Value> {
    if path == "code/sessions" {
        return match method {
            "GET" => Some(json!({ "data": [
                { "id": "mock-publish", "title": "올리기 대기", "status": "completed" },
                { "id": "mock-publish-truncated", "title": "올리기 diff 잘림", "status": "completed" },
                { "id": "mock-published", "title": "올림 (내 계정)", "status": "completed" },
                { "id": "mock-published-app", "title": "올림 (앱)", "status": "completed" },
                { "id": "mock-discarded", "title": "버림", "status": "completed" },
                { "id": "mock-failed", "title": "실패", "status": "failed" },
                { "id": "mock-actions", "title": "작업 대기", "status": "completed" },
                { "id": "mock-actions-done", "title": "작업 완료", "status": "completed" },
                { "id": "mock-actions-failed", "title": "작업 실패", "status": "failed" }
            ] })),
            "POST" => Some(json!({ "data": { "id": "mock-code-1", "title": "Mock 세션", "status": "running", "model": null } })),
            _ => None,
        };
    }
    let rest = path.strip_prefix("code/sessions/")?;
    let mut parts = rest.split('/');
    let id = parts.next().unwrap_or("");
    let action = parts.next().unwrap_or("");
    let sub = parts.next().unwrap_or("");
    let sub2 = parts.next().unwrap_or("");
    match (method, action, sub, sub2) {
        ("GET", "files", "", "") => Some(code_files(query)),
        ("GET", "", "", "") => {
            let messages = if id == "mock-code-1" {
                json!([{ "id": "mock-msg-1", "role": "user", "body": "첨부 확인", "attachments": [attachment(now)] }])
            } else {
                json!([])
            };
            Some(json!({ "data": { "id": id, "title": "Mock 세션", "status": "idle", "model": null, "messages": messages, "events": [] } }))
        }
        ("POST", "stream", "", "") => Some(json!({ "data": { "id": id, "status": "idle" } })),
        ("GET", "publish", "", "") => mock_publish(id, now),
        ("POST", "publish", "approve", "") => mock_publish_action(id, now, "PUBLISHED"),
        ("POST", "publish", "discard", "") => mock_publish_action(id, now, "DISCARDED"),
        ("GET", "actions", "", "") => Some(actions_response(id, now)),
        ("POST", "actions", action_id, "approve") => action_decision(id, action_id, "DONE", now),
        ("POST", "actions", action_id, "discard") => action_decision(id, action_id, "DISCARDED", now),
        _ => None,
    }
}

fn code_files(query: &[(String, String)]) -> Value {
    let q = query.iter().find(|(k, _)| k == "query").map(|(_, v)| v.as_str()).unwrap_or("");
    let all = [
        ("src/main.rs", "file"),
        ("src/lib.rs", "file"),
        ("src/app.rs", "file"),
        ("README.md", "file"),
        ("src", "dir"),
        ("assets", "dir"),
    ];
    let items: Vec<Value> = all
        .iter()
        .filter(|(path, _)| q.is_empty() || path.contains(q))
        .map(|(path, kind)| json!({ "path": path, "kind": kind }))
        .collect();
    json!({ "data": items })
}

pub(super) fn is_mock_publish(id: &str) -> bool {
    matches!(
        id,
        "mock-publish" | "mock-publish-truncated" | "mock-published" | "mock-published-app" | "mock-discarded" | "mock-failed"
    )
}

pub(super) fn publish_files_json() -> Value {
    json!([
        { "path": "src/features/auth/gate.contract", "status": "modified", "added": 8, "removed": 3 },
        { "path": "src/features/code/components/publish.contract", "status": "added", "added": 4, "removed": 1 }
    ])
}

pub(super) fn publish_totals_json() -> Value {
    json!({ "files": 2, "added": 12, "removed": 4 })
}

fn publish_json(id: &str, status: &str, published_as: &str, truncated: bool, now: f64) -> Value {
    json!({ "data": {
        "id": format!("pub-{id}"),
        "status": status,
        "repo": "push-bot",
        "branch": format!("push/code-{id}"),
        "baseBranch": "develop",
        "commitSha": "431676d",
        "title": "로그인 화면 문구 다듬기",
        "summary": "버튼 문구와 오류 안내를 해요체로 맞췄어요.",
        "files": publish_files_json(),
        "totals": publish_totals_json(),
        "diff": "diff --git a/src/features/auth/gate.contract b/src/features/auth/gate.contract\n--- a/src/features/auth/gate.contract\n+++ b/src/features/auth/gate.contract\n@@ -1,2 +1,2 @@\n-old\n+new",
        "diffTruncated": truncated,
        "pullRequest": if status == "PUBLISHED" {
            json!({ "number": 238, "url": "https://github.com/cyjoon/push-bot/pull/238" })
        } else {
            Value::Null
        },
        "publishedAs": if published_as.is_empty() { Value::Null } else { json!(published_as) },
        "error": if status == "FAILED" {
            json!({ "code": "GITHUB_PUSH_FAILED", "message": "GitHub push failed: non-fast-forward" })
        } else {
            Value::Null
        },
        "createdAt": iso_string(now - MINUTE),
        "publishedAt": if status == "PUBLISHED" { json!(iso_string(now)) } else { Value::Null },
    } })
}

fn mock_publish(id: &str, now: f64) -> Option<Value> {
    let (status, published_as, truncated) = match id {
        "mock-publish" => ("PENDING", "", false),
        "mock-publish-truncated" => ("PENDING", "", true),
        "mock-published" => ("PUBLISHED", "user", false),
        "mock-published-app" => ("PUBLISHED", "app", false),
        "mock-discarded" => ("DISCARDED", "", false),
        "mock-failed" => ("FAILED", "", false),
        _ => return None,
    };
    Some(publish_json(id, status, published_as, truncated, now))
}

fn mock_publish_action(id: &str, now: f64, status: &str) -> Option<Value> {
    if !is_mock_publish(id) {
        return None;
    }
    let published_as = if status == "PUBLISHED" {
        if id == "mock-published-app" {
            "app"
        } else {
            "user"
        }
    } else {
        ""
    };
    Some(publish_json(id, status, published_as, false, now))
}

pub(super) fn is_mock_actions(id: &str) -> bool {
    matches!(id, "mock-actions" | "mock-actions-done" | "mock-actions-failed")
}

pub(super) fn is_mock_action_id(id: &str) -> bool {
    matches!(id, "act-merge-1" | "act-issue-1" | "act-comment-1")
}

fn action_json(action_id: &str, status: &str, now: f64) -> Value {
    let (kind, target, title, body, merge, result, acted_as) = match action_id {
        "act-merge-1" => (
            "merge",
            json!({ "kind": "pull_request", "number": 241, "url": "https://github.com/push-dot/push-bot/pull/241" }),
            json!("feat(code): add publish approval card"),
            json!("승인 카드와 diff 시트를 추가했어요."),
            json!({
                "pr": { "number": 241, "url": "https://github.com/push-dot/push-bot/pull/241" },
                "method": "squash",
                "mergeable": "clean",
                "checks": { "state": "success", "passed": 3, "failed": 0, "pending": 0 }
            }),
            if status == "DONE" {
                json!({ "url": "https://github.com/push-dot/push-bot/pull/241", "number": 241, "sha": "abc123", "commentId": null })
            } else {
                Value::Null
            },
            if status == "DONE" { json!("user") } else { Value::Null },
        ),
        "act-issue-1" => (
            "issue",
            json!({ "kind": "repo", "number": null, "url": null }),
            json!("로그인 오류를 고쳐요"),
            json!("로그인 버튼을 누르면 아무 반응이 없어요."),
            Value::Null,
            if status == "DONE" {
                json!({ "url": "https://github.com/push-dot/push-bot/issues/13", "number": 13, "sha": null, "commentId": null })
            } else {
                Value::Null
            },
            if status == "DONE" { json!("app") } else { Value::Null },
        ),
        _ => (
            "comment",
            json!({ "kind": "issue", "number": 13, "url": "https://github.com/push-dot/push-bot/issues/13" }),
            Value::Null,
            json!("재현 절차를 댓글로 남길게요."),
            Value::Null,
            if status == "DONE" {
                json!({ "url": "https://github.com/push-dot/push-bot/issues/13#issuecomment-456", "number": 13, "sha": null, "commentId": 456 })
            } else {
                Value::Null
            },
            if status == "DONE" { json!("user") } else { Value::Null },
        ),
    };
    let error = if status == "FAILED" {
        json!({ "code": "GITHUB_CALL_FAILED", "message": "GitHub call failed" })
    } else {
        Value::Null
    };
    json!({
        "id": action_id,
        "type": kind,
        "status": status,
        "repo": "cyjoon/push-bot",
        "target": target,
        "title": title,
        "body": body,
        "merge": merge,
        "result": result,
        "actedAs": acted_as,
        "error": error,
        "createdAt": iso_string(now - MINUTE),
        "decidedAt": if status == "PENDING" { Value::Null } else { json!(iso_string(now)) },
    })
}

fn actions_response(session: &str, now: f64) -> Value {
    let status = match session {
        "mock-actions" => "PENDING",
        "mock-actions-done" => "DONE",
        "mock-actions-failed" => "FAILED",
        _ => return json!({ "data": [] }),
    };
    json!({ "data": [
        action_json("act-merge-1", status, now),
        action_json("act-issue-1", status, now),
        action_json("act-comment-1", status, now),
    ] })
}

fn action_decision(session: &str, action_id: &str, status: &str, now: f64) -> Option<Value> {
    if !is_mock_actions(session) || !is_mock_action_id(action_id) {
        return None;
    }
    Some(json!({ "data": action_json(action_id, status, now) }))
}
