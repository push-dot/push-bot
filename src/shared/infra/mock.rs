use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use exact_runner::{Message, Response};
use serde_json::{json, Value};

use crate::shared::api::session::Session;
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::constants::LEGAL_VERSION;
use crate::shared::utils::time::iso_string;

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;
const NEVER_EXPIRES: f64 = 4_102_444_800_000.0;

fn sent_turns() -> &'static Mutex<HashMap<String, Vec<Value>>> {
    static SENT: OnceLock<Mutex<HashMap<String, Vec<Value>>>> = OnceLock::new();
    SENT.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remember_turn(bot: &str, item: Value) {
    sent_turns()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(bot.to_string())
        .or_default()
        .push(item);
}

fn sent_turns_of(bot: &str) -> Vec<Value> {
    sent_turns().lock().unwrap_or_else(|e| e.into_inner()).get(bot).cloned().unwrap_or_default()
}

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

pub fn stream_end() -> exact_runner::Outcome {
    exact_runner::Outcome::Response(Response {
        status: 204,
        headers: vec![],
        body: vec![],
    })
}

pub fn frames(request: &exact_runner::Request, now: f64) -> Vec<Message> {
    let turn_id = format!("mock-turn-{}", now as u64);
    let mut frames = raw_frames(request, now, &turn_id);
    if request.method == "POST" {
        let at = iso_string(now);
        let text = serde_json::from_slice::<Value>(&request.body)
            .ok()
            .and_then(|body| body.get("text").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        let message = json!({
            "type": "user_message",
            "id": format!("mock-user-{}", now as u64),
            "text": &text,
            "masked": false,
            "seq": 0,
            "at": &at,
            "turn": &turn_id,
        });
        frames.insert(
            0,
            Message {
                data: message.to_string(),
                ..Message::default()
            },
        );
        if is_generic_stream(&request.url) {
            let bot = bot_of(&request.url);
            let (first, rest) = reply_of(bot);
            remember_turn(bot, turn(&turn_id, &text, &format!("{first}{rest}"), now));
        }
    }
    frames
}

fn is_generic_stream(url: &str) -> bool {
    !url.contains("/code/sessions/mock-actions/") && !url.contains("/code/sessions/mock-publish/") && !matches!(bot_of(url), "mock-vault" | "mock-site-submit")
}

fn raw_frames(request: &exact_runner::Request, now: f64, turn: &str) -> Vec<Message> {
    let at = iso_string(now);
    if request.url.contains("/code/sessions/mock-actions/") {
        return vec![
            Message {
                data: json!({
                    "type": "action_pending",
                    "actionId": "act-merge-1",
                    "actionType": "merge",
                    "repo": "cyjoon/push-bot",
                    "target": { "kind": "pull_request", "number": 241, "url": "https://github.com/push-dot/push-bot/pull/241" },
                    "title": "feat(code): add publish approval card",
                    "seq": 1,
                    "at": &at,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({
                    "type": "action_pending",
                    "actionId": "act-issue-1",
                    "actionType": "issue",
                    "repo": "cyjoon/push-bot",
                    "target": { "kind": "repo", "number": null, "url": null },
                    "title": "로그인 오류를 고쳐요",
                    "seq": 2,
                    "at": &at,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({
                    "type": "action_pending",
                    "actionId": "act-comment-1",
                    "actionType": "comment",
                    "repo": "cyjoon/push-bot",
                    "target": { "kind": "issue", "number": 13, "url": "https://github.com/push-dot/push-bot/issues/13" },
                    "title": null,
                    "seq": 3,
                    "at": &at,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({ "type": "done", "seq": 4, "at": &at }).to_string(),
                ..Message::default()
            },
        ];
    }
    if request.url.contains("/code/sessions/mock-publish/") {
        let files = publish_files_json();
        let totals = publish_totals_json();
        return vec![
            Message {
                data: json!({ "type": "token", "text": "작업을 마쳤어요.", "seq": 1, "at": &at }).to_string(),
                ..Message::default()
            },
            Message {
                data: json!({
                    "type": "publish_pending",
                    "publishId": "pub-mock-publish",
                    "seq": 2,
                    "at": &at,
                    "files": files,
                    "totals": totals,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({ "type": "done", "seq": 3, "at": &at }).to_string(),
                ..Message::default()
            },
        ];
    }
    if bot_of(&request.url) == "mock-vault" {
        return vault_frames(&at);
    }
    if bot_of(&request.url) == "mock-site-submit" {
        return site_submit_frames(&at);
    }
    let (first, rest) = reply_of(bot_of(&request.url));
    let mut frames: Vec<Message> = [(1.0, first), (2.0, rest)]
        .into_iter()
        .map(|(seq, text)| Message {
            data: json!({ "type": "token", "text": text, "seq": seq, "at": &at, "turn": turn }).to_string(),
            ..Message::default()
        })
        .collect();
    frames.push(Message {
        data: json!({ "type": "done", "operation": null, "seq": 3, "at": &at, "turn": turn }).to_string(),
        ..Message::default()
    });
    frames
}

fn bot_of(url: &str) -> &str {
    url.split("/bots/").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or("")
}

fn site_submit_field(label: &str, value: &str, kind: &str) -> Value {
    json!({ "label": label, "value": value, "kind": kind })
}

fn site_submit_fields(count: usize) -> Vec<Value> {
    match count {
        4 => vec![
            site_submit_field("이름", "김푸시", "text"),
            site_submit_field("희망 직무", "백엔드", "select"),
            site_submit_field("이력서", "이력서.pdf", "file"),
            site_submit_field("비밀번호", "••••", "secret"),
        ],
        7 => vec![
            site_submit_field("이름", "김푸시", "text"),
            site_submit_field("희망 직무", "백엔드", "select"),
            site_submit_field("경력", "3년", "text"),
            site_submit_field("이메일", "push@example.co.kr", "text"),
            site_submit_field("전화번호", "010-1234-5678", "text"),
            site_submit_field("이력서", "이력서.pdf", "file"),
            site_submit_field("비밀번호", "••••", "secret"),
        ],
        _ => vec![],
    }
}

fn site_submit_rows(fields: &[Value]) -> Vec<Value> {
    let mut rows = vec![
        json!({ "label": "사이트", "value": "https://example.co.kr/apply/123" }),
        json!({ "label": "누를 버튼", "value": "지원하기" }),
    ];
    rows.extend(fields.iter().map(|field| json!({ "label": field["label"], "value": field["value"] })));
    rows.push(json!({
        "label": "되돌릴 수 없어요",
        "value": "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요."
    }));
    rows
}

const SITE_SUBMIT_TITLE: &str = "사이트에서 제출해요";
const SITE_SUBMIT_SUMMARY: &str = "지원서를 보내기 전에 한 번 더 확인해 주세요.";

fn site_submit_card(id: &str, i: i64, fields: Vec<Value>, with_rows: bool, summary: &str) -> Value {
    let rows = with_rows.then(|| site_submit_rows(&fields));
    let mut card = json!({
        "type": "approval",
        "id": id,
        "kind": "TOOL_ACTION",
        "title": SITE_SUBMIT_TITLE,
        "summary": summary,
        "toolName": "site_submit",
        "args": {
            "i": i,
            "label": "지원하기",
            "url": "https://example.co.kr/apply/123",
            "fields": fields,
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
    });
    if let Some(rows) = rows {
        card["rows"] = json!(rows);
    }
    card
}

fn site_submit_turn(id: &str, i: i64, fields: Vec<Value>, with_rows: bool, summary: &str, now: f64) -> Value {
    let at = iso_string(now);
    let mut card = site_submit_card(id, i, fields, with_rows, summary);
    card["seq"] = json!(1);
    card["at"] = json!(&at);
    json!({
        "id": format!("turn-{id}"),
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": format!("turn-{id}-u"), "text": "지원서를 내 줘", "attachments": [] },
        "answer": null,
        "events": [card],
        "assistant": null
    })
}

fn site_submit_frames(at: &str) -> Vec<Message> {
    let frames = vec![
        site_submit_card("mock-site-4", 3, site_submit_fields(4), true, SITE_SUBMIT_SUMMARY),
        site_submit_card("mock-site-7", 7, site_submit_fields(7), true, SITE_SUBMIT_SUMMARY),
        site_submit_card("mock-site-0", 0, site_submit_fields(0), true, SITE_SUBMIT_SUMMARY),
        site_submit_card("mock-site-no-rows", 3, site_submit_fields(4), false, SITE_SUBMIT_TITLE),
        json!({ "type": "done", "operation": null, "awaiting": "approval" }),
    ];
    frames
        .into_iter()
        .enumerate()
        .map(|(i, mut frame)| {
            let fields = frame.as_object_mut().expect("an object");
            fields.insert("seq".into(), json!(i as f64 + 1.0));
            fields.insert("at".into(), json!(at));
            fields.insert("turn".into(), json!("mock-site-submit-turn"));
            Message {
                data: frame.to_string(),
                ..Message::default()
            }
        })
        .collect()
}

fn evidence_choice(id: &str, evidence_id: &str, summary: &str) -> Value {
    json!({
        "type": "choice",
        "id": id,
        "kind": "EVIDENCE_DRAFT",
        "title": "프로젝트를 경력에 넣을까요?",
        "options": [
            { "id": "add", "label": "넣기" },
            { "id": "edit", "label": "고치기" },
            { "id": "skip", "label": "안 넣기" }
        ],
        "evidenceId": evidence_id,
        "summary": summary
    })
}

fn evidence_turn(now: f64) -> Value {
    let at = iso_string(now);
    let mut event = evidence_choice(
        "mock-evidence-1",
        "mock-career-1",
        "Code 세션에서 로그인 흐름을 고쳤어요. 저장소: example.com/ada/app PR: https://example.com/ada/app/pull/7 바뀐 파일 2개: src/a.ts, src/b.ts",
    );
    event["seq"] = json!(1);
    event["at"] = json!(&at);
    json!({
        "id": "turn-push-evidence",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-push-evidence-u", "text": "Code 결과 정리해 줘", "attachments": [] },
        "answer": null,
        "events": [event],
        "assistant": null
    })
}

fn reply_of(bot: &str) -> (&'static str, &'static str) {
    match bot {
        "toss" => (
            "새벽항해 공고와 이력서를 비교해 봤어요. ",
            "결제·정산 경험이 잘 맞아요. 자기소개서에 트래픽 개선 경험을 한 줄 더 넣을까요?",
        ),
        "carrot" => (
            "모아모빌리티에서 새 공고 2건을 찾았어요. ",
            "백엔드 엔지니어 공고가 지금 경력과 가장 잘 맞아요. 적합도를 볼까요?",
        ),
        "musinsa" => (
            "자기소개서 초안을 다듬었어요. ",
            "성과를 숫자로 바꾼 문장 세 개를 봐 주세요. 마음에 드는 문장을 골라 주시면 이어서 고칠게요.",
        ),
        "kakao" => (
            "한결소프트 면접 예상 질문을 정리했어요. ",
            "기술 질문 다섯 개와 경험 질문 세 개예요. 하나씩 답변을 연습해 볼까요?",
        ),
        "green" => (
            "푸른들푸드에서 새 공고 1건을 찾았어요. ",
            "품질 관리 직무가 지금 경력과 잘 맞아요. 공고 내용을 정리해 볼까요?",
        ),
        "daon" => (
            "다온페이 결제 백엔드 공고를 정리했어요. ",
            "결제·정산 경험이 강점으로 보여요. 자격 요건부터 볼까요?",
        ),
        _ => ("확인했어요. ", "자료함과 프로필을 함께 보고 다음에 할 일을 정리해 드릴게요."),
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

fn bot_route(method: &str, rest: &str, query: &[(String, String)], now: f64) -> Value {
    let mut parts = rest.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    let third = parts.next().unwrap_or("");
    match (method, first, second, third) {
        ("GET", "search", _, _) => json!({ "data": { "bots": [], "messages": [], "botTotal": 0, "messageTotal": 0 } }),
        ("POST", "link-preview", _, _) => json!({ "data": { "status": "not_found" } }),
        ("GET", id, "", _) if !id.is_empty() => json!({ "data": bot_json(bot_of_id(id), now) }),
        ("PATCH", id, "", _) if !id.is_empty() => json!({ "data": bot_json(bot_of_id(id), now) }),
        ("DELETE", id, "", _) if !id.is_empty() => json!({ "data": null }),
        ("POST", _id, "read", _) => json!({ "data": null }),
        ("GET", id, "transcript", "") => transcript(id, now),
        ("GET", id, "transcript", "matches") => transcript_matches(id, query, now),
        ("DELETE", _, "transcript", _) => json!({ "data": null }),
        ("POST", _, "stream", "cancel") => json!({ "data": { "resumable": false } }),
        _ => json!({ "data": null }),
    }
}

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

fn github_integration(method: &str, path: &str, query: &[(String, String)], now: f64) -> Option<Value> {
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

fn code_plugins(method: &str, path: &str) -> Option<Value> {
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

fn attachment(now: f64) -> Value {
    json!({
        "id": "mock-att-1",
        "name": "mock.png",
        "mediaType": "image/png",
        "kind": "image",
        "sizeBytes": 1024,
        "createdAt": iso_string(now)
    })
}

fn code_sessions(method: &str, path: &str, query: &[(String, String)], now: f64) -> Option<Value> {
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

fn is_mock_publish(id: &str) -> bool {
    matches!(
        id,
        "mock-publish" | "mock-publish-truncated" | "mock-published" | "mock-published-app" | "mock-discarded" | "mock-failed"
    )
}

fn publish_files_json() -> Value {
    json!([
        { "path": "src/features/auth/gate.contract", "status": "modified", "added": 8, "removed": 3 },
        { "path": "src/features/code/components/publish.contract", "status": "added", "added": 4, "removed": 1 }
    ])
}

fn publish_totals_json() -> Value {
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

fn is_mock_actions(id: &str) -> bool {
    matches!(id, "mock-actions" | "mock-actions-done" | "mock-actions-failed")
}

fn is_mock_action_id(id: &str) -> bool {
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

fn admitted() -> Value {
    json!({ "data": { "status": "ADMITTED", "phoneVerified": true, "invitesLeft": 2 } })
}

fn legal() -> Value {
    let document = |path: &str| {
        json!({
            "version": LEGAL_VERSION,
            "effectiveOn": "2027-01-20",
            "url": format!("https://push.devcyjoon.tech/{path}/{LEGAL_VERSION}"),
        })
    };
    json!({ "data": {
        "version": LEGAL_VERSION,
        "effectiveOn": "2027-01-20",
        "documents": {
            "termsOfService": document("terms"),
            "privacyPolicy": document("privacy"),
            "privacyConsent": document("privacy-consent"),
            "marketingConsent": document("marketing-consent"),
            "paidTerms": document("paid-terms"),
        },
        "previous": null,
    } })
}

fn consents(now: f64) -> Value {
    let at = iso_string(now - 30.0 * DAY);
    json!({
        "data": {
            "terms": {
                "version": LEGAL_VERSION,
                "termsValid": true,
                "age14At": at,
                "serviceTermsAt": at,
                "privacyAt": at,
                "marketing": false,
                "marketingAt": null
            },
            "referenceData": true,
            "conversationMemory": { "enabled": true }
        }
    })
}

fn profile() -> Value {
    json!({
        "data": {
            "userId": "mock-user",
            "displayName": "김서연",
            "headline": "백엔드 개발자를 준비하고 있어요",
            "intro": "결제와 정산 시스템을 만드는 백엔드 개발자를 준비하고 있어요. 작은 개선을 오래 쌓는 습관을 들이고 있어요.",
            "tenureYears": 0,
            "avatarUrl": null,
            "skills": ["Kotlin", "Spring Boot", "PostgreSQL", "Kafka", "AWS"],
            "careers": [
                {
                    "company": "새벽항해",
                    "role": "백엔드 인턴",
                    "startedOn": "2025-06-02",
                    "endedOn": "2025-12-26",
                    "description": "결제 정산 배치의 실패 알림을 정리해 재처리 시간을 줄였어요."
                },
                {
                    "company": "한결소프트",
                    "role": "서버 개발 인턴",
                    "startedOn": "2024-07-01",
                    "endedOn": "2024-08-30",
                    "description": "사내 검색 API 응답 시간을 재는 스크립트를 만들었어요."
                }
            ]
        }
    })
}

fn career_evidence_item(id: &str, status: &str, now: f64) -> Value {
    let pending = status == "PENDING";
    json!({
        "id": id,
        "revision": 1,
        "kind": "PROJECT",
        "title": if pending { "Push Bot 프로젝트" } else { "검색 API 개선" },
        "sourceText": if pending {
            "Code 세션에서 로그인 흐름을 고쳤어요. 저장소: example.com/ada/app PR: https://example.com/ada/app/pull/7 바뀐 파일 2개: src/a.ts, src/b.ts"
        } else {
            "검색 API 응답 시간을 절반으로 줄였어요."
        },
        "sourceUrl": if pending { json!("https://example.com/ada/app/pull/7") } else { json!("https://example.com/ada/app") },
        "skills": ["Rust"],
        "verificationStatus": status,
        "provenance": {
            "sourceId": null,
            "projectEvidenceId": null,
            "contentHash": "",
            "sourceLocation": null,
            "codeSessionId": "mock-session",
            "prUrl": if pending { json!("https://example.com/ada/app/pull/7") } else { Value::Null }
        },
        "supersedesId": null,
        "archived": false,
        "createdAt": iso_string(now - DAY),
        "updatedAt": iso_string(now - DAY)
    })
}

fn career_evidence_list(now: f64) -> Value {
    json!({
        "data": [
            career_evidence_item("mock-career-1", "PENDING", now),
            career_evidence_item("mock-career-2", "USER_PROVIDED", now)
        ],
        "page": { "nextCursor": null, "hasMore": false }
    })
}

fn career_evidence_archived(id: &str, now: f64) -> Value {
    let mut item = career_evidence_item(id, "PENDING", now);
    item["archived"] = json!(true);
    item["revision"] = json!(2);
    item
}

fn settings() -> Value {
    json!({
        "data": {
            "defaultTone": "as_is",
            "aiAccessMode": "AUTO",
            "locale": "ko",
            "profilePublic": true,
            "notifyDeadline": true,
            "notifyOffer": true,
            "notifyComment": false,
            "notifyAiDone": true,
            "notifyApplicationStage": true,
            "allowAiReadMyFiles": true
        }
    })
}

fn memories(now: f64) -> Value {
    json!({
        "data": [
            { "id": "mem-1", "text": "결제·정산 백엔드 5년차예요.", "updatedAt": iso_string(now - 2.0 * DAY) },
            { "id": "mem-2", "text": "다음 이직은 핀테크나 커머스 백엔드를 보고 있어요.", "updatedAt": iso_string(now - 9.0 * DAY) },
            { "id": "mem-3", "text": "이력서는 간결한 문장을 좋아해요.", "updatedAt": iso_string(now - 21.0 * DAY) }
        ]
    })
}

fn billing(now: f64) -> Value {
    json!({
        "data": {
            "plan": "PRO",
            "monthlyMicroCredits": 600000,
            "spentMicroCredits": 234000,
            "creditsRefillAt": iso_string(now + 11.0 * DAY),
            "topupMicroCredits": 9000000,
            "paymentsEnabled": true,
            "usageByBot": [
                { "id": "toss", "name": "새벽항해", "usedMicroCredits": 96000 },
                { "id": "carrot", "name": "모아모빌리티", "usedMicroCredits": 60000 },
                { "id": "musinsa", "name": "온결헬스", "usedMicroCredits": 48000 },
                { "id": "push", "name": "Push Bot", "usedMicroCredits": 30000 }
            ]
        }
    })
}

struct MockBot {
    id: &'static str,
    name: &'static str,
    color: Option<&'static str>,
    preview: &'static str,
    unread: bool,
    minutes_ago: f64,
    posting: Option<(&'static str, &'static str)>,
    fit: Option<f64>,
}

static BOTS: [MockBot; 16] = [
    MockBot {
        id: "push",
        name: "Push Bot",
        color: None,
        preview: "",
        unread: false,
        minutes_ago: 1.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "toss",
        name: "새벽항해",
        color: Some("violet"),
        preview: "백엔드 엔지니어 공고, 서류 마감이 내일이에요",
        unread: true,
        minutes_ago: 0.0,
        posting: Some(("posting-toss", "백엔드 엔지니어")),
        fit: Some(82.0),
    },
    MockBot {
        id: "carrot",
        name: "모아모빌리티",
        color: Some("coral"),
        preview: "백엔드 엔지니어 서류 합격 소식이에요",
        unread: true,
        minutes_ago: 12.0,
        posting: Some(("posting-carrot", "백엔드 엔지니어")),
        fit: Some(74.0),
    },
    MockBot {
        id: "musinsa",
        name: "온결헬스",
        color: Some("gray"),
        preview: "자기소개서에서 고친 문장 세 개를 보냈어요",
        unread: false,
        minutes_ago: 3.0 * 60.0,
        posting: Some(("posting-musinsa", "플랫폼 엔지니어")),
        fit: Some(68.0),
    },
    MockBot {
        id: "kakao",
        name: "한결소프트",
        color: Some("amber"),
        preview: "서버 개발자 면접 예상 질문을 정리했어요",
        unread: false,
        minutes_ago: 30.0 * 60.0,
        posting: Some(("posting-kakao", "서버 개발자")),
        fit: Some(61.0),
    },
    MockBot {
        id: "green",
        name: "푸른들푸드",
        color: Some("green"),
        preview: "품질 관리 직무 공고를 새로 찾았어요",
        unread: false,
        minutes_ago: 50.0 * 60.0,
        posting: Some(("posting-green", "식품 품질 관리")),
        fit: Some(77.0),
    },
    MockBot {
        id: "daon",
        name: "다온페이",
        color: Some("blue"),
        preview: "결제 백엔드 공고의 자격 요건을 정리했어요",
        unread: false,
        minutes_ago: 5.0 * 24.0 * 60.0,
        posting: Some(("posting-daon", "결제 백엔드 엔지니어")),
        fit: Some(88.0),
    },
    MockBot {
        id: "mock-file",
        name: "긴 파일 미리보기",
        color: Some("blue"),
        preview: "자기소개서 초안과 이력서 변경을 보냈어요",
        unread: false,
        minutes_ago: 5.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-brown",
        name: "브라운",
        color: Some("brown"),
        preview: "채용 공고 링크를 보냈어요",
        unread: false,
        minutes_ago: 10.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-open-code",
        name: "Code 기획서",
        color: Some("violet"),
        preview: "이 기획서로 Code에서 만들까요?",
        unread: true,
        minutes_ago: 2.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-stage-change",
        name: "단계 변경",
        color: Some("violet"),
        preview: "지원 단계를 바꿔요",
        unread: true,
        minutes_ago: 1.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-tool-error",
        name: "도구 오류",
        color: Some("gray"),
        preview: "일정을 불러오지 못했어요. 잠시 뒤에 다시 시도해 주세요.",
        unread: false,
        minutes_ago: 1.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-4",
        name: "사이트 제출 4",
        color: Some("blue"),
        preview: SITE_SUBMIT_SUMMARY,
        unread: false,
        minutes_ago: 6.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-7",
        name: "사이트 제출 7",
        color: Some("violet"),
        preview: SITE_SUBMIT_SUMMARY,
        unread: false,
        minutes_ago: 7.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-0",
        name: "사이트 제출 0",
        color: Some("coral"),
        preview: SITE_SUBMIT_SUMMARY,
        unread: false,
        minutes_ago: 8.0,
        posting: None,
        fit: None,
    },
    MockBot {
        id: "mock-site-no-rows",
        name: "사이트 제출 요약",
        color: Some("gray"),
        preview: SITE_SUBMIT_TITLE,
        unread: false,
        minutes_ago: 9.0,
        posting: None,
        fit: None,
    },
];

fn bot_of_id(id: &str) -> &'static MockBot {
    BOTS.iter().find(|bot| bot.id == id).unwrap_or(&BOTS[1])
}

fn bot_json(bot: &MockBot, now: f64) -> Value {
    let push = bot.color.is_none();
    let (kind, company) = if push { ("push", "") } else { ("company", bot.name) };
    let activity_at = iso_string(now - bot.minutes_ago * MINUTE);
    json!({
        "id": bot.id,
        "kind": kind,
        "displayName": bot.name,
        "companyName": company,
        "color": bot.color,
        "postingId": bot.posting.map(|p| p.0),
        "notificationsMuted": false,
        "revision": 3,
        "createdAt": iso_string(now - 40.0 * DAY),
        "lastActivityAt": &activity_at,
        "lastMessage": { "preview": bot.preview, "at": &activity_at, "fromBot": true },
        "unread": bot.unread,
        "activity": null,
        "outcome": null,
        "posting": bot.posting.map(|(id, title)| json!({
            "id": id,
            "title": title,
            "deadline": iso_string(now + 5.0 * DAY),
            "closed": false
        })),
        "fit": bot.fit.map(|score| json!({ "score": score })),
        "materialCount": 5,
        "allowedSites": [
            { "id": "site-example", "host": "example.com", "allowedAt": iso_string(now - 6.0 * DAY), "kind": "posting" }
        ]
    })
}

const PROMO_BOT_IDS: [&str; 7] = ["push", "toss", "carrot", "musinsa", "kakao", "green", "daon"];

fn promo_bots() -> Vec<&'static MockBot> {
    BOTS.iter().filter(|bot| PROMO_BOT_IDS.contains(&bot.id)).collect()
}

fn bots(now: f64) -> Value {
    let visible: Vec<&MockBot> = if enabled() { promo_bots() } else { BOTS.iter().collect() };
    json!({
        "data": visible.iter().map(|bot| bot_json(bot, now)).collect::<Vec<_>>(),
        "limit": { "plan": "PRO", "max": 10, "used": 4, "table": { "FREE": 3, "PRO": 10, "ULTRA": 50 } }
    })
}

fn turn(id: &str, user: &str, answer: &str, at: f64) -> Value {
    let at = iso_string(at);
    json!({
        "id": id,
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": format!("{id}-u"), "text": user, "attachments": [] },
        "answer": null,
        "events": [{ "type": "token", "text": answer, "seq": 1, "at": &at }],
        "assistant": { "messageId": format!("{id}-a"), "text": answer, "sources": [] }
    })
}

fn a2ui_event(kind: &str, surface_id: &str, component: Value, seq: u64, at: &str) -> Value {
    json!({
        "type": "a2ui",
        "kind": kind,
        "surfaceId": surface_id,
        "messages": [
            { "version": "v0.9.1", "createSurface": { "surfaceId": surface_id, "catalogId": "https://push.app/a2ui/catalogs/push/v1/catalog.json" } },
            { "version": "v0.9.1", "updateComponents": { "surfaceId": surface_id, "components": [component] } },
            { "version": "v0.9.1", "updateDataModel": { "surfaceId": surface_id, "path": "/", "value": {} } }
        ],
        "seq": seq,
        "at": at
    })
}

pub(crate) const OPEN_CODE_SURFACE_ID: &str = "mock-open-code-choice";

pub(crate) fn open_code_event(seq: u64, at: &str) -> Value {
    let id = OPEN_CODE_SURFACE_ID;
    json!({
        "type": "a2ui",
        "kind": "choice",
        "surfaceId": id,
        "messages": [
            { "version": "1.0", "createSurface": { "surfaceId": id, "catalogId": "https://push.app/a2ui/catalogs/push/v1/catalog.json" } },
            { "version": "1.0", "updateComponents": { "surfaceId": id, "components": [{
                "id": "root",
                "component": "PushChoice",
                "questions": [{
                    "id": "q",
                    "title": "이 기획서로 Code에서 만들까요?",
                    "choices": [
                        { "id": "code", "label": "Code로 만들기" },
                        { "id": "close", "label": "닫기" }
                    ]
                }],
                "answer": "pick",
                "open": { "@path": "/open" },
                "picked": { "@path": "/picked" },
                "selected": { "@path": "/selected" }
            }] } },
            { "version": "1.0", "updateDataModel": { "surfaceId": id, "path": "/", "value": {
                "open": true,
                "picked": [],
                "selected": { "q": [] }
            } } }
        ],
        "seq": seq,
        "at": at
    })
}

fn stage_change_card(id: &str) -> Value {
    json!({
        "type": "approval",
        "id": id,
        "kind": "TOOL_ACTION",
        "title": "지원 단계를 바꿔요",
        "summary": "지원 단계를 바꿔요",
        "toolName": "update_application_stage",
        "args": {
            "application_id": "9f1c0b6e-1f6a-4b1e-9a7f-0b0a1f2f3c4d",
            "stage": "INTERVIEW",
            "note": "면접 일정 조율"
        },
        "options": [
            { "id": "approve", "label": "실행" },
            { "id": "reject", "label": "닫기" }
        ],
        "rows": [
            { "label": "지원", "value": "백엔드 엔지니어" },
            { "label": "단계", "value": "서류 심사 → 면접" },
            { "label": "메모", "value": "면접 일정 조율" }
        ]
    })
}

fn stage_change_turn(now: f64) -> Value {
    let at = iso_string(now);
    let mut card = stage_change_card("mock-stage-card");
    let fields = card.as_object_mut().expect("an object");
    fields.insert("seq".into(), json!(2));
    fields.insert("at".into(), json!(&at));
    fields.insert("turn".into(), json!("turn-mock-stage-change"));
    json!({
        "id": "turn-mock-stage-change",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-stage-change-u", "text": "지원 단계를 면접으로 바꿔 줘", "attachments": [] },
        "answer": null,
        "events": [
            { "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": &at, "for": "answer", "cardId": "mock-stage-card", "seq": 1, "at": &at },
            card,
            { "type": "done", "operation": null, "awaiting": "approval", "seq": 3, "at": &at }
        ],
        "assistant": null
    })
}

fn tool_error_turn(now: f64) -> Value {
    let at = iso_string(now);
    let reply = "일정을 불러오지 못했어요. 잠시 뒤에 다시 시도해 주세요.";
    json!({
        "id": "turn-mock-tool-error",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-tool-error-u", "text": "Show my schedule for this week.", "attachments": [] },
        "answer": null,
        "events": [
            { "type": "tool", "name": "read", "state": "err", "summary": "일정 읽기", "result": { "error": "VALIDATION_ERROR" }, "seq": 1, "at": &at },
            { "type": "token", "text": reply, "seq": 2, "at": &at },
            { "type": "done", "operation": null, "seq": 3, "at": &at }
        ],
        "assistant": { "messageId": "turn-mock-tool-error-a", "text": reply, "sources": [] }
    })
}

fn open_code_turn(now: f64) -> Value {
    let at = iso_string(now);
    let plan = "# 포트폴리오 사이트\n\n첫 화면에 이름과 대표 프로젝트를 보여 줘요.";
    json!({
        "id": "turn-mock-open-code",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-open-code-u", "text": "포트폴리오 사이트 만들어 줘", "attachments": [] },
        "answer": null,
        "events": [
            { "type": "token", "text": plan, "seq": 1, "at": &at },
            { "type": "status", "text": "답을 기다리고 있어요", "phase": "waiting", "since": &at, "for": "answer", "cardId": OPEN_CODE_SURFACE_ID, "seq": 2, "at": &at },
            open_code_event(3, &at),
            { "type": "done", "operation": null, "seq": 4, "at": &at }
        ],
        "assistant": { "messageId": "turn-mock-open-code-a", "text": plan, "sources": [] }
    })
}

fn long_file_turn(now: f64) -> Value {
    let at = iso_string(now);
    let document = json!({
        "id": "root",
        "component": "PushDocument",
        "status": "writing",
        "title": "자기소개서 초안",
        "name": "자기소개서.md",
        "meta": "",
        "lines": [
            "안녕하세요. 백엔드 개발자 김푸시예요.",
            "저는 결제와 정산 시스템을 만들어요.",
            "처음에는 작은 배치 프로그램부터 맡았어요.",
            "매일 밤 실패한 거래를 다시 맞췄어요.",
            "그러다 보니 데이터가 어긋나는 이유를 빨리 찾아요.",
            "작년에는 정산 배치를 실시간 처리로 바꿨어요.",
            "하루 200만 건을 처리하면서도 오류를 줄였어요.",
            "팀에서는 주로 API 설계와 코드 리뷰를 맡아요.",
            "새로 온 동료가 길을 잃지 않게 문서를 남겨요.",
            "장애가 나면 로그부터 차분히 읽어요.",
            "고객 문의를 개발 언어로 옮기는 일도 좋아해요.",
            "이번에는 검색 API의 응답 속도를 절반으로 줄였어요.",
            "캐시를 넣기 전에 쿼리부터 다시 살폈어요.",
            "숫자로 확인한 뒤에야 변경을 배포했어요.",
            "협업할 때는 짧게 자주 이야기해요.",
            "모르는 것은 모른다고 말하고 바로 물어봐요.",
            "퇴근 후에는 동네 러닝을 해요.",
            "꾸준히 달리는 만큼 꾸준히 코드를 써요.",
            "귀사의 서비스에서 결제 경험을 넓히고 싶어요.",
            "특히 대규모 트래픽을 다루는 팀에 끌려요.",
            "제가 만든 기능이 사용자 하루를 편하게 했으면 해요.",
            "작은 개선을 오래 쌓는 개발자가 되고 싶어요.",
            "함께 일하게 된다면 먼저 신뢰를 쌓을게요.",
            "맡은 일은 끝까지 책임지고 마무리해요.",
            "궁금한 점은 편하게 물어봐 주세요.",
            "감사합니다."
        ]
    });
    let diff = json!({
        "id": "root",
        "component": "PushDiff",
        "title": "이력서 변경",
        "lines": [
            { "sign": "", "text": "경력" },
            { "sign": "", "text": "백엔드 개발자 · 3년차" },
            { "sign": "-", "text": "결제 시스템을 개발하고 유지보수했습니다." },
            { "sign": "+", "text": "결제·정산 시스템을 개발하고 운영했어요." },
            { "sign": "-", "text": "배치 작업을 개선했습니다." },
            { "sign": "+", "text": "정산 배치를 실시간 처리로 바꿨어요." },
            { "sign": "+", "text": "하루 200만 건을 안정적으로 처리했어요." },
            { "sign": "", "text": "주요 프로젝트" },
            { "sign": "", "text": "검색 API 개선" },
            { "sign": "-", "text": "검색 속도를 개선했습니다." },
            { "sign": "+", "text": "검색 API 응답 속도를 절반으로 줄였어요." },
            { "sign": "+", "text": "쿼리를 다시 설계하고 캐시를 적용했어요." },
            { "sign": "", "text": "협업" },
            { "sign": "-", "text": "코드 리뷰에 참여했습니다." },
            { "sign": "+", "text": "API 설계와 코드 리뷰를 맡았어요." },
            { "sign": "+", "text": "새 동료를 위해 온보딩 문서를 남겼어요." },
            { "sign": "", "text": "기술" },
            { "sign": "", "text": "Go, PostgreSQL, Redis" },
            { "sign": "-", "text": "AWS EC2를 사용했습니다." },
            { "sign": "+", "text": "AWS ECS로 배포 환경을 옮겼어요." },
            { "sign": "", "text": "자기소개" },
            { "sign": "-", "text": "성실하고 책임감 있는 개발자입니다." },
            { "sign": "+", "text": "작은 개선을 오래 쌓는 개발자예요." },
            { "sign": "+", "text": "숫자로 확인한 뒤에 배포해요." },
            { "sign": "", "text": "학력" },
            { "sign": "", "text": "컴퓨터공학을 전공했어요." }
        ]
    });
    json!({
        "id": "turn-mock-file-1",
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": "turn-mock-file-1-u", "text": "자기소개서랑 이력서 손봐 줘", "attachments": [] },
        "answer": null,
        "events": [
            a2ui_event("paper", "paper1", document, 1, &at),
            a2ui_event("diff", "diff1", diff, 2, &at),
            { "type": "token", "text": "자기소개서 초안과 이력서 변경을 준비했어요.\n\n[이력서 초안 v1](/documents/d1) · 미리보기", "seq": 3, "at": &at }
        ],
        "assistant": null
    })
}

fn transcript(bot: &str, now: f64) -> Value {
    let mut turns = match bot {
        "push" => vec![
            evidence_turn(now - 1.0 * HOUR),
            turn(
                "turn-push-1",
                "이번 주에 지원할 공고 정리해 줘",
                "## 이번 주 지원\n- **새벽항해** 백엔드 엔지니어 · 목요일 마감\n- **모아모빌리티** 백엔드 엔지니어 · 다음 주 월요일 마감\n\n새벽항해 공고부터 서류를 맞춰 볼까요?",
                now - 26.0 * HOUR,
            ),
        ],
        "toss" => vec![turn(
            "turn-toss-1",
            "이 공고 정리해 줘. 내 이력서랑 맞는 포인트도 같이 봐 줘.",
            "새벽항해 백엔드 엔지니어 공고를 정리했어요.\n\n## 자격 요건\n- 백엔드 개발 경력 3년 이상\n- Kotlin 또는 Java로 API를 만들어 본 경험\n- 관계형 데이터베이스를 다뤄 본 경험\n- 협업할 때 진행 상황을 먼저 공유하는 습관\n\n## 우대 사항\n- 결제·정산처럼 정확성이 중요한 서비스를 운영해 본 경험\n- 대용량 트래픽을 처리해 본 경험\n- 테스트 코드를 꾸준히 작성해 온 경험\n\n## 준비할 것\n- 이력서에서 결제·정산 경험을 첫 문단으로 옮기기\n- 트래픽 개선 전후 수치를 한 줄로 정리하기\n- 지원 동기에 새벽항해의 항해 비유를 억지로 넣지 않기",
            now - 3.0 * HOUR,
        )],
        "carrot" => vec![
            turn(
                "turn-carrot-2",
                "적합도도 볼래",
                "적합도는 **74점**이에요. 검색 API 경험이 강점으로 잡혔어요.",
                now - 42.0 * MINUTE,
            ),
            turn(
                "turn-carrot-1",
                "새 공고 찾아 줘",
                "모아모빌리티에서 백엔드 공고 두 건을 찾았어요. 지금 경력과 가장 잘 맞는 건 **백엔드 엔지니어** 공고예요.",
                now - 5.0 * HOUR,
            ),
        ],
        "musinsa" => vec![turn(
            "turn-musinsa-1",
            "이 문단 좀 고쳐 줘\n\n저는 대학 때부터 개발에 관심이 많았고 여러 프로젝트를 통해 다양한 경험을 쌓았습니다. 특히 팀 프로젝트에서 맡은 바 책임을 다해 좋은 결과를 낼 수 있었습니다. 입사 후에도 성실히 노력하는 인재가 되겠습니다.",
            "이렇게 바꾸면 어때요?\n\n> 교내 중고 거래 앱을 만들며 첫 배포를 경험했어요. 결제 오류를 줄이려고 밤새 로그를 뒤졌고, 그 과정에서 문제를 끝까지 붙드는 습관이 생겼어요. 한결소프트에서도 고객 문의가 들어오면 재현부터 하고 원인을 찾아 공유하겠습니다.\n\n## 고친 이유\n- **추상적인 표현을 구체적 경험으로 바꿨어요.** \"다양한 경험\"보다 프로젝트 하나가 더 기억에 남아요.\n- **회사에서 할 일을 마지막 문장에 넣었어요.** 입사 후 포부가 직무와 이어져요.\n- **해요체로 통일했어요.** 자기소개서 전체 톤과 맞추기 쉬워요.",
            now - 3.0 * HOUR,
        )],
        "kakao" => vec![],
        "green" => vec![turn(
            "turn-green-1",
            "푸른들푸드 품질 관리 공고에서 뭘 준비하면 좋을까?",
            "푸른들푸드 품질 관리 공고를 보면 준비할 것이 보여요.\n\n- **자격 요건** 식품위생법을 이해하고 품질 검사 성적서를 다뤄 본 경험\n- **우대 사항** 생산 라인 개선이나 불량률 감소를 숫자로 보여 준 경험\n- **준비할 것** 학교 프로젝트에서 기준을 세우고 검사한 사례 한 가지\n\n경험을 한 문단으로 정리해 볼까요?",
            now - 50.0 * HOUR,
        )],
        "daon" => vec![turn(
            "turn-daon-1",
            "다온페이 결제 백엔드 공고 자격 요건 알려 줘",
            "다온페이 결제 백엔드 엔지니어 공고의 자격 요건이에요.\n\n- 결제나 정산 도메인에서 일해 본 경험\n- Kotlin과 Spring Boot로 API를 만든 경험\n- 장애가 나도 데이터가 어긋나지 않게 설계한 경험\n\n우대 사항은 대규모 결제 트래픽과 메시지 큐 운영 경험이에요.",
            now - 5.0 * DAY,
        )],
        "mock-file" => vec![long_file_turn(now - 5.0 * MINUTE)],
        "mock-brown" => vec![turn(
            "turn-mock-brown-1",
            "채용 공고 링크랑 파일명 확인해 줘",
            "브라운 채용 공고는 [새벽항해 채용](https://example.com/careers)에서 볼 수 있어요.\n\n전체 공고는 https://example.com/careers/jobs 에 있어요. 참고 파일은 `qa-1.txt`예요.",
            now - 10.0 * MINUTE,
        )],
        "mock-open-code" => vec![open_code_turn(now - 2.0 * MINUTE)],
        "mock-stage-change" => vec![stage_change_turn(now - 1.0 * MINUTE)],
        "mock-tool-error" => vec![tool_error_turn(now - 1.0 * MINUTE)],
        "mock-site-4" => vec![site_submit_turn(
            "mock-site-4",
            3,
            site_submit_fields(4),
            true,
            SITE_SUBMIT_SUMMARY,
            now - 6.0 * MINUTE,
        )],
        "mock-site-7" => vec![site_submit_turn(
            "mock-site-7",
            7,
            site_submit_fields(7),
            true,
            SITE_SUBMIT_SUMMARY,
            now - 7.0 * MINUTE,
        )],
        "mock-site-0" => vec![site_submit_turn(
            "mock-site-0",
            0,
            site_submit_fields(0),
            true,
            SITE_SUBMIT_SUMMARY,
            now - 8.0 * MINUTE,
        )],
        "mock-site-no-rows" => vec![site_submit_turn(
            "mock-site-no-rows",
            3,
            site_submit_fields(4),
            false,
            SITE_SUBMIT_TITLE,
            now - 9.0 * MINUTE,
        )],
        _ => vec![],
    };
    let sent = sent_turns_of(bot);
    if !sent.is_empty() {
        turns.extend(sent.into_iter().rev());
        turns.sort_by(|a, b| b["createdAt"].as_str().cmp(&a["createdAt"].as_str()));
    }
    json!({ "data": turns, "page": { "nextCursor": null, "hasMore": false }, "live": null })
}

fn transcript_matches(bot: &str, query: &[(String, String)], now: f64) -> Value {
    let needle = query.iter().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_lowercase()).unwrap_or_default();
    let mut items = vec![];
    if !needle.is_empty() {
        let transcript = transcript(bot, now);
        for turn in transcript["data"].as_array().into_iter().flatten() {
            for side in ["user", "assistant"] {
                let message = &turn[side];
                let text = message["text"].as_str().unwrap_or_default().to_lowercase();
                if text.contains(&needle) {
                    items.push(json!({
                        "messageId": message["messageId"],
                        "turnId": turn["id"],
                        "at": turn["createdAt"]
                    }));
                }
            }
        }
    }
    items.reverse();
    json!({ "data": { "total": items.len(), "items": items } })
}

fn offers(now: f64) -> Value {
    json!({
        "data": [
            {
                "id": "offer-toss",
                "status": "SENT",
                "message": "안녕하세요! 새벽항해에서 결제 정산 시스템을 함께 만들 백엔드 엔지니어를 찾고 있어요. 편하실 때 이야기 나눌 수 있을까요?",
                "createdAt": iso_string(now - 2.0 * HOUR),
                "sender": { "displayName": "김민수" },
                "posting": { "id": "posting-toss", "company": "새벽항해", "title": "백엔드 엔지니어" }
            },
            {
                "id": "offer-carrot",
                "status": "READ",
                "message": "모아모빌리티 백엔드 팀에서 커피챗 제안드려요. 검색 API 경험을 듣고 싶어요.",
                "createdAt": iso_string(now - 9.0 * HOUR),
                "sender": { "displayName": "박지영" },
                "posting": { "id": "posting-carrot", "company": "모아모빌리티", "title": "백엔드 엔지니어" }
            },
            {
                "id": "offer-musinsa",
                "status": "SENT",
                "message": "온결헬스 플랫폼 팀에서 함께 일하고 싶어 연락드렸어요. 짧게 통화 가능하실까요?",
                "createdAt": iso_string(now - 2.0 * DAY),
                "sender": { "displayName": "이도현" },
                "posting": { "id": "posting-musinsa", "company": "온결헬스", "title": "플랫폼 엔지니어" }
            }
        ]
    })
}

fn postings(now: f64) -> Vec<Value> {
    [
        ("posting-toss", "새벽항해", "백엔드 엔지니어", "서울", 3.0, 8.0, 5.0),
        ("posting-carrot", "모아모빌리티", "백엔드 엔지니어", "서울", 2.0, 6.0, 12.0),
        ("posting-musinsa", "온결헬스", "플랫폼 엔지니어", "서울", 4.0, 9.0, 20.0),
    ]
    .into_iter()
    .map(|(id, company, title, location, career_min, career_max, days)| {
        json!({
            "id": id,
            "company": company,
            "title": title,
            "location": location,
            "careerMin": career_min,
            "careerMax": career_max,
            "deadline": iso_string(now + days * DAY)
        })
    })
    .collect()
}

fn persons() -> Vec<Value> {
    vec![
        json!({ "userId": "person-1", "displayName": "김민수", "headline": "새벽항해 백엔드 엔지니어" }),
        json!({ "userId": "person-2", "displayName": "박지영", "headline": "모아모빌리티 백엔드 엔지니어" }),
    ]
}

fn links(now: f64) -> Vec<Value> {
    vec![
        json!({
            "id": "link-portfolio",
            "title": "포트폴리오",
            "url": "https://example.com/portfolio",
            "kind": "portfolio",
            "addedAt": iso_string(now - 12.0 * DAY)
        }),
        json!({
            "id": "link-blog",
            "title": "기술 블로그",
            "url": "https://example.com/blog",
            "kind": "blog",
            "addedAt": iso_string(now - 12.0 * DAY)
        }),
    ]
}

fn sources(now: f64) -> Value {
    json!({
        "id": "source-resume",
        "fileName": "김서연_이력서_2026.pdf",
        "size": 182_400,
        "createdAt": iso_string(now - 4.0 * DAY),
        "origin": "UPLOAD"
    })
}

fn document_application(id: &str) -> Value {
    match id {
        "doc-resume" => json!("app-toss"),
        "doc-intro" => json!("app-carrot"),
        _ => Value::Null,
    }
}

fn document_head(id: &str, now: f64) -> Value {
    let title = match id {
        "doc-resume" => "김서연_이력서_2026.pdf",
        "doc-resume-toss" => "김서연_이력서_새벽항해.pdf",
        "doc-resume-daangn" => "김서연_이력서_모아모빌리티.pdf",
        "doc-intro" => "김서연_자기소개서_2026.pdf",
        "doc-hub" => "허브 프로필",
        _ => "자료",
    };
    let (base, posting) = match id {
        "doc-resume-toss" => (Some("doc-resume"), Some("새벽항해 · 백엔드 엔지니어")),
        "doc-resume-daangn" => (Some("doc-resume"), Some("모아모빌리티 · 백엔드 엔지니어")),
        _ => (None, None),
    };
    let mut head = json!({
        "id": id,
        "revision": 1,
        "status": "ACTIVE",
        "title": title,
        "kind": "RESUME",
        "applicationId": document_application(id),
        "updatedAt": iso_string(now - 1.0 * DAY),
        "baseDocumentId": base,
        "postingTitle": posting,
    });
    if id == "doc-intro" {
        head["applicationIds"] = json!(["app-carrot", "app-musinsa"]);
    }
    head
}

fn documents(now: f64) -> Value {
    json!({
        "id": "doc-hub",
        "fileName": "허브 프로필",
        "size": 4_096,
        "createdAt": iso_string(now - 1.0 * DAY),
        "origin": "AI"
    })
}

fn document(id: &str, title: &str, base: Option<&str>, posting: Option<&str>, now: f64) -> Value {
    json!({
        "kind": "document",
        "id": id,
        "title": title,
        "docKind": "resume",
        "origin": "AI",
        "applicationId": document_application(id),
        "createdBy": { "id": "push", "kind": "push", "displayName": "Push Bot" },
        "updatedAt": iso_string(now - 1.0 * DAY),
        "baseDocumentId": base,
        "postingTitle": posting,
    })
}

fn material(kind: &str, id: &str, title: &str, now: f64) -> Value {
    match kind {
        "posting" => json!({
            "kind": "posting",
            "id": id,
            "title": title,
            "company": "새벽항해",
            "deadline": iso_string(now + 5.0 * DAY),
            "closed": false,
            "careerMin": 3.0,
            "careerMax": 8.0,
            "employmentType": "정규직",
            "location": "서울",
            "bookmarkedAt": iso_string(now - 2.0 * DAY)
        }),
        "link" => {
            let (url, host, link_kind) = match id {
                "link-portfolio" => ("https://example.com/portfolio", "example.com", "portfolio"),
                "link-blog" => ("https://example.com/blog", "example.com", "blog"),
                _ => ("https://example.com", "example.com", "other"),
            };
            json!({
                "kind": "link",
                "id": id,
                "title": title,
                "url": url,
                "host": host,
                "linkKind": link_kind,
                "addedAt": iso_string(now - 12.0 * DAY),
                "lastCheckedAt": iso_string(now - 1.0 * DAY),
                "lastCheckOk": true
            })
        }
        "file" => json!({
            "kind": "file",
            "id": id,
            "title": title,
            "mimeType": "application/pdf",
            "size": 182_400,
            "pageCount": 4,
            "origin": "UPLOAD",
            "createdBy": null,
            "updatedAt": iso_string(now - 4.0 * DAY)
        }),
        _ => document(id, title, None, None, now),
    }
}

fn material_of(kind: &str, id: &str, now: f64) -> Value {
    let title = match id {
        "doc-resume" => "김서연_이력서_2026.pdf",
        "doc-resume-toss" => "김서연_이력서_새벽항해.pdf",
        "doc-resume-daangn" => "김서연_이력서_모아모빌리티.pdf",
        "doc-intro" => "김서연_자기소개서_2026.pdf",
        "file-portfolio" => "김서연_포트폴리오_2026.pdf",
        "file-coverletter" => "김서연_자기소개서_한결소프트.pdf",
        "posting-toss" => "백엔드 엔지니어",
        "link-portfolio" => "포트폴리오",
        "link-blog" => "기술 블로그",
        _ => "자료",
    };
    if kind == "document" {
        let (base, posting) = match id {
            "doc-resume-toss" => (Some("doc-resume"), Some("새벽항해 · 백엔드 엔지니어")),
            "doc-resume-daangn" => (Some("doc-resume"), Some("모아모빌리티 · 백엔드 엔지니어")),
            _ => (None, None),
        };
        return document(id, title, base, posting, now);
    }
    material(kind, id, title, now)
}

fn materials(now: f64, query: &[(String, String)]) -> Value {
    let tab = query.iter().find(|(k, _)| k == "tab").map(|(_, v)| v.as_str()).unwrap_or("all");
    let needle = query.iter().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_lowercase()).unwrap_or_default();
    let sections: [(&str, Vec<Value>); 3] = [
        (
            "doc",
            vec![
                material("document", "doc-resume", "김서연_이력서_2026.pdf", now),
                document(
                    "doc-resume-toss",
                    "김서연_이력서_새벽항해.pdf",
                    Some("doc-resume"),
                    Some("새벽항해 · 백엔드 엔지니어"),
                    now,
                ),
                document(
                    "doc-resume-daangn",
                    "김서연_이력서_모아모빌리티.pdf",
                    Some("doc-resume"),
                    Some("모아모빌리티 · 백엔드 엔지니어"),
                    now,
                ),
                material("document", "doc-intro", "김서연_자기소개서_2026.pdf", now),
                material("file", "file-portfolio", "김서연_포트폴리오_2026.pdf", now),
                material("file", "file-coverletter", "김서연_자기소개서_한결소프트.pdf", now),
            ],
        ),
        ("bookmark", vec![material("posting", "posting-toss", "백엔드 엔지니어", now)]),
        (
            "link",
            vec![
                material("link", "link-portfolio", "포트폴리오", now),
                material("link", "link-blog", "기술 블로그", now),
            ],
        ),
    ];
    let mut counts = serde_json::Map::new();
    let mut kept = Vec::new();
    for (section, items) in sections {
        let items: Vec<Value> = items
            .into_iter()
            .filter(|item| needle.is_empty() || item["title"].as_str().is_some_and(|title| title.to_lowercase().contains(&needle)))
            .filter(|_| tab == "all" || tab == section)
            .collect();
        counts.insert(section.to_string(), json!(items.len()));
        kept.push(json!({ "section": section, "items": items, "nextCursor": null }));
    }
    json!({ "data": { "counts": counts, "sections": kept } })
}

fn applications(_now: f64) -> Value {
    json!({
        "data": [
            {
                "id": "app-toss",
                "jobId": "job-toss",
                "postingId": "posting-toss",
                "sourceUrl": "https://example.com/jobs/saebyeok-backend",
                "company": "새벽항해",
                "title": "백엔드 엔지니어",
                "stage": "INTERVIEW",
                "deadline": "2026-12-24",
                "appliedAt": "2026-12-24T09:00:00Z",
                "createdAt": "2026-12-20T09:00:00Z"
            },
            {
                "id": "app-carrot",
                "jobId": "job-carrot",
                "postingId": "posting-carrot",
                "sourceUrl": "https://example.com/jobs/moa-backend",
                "company": "모아모빌리티",
                "title": "백엔드 엔지니어",
                "stage": "SCREENING",
                "deadline": "2026-12-28",
                "appliedAt": "2026-12-26T09:00:00Z",
                "createdAt": "2026-12-21T09:00:00Z"
            },
            {
                "id": "app-musinsa",
                "jobId": "job-musinsa",
                "postingId": "posting-musinsa",
                "sourceUrl": "https://example.com/jobs/ongyeol-platform",
                "company": "온결헬스",
                "title": "플랫폼 엔지니어",
                "stage": "SCREENING",
                "deadline": "2027-01-05",
                "appliedAt": "2026-12-28T09:00:00Z",
                "createdAt": "2026-12-22T09:00:00Z"
            },
            {
                "id": "app-kakao",
                "jobId": "job-kakao",
                "postingId": "posting-kakao",
                "sourceUrl": "https://example.com/jobs/hangyeol-server",
                "company": "한결소프트",
                "title": "서버 개발자",
                "stage": "INTERVIEW",
                "deadline": "2027-01-08",
                "appliedAt": "2027-01-02T09:00:00Z",
                "createdAt": "2026-12-23T09:00:00Z"
            },
            {
                "id": "app-daon",
                "jobId": "job-daon",
                "postingId": "posting-daon",
                "sourceUrl": "https://example.com/jobs/daon-payment",
                "company": "다온페이",
                "title": "결제 백엔드 엔지니어",
                "stage": "OFFER",
                "deadline": "2027-01-15",
                "appliedAt": "2027-01-05T09:00:00Z",
                "createdAt": "2026-12-24T09:00:00Z"
            },
            {
                "id": "app-green",
                "jobId": "job-green",
                "postingId": "posting-green",
                "sourceUrl": "https://example.com/jobs/green-quality",
                "company": "푸른들푸드",
                "title": "식품 품질 관리",
                "stage": "APPLIED",
                "deadline": "2027-01-15",
                "appliedAt": "2027-01-10T09:00:00Z",
                "createdAt": "2026-12-26T09:00:00Z"
            }
        ],
        "page": { "hasMore": false, "nextCursor": null, "total": 6 }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: f64 = 1_795_000_000_000.0;

    fn data(method: &str, path: &str) -> Value {
        let response = response(method, path, &[], None, NOW);
        serde_json::from_slice::<Value>(&response.body).expect("mock json")
    }

    fn data_with(method: &str, path: &str, query: &[(String, String)]) -> Value {
        let response = response(method, path, query, None, NOW);
        serde_json::from_slice::<Value>(&response.body).expect("mock json")
    }

    fn data_body(method: &str, path: &str, body: &Value) -> Value {
        let response = response(method, path, &[], Some(body), NOW);
        serde_json::from_slice::<Value>(&response.body).expect("mock json")
    }

    #[test]
    fn the_home_and_a_chat_open_from_mock_data() {
        let bots = data("GET", "bots");
        assert!(bots["data"].as_array().is_some_and(|list| list.len() >= 4));
        assert_eq!(bots["data"][0]["kind"], "push");
        assert!(data("GET", "bots/toss/transcript")["data"].as_array().is_some_and(|turns| !turns.is_empty()));
        assert_eq!(data("GET", "me/offers")["data"].as_array().map(Vec::len), Some(3));
        assert_eq!(data("GET", "materials")["data"]["sections"].as_array().map(Vec::len), Some(3));
    }

    #[test]
    fn the_doc_list_has_a_base_with_two_posting_copies() {
        let body = data_with("GET", "materials", &[("tab".into(), "doc".into())]);
        let items = body["data"]["sections"][0]["items"].as_array().expect("doc items");
        let base = items.iter().find(|i| i["id"] == "doc-resume").expect("base");
        assert_eq!(base["baseDocumentId"], Value::Null);
        assert_eq!(base["postingTitle"], Value::Null);
        let copies: Vec<&Value> = items.iter().filter(|i| i["baseDocumentId"] == "doc-resume").collect();
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0]["id"], "doc-resume-toss");
        assert_eq!(copies[0]["postingTitle"], "새벽항해 · 백엔드 엔지니어");
        assert_eq!(copies[1]["id"], "doc-resume-daangn");
        assert_eq!(copies[1]["postingTitle"], "모아모빌리티 · 백엔드 엔지니어");
        let head = data("GET", "documents/doc-resume-toss");
        assert_eq!(head["data"]["baseDocumentId"], "doc-resume");
        assert_eq!(head["data"]["postingTitle"], "새벽항해 · 백엔드 엔지니어");
    }

    #[test]
    fn the_pending_vault_requests_name_their_bot() {
        let body = data("GET", "vault/requests");
        let items = body["data"]["items"].as_array().expect("items");
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item["botId"] == "mock-vault"));
    }

    #[test]
    fn only_the_vault_bot_streams_vault_requests() {
        let request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-stage-change/messages/stream");
        assert!(frames(&request, NOW).iter().all(|frame| !frame.data.contains("request_secure_input")));
        let request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-vault/messages/stream");
        assert!(frames(&request, NOW).iter().any(|frame| frame.data.contains("request_secure_input")));
    }

    #[test]
    fn the_stage_change_bot_shows_an_approval_card() {
        let transcript = data("GET", "bots/mock-stage-change/transcript");
        let turns = transcript["data"].as_array().expect("turns");
        assert_eq!(turns.len(), 1);
        let events = turns[0]["events"].as_array().expect("events");
        let card = events.iter().find(|event| event["type"] == "approval").expect("approval card");
        assert_eq!(card["toolName"], "update_application_stage");
        assert_eq!(card["rows"][1]["value"], "서류 심사 → 면접");
        assert!(card["args"].get("fields").is_none());
    }

    #[test]
    fn the_long_file_bot_lists_a_document_and_a_diff_card() {
        let bots = data("GET", "bots");
        let list = bots["data"].as_array().expect("bots");
        let bot = list.iter().find(|bot| bot["id"] == "mock-file").expect("mock-file bot");
        assert_eq!(bot["displayName"], "긴 파일 미리보기");

        let transcript = data("GET", "bots/mock-file/transcript");
        let turns = transcript["data"].as_array().expect("turns");
        assert_eq!(turns.len(), 1);
        let events = turns[0]["events"].as_array().expect("events");
        assert_eq!(events.len(), 3);

        let document = &events[0];
        assert_eq!(document["kind"], "paper");
        let card = &document["messages"][1]["updateComponents"]["components"][0];
        assert_eq!(card["component"], "PushDocument");
        assert_eq!(card["title"], "자기소개서 초안");
        assert_eq!(card["lines"].as_array().map(Vec::len), Some(26));
        assert!(card["lines"]
            .as_array()
            .is_some_and(|lines| lines.iter().all(|line| line.as_str().is_some_and(|text| !text.is_empty()))));

        let diff = &events[1];
        assert_eq!(diff["kind"], "diff");
        let card = &diff["messages"][1]["updateComponents"]["components"][0];
        assert_eq!(card["component"], "PushDiff");
        assert_eq!(card["title"], "이력서 변경");
        let lines = card["lines"].as_array().expect("diff lines");
        assert_eq!(lines.len(), 26);
        for sign in ["", "+", "-"] {
            assert!(lines.iter().any(|line| line["sign"] == sign), "missing sign {sign:?}");
        }
        assert!(lines.iter().all(|line| line["text"].as_str().is_some_and(|text| !text.is_empty())));

        let link = &events[2];
        assert_eq!(link["type"], "token");
        let text = link["text"].as_str().expect("link text");
        assert!(text.contains("[이력서 초안 v1](/documents/d1) · 미리보기"));
    }

    #[test]
    fn the_brown_bot_has_a_dark_color_and_a_two_paragraph_reply() {
        let bots = data("GET", "bots");
        let list = bots["data"].as_array().expect("bots");
        let bot = list.iter().find(|bot| bot["id"] == "mock-brown").expect("mock-brown bot");
        assert_eq!(bot["displayName"], "브라운");
        assert_eq!(bot["color"], "brown");

        let transcript = data("GET", "bots/mock-brown/transcript");
        let turns = transcript["data"].as_array().expect("turns");
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0]["user"]["text"], "채용 공고 링크랑 파일명 확인해 줘");
        let answer = turns[0]["assistant"]["text"].as_str().expect("answer");
        assert_eq!(answer.split("\n\n").count(), 2);
        assert!(answer.contains("[새벽항해 채용](https://example.com/careers)"));
        assert!(answer.contains("https://example.com/careers/jobs"));
        assert!(answer.contains("`qa-1.txt`"));
    }

    #[test]
    fn the_tool_error_bot_keeps_the_raw_code_in_the_event_and_the_reply_in_the_transcript() {
        let transcript = data("GET", "bots/mock-tool-error/transcript");
        let turns = transcript["data"].as_array().expect("turns");
        assert_eq!(turns.len(), 1);
        let events = turns[0]["events"].as_array().expect("events");
        assert_eq!(events[0]["state"], "err");
        assert_eq!(events[0]["result"]["error"], "VALIDATION_ERROR");
        assert_eq!(events[1]["text"], turns[0]["assistant"]["text"]);
    }

    #[test]
    fn every_mock_transcript_lists_turns_newest_first() {
        let bots = data("GET", "bots");
        for bot in bots["data"].as_array().expect("bots") {
            let id = bot["id"].as_str().expect("bot id");
            let transcript = data("GET", &format!("bots/{id}/transcript"));
            let turns = transcript["data"].as_array().expect("turns");
            let times: Vec<&str> = turns.iter().map(|turn| turn["createdAt"].as_str().expect("createdAt")).collect();
            assert!(times.windows(2).all(|pair| pair[0] >= pair[1]), "{id} is not newest-first: {times:?}");
        }

        let carrot = data("GET", "bots/carrot/transcript");
        let ids: Vec<&str> = carrot["data"]
            .as_array()
            .expect("turns")
            .iter()
            .map(|turn| turn["id"].as_str().expect("turn id"))
            .collect();
        assert_eq!(ids, ["turn-carrot-2", "turn-carrot-1"]);
    }

    #[test]
    fn every_read_the_screens_start_with_carries_data() {
        for path in ["me/profile", "me/settings", "me/memories", "billing", "applications"] {
            let value = data("GET", path);
            assert!(value["data"].is_object() || value["data"].is_array(), "{path}");
        }
        assert_eq!(data("GET", "me/bot-access")["data"]["status"], "ADMITTED");
        let plugins = data("GET", "code/plugins")["data"].as_array().cloned().unwrap_or_default();
        assert_eq!(plugins.len(), 3);
        assert_eq!(plugins[2]["id"], "push-app");
        assert_eq!(plugins[2]["installed"], true);
        assert_eq!(data("POST", "code/plugins/pstack/install")["data"]["installed"], true);
        assert_eq!(data("POST", "code/plugins/push-app/disable")["data"]["enabled"], false);
        assert!(data("GET", "bots/toss")["data"]["posting"].is_object());
    }

    #[test]
    fn github_integration_is_not_connected_by_default_and_can_be_connected_or_unconfigured() {
        let status = data("GET", "integrations/github");
        assert_eq!(status["data"]["enabled"], true);
        assert_eq!(status["data"]["connected"], false);
        assert!(status["data"]["installationId"].is_null());
        let connected = data_with("GET", "integrations/github", &[("connected".into(), "1".into())]);
        assert_eq!(connected["data"]["connected"], true);
        assert_eq!(connected["data"]["accountLogin"], "mock-user");
        assert_eq!(connected["data"]["userAuthorized"], true);
        assert_eq!(connected["data"]["userLogin"], "mock-user");
        let other = data_with(
            "GET",
            "integrations/github",
            &[("connected".into(), "1".into()), ("login".into(), "other".into())],
        );
        assert_eq!(other["data"]["userLogin"], "other");
        let unauthorized = data_with(
            "GET",
            "integrations/github",
            &[("connected".into(), "1".into()), ("authorized".into(), "0".into())],
        );
        assert_eq!(unauthorized["data"]["userAuthorized"], false);
        assert!(unauthorized["data"]["userLogin"].is_null());
        let disabled = data_with("GET", "integrations/github", &[("enabled".into(), "0".into())]);
        assert_eq!(disabled["data"]["enabled"], false);
    }

    #[test]
    fn github_install_returns_the_url_and_state() {
        let install = data("POST", "integrations/github/install");
        assert_eq!(install["data"]["state"], "mock-state");
        assert!(install["data"]["installUrl"].as_str().is_some_and(|url| url.contains("state=mock-state")));
    }

    #[test]
    fn github_authorize_returns_the_url_and_state() {
        let authorize = data("POST", "integrations/github/authorize");
        assert_eq!(authorize["data"]["state"], "mock-auth-state");
        assert!(authorize["data"]["authorizeUrl"]
            .as_str()
            .is_some_and(|url| url.contains("state=mock-auth-state")));
    }

    #[test]
    fn github_repos_list_visibility_and_default_branch_and_can_be_not_connected() {
        let repos = data("GET", "integrations/github/repos");
        let items = repos["data"].as_array().expect("repos");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["fullName"], "mock-user/push-bot");
        assert_eq!(items[1]["private"], true);
        let response = response("GET", "integrations/github/repos", &[("connected".into(), "0".into())], None, NOW);
        assert_eq!(response.status, 409);
        let body: Value = serde_json::from_slice(&response.body).expect("mock json");
        assert_eq!(body["error"]["code"], "GITHUB_NOT_CONNECTED");
    }

    #[test]
    fn github_disconnect_is_no_content() {
        let response = response("DELETE", "integrations/github", &[], None, NOW);
        assert_eq!(response.status, 204);
        assert!(response.body.is_empty());
    }

    #[test]
    fn code_sessions_accept_a_new_session_and_list_workspace_files() {
        let session = data("POST", "code/sessions");
        assert_eq!(session["data"]["id"], "mock-code-1");
        let files = data_with("GET", "code/sessions/mock-code-1/files", &[("query".into(), "src".into())]);
        let items = files["data"].as_array().expect("files");
        assert!(items.iter().any(|f| f["path"] == "src/main.rs" && f["kind"] == "file"));
        assert!(items.iter().all(|f| f["path"].as_str().is_some_and(|p| p.contains("src"))));
    }

    #[test]
    fn code_sessions_list_the_mock_sessions() {
        let sessions = data("GET", "code/sessions");
        let items = sessions["data"].as_array().expect("sessions");
        let expected = [
            ("mock-publish", "올리기 대기"),
            ("mock-publish-truncated", "올리기 diff 잘림"),
            ("mock-published", "올림 (내 계정)"),
            ("mock-published-app", "올림 (앱)"),
            ("mock-discarded", "버림"),
            ("mock-failed", "실패"),
            ("mock-actions", "작업 대기"),
            ("mock-actions-done", "작업 완료"),
            ("mock-actions-failed", "작업 실패"),
        ];
        assert_eq!(items.len(), expected.len());
        for (id, title) in expected {
            assert!(items.iter().any(|s| s["id"] == id && s["title"] == title), "{id} should be listed as {title}");
        }
    }

    #[test]
    fn code_attachments_upload_and_show_on_the_session() {
        let response = response("POST", "code/attachments", &[], None, NOW);
        assert_eq!(response.status, 201);
        let body: Value = serde_json::from_slice(&response.body).expect("mock json");
        assert_eq!(body["data"]["id"], "mock-att-1");
        assert_eq!(body["data"]["kind"], "image");
        let session = data("GET", "code/sessions/mock-code-1");
        assert_eq!(session["data"]["messages"][0]["attachments"][0]["id"], "mock-att-1");
        assert_eq!(session["data"]["messages"][0]["attachments"][0]["sizeBytes"], 1024);
    }

    #[test]
    fn code_files_can_show_github_not_connected_and_an_empty_repo() {
        let empty = data_with("GET", "code/sessions/mock-code-1/files", &[("query".into(), "__empty".into())]);
        assert_eq!(empty["data"].as_array().map(Vec::len), Some(0));
        let response = response(
            "GET",
            "code/sessions/mock-code-1/files",
            &[("query".into(), "__github_not_connected".into())],
            None,
            NOW,
        );
        assert_eq!(response.status, 409);
        let body: Value = serde_json::from_slice(&response.body).expect("mock json");
        assert_eq!(body["error"]["code"], "GITHUB_NOT_CONNECTED");
    }

    #[test]
    fn a_chat_search_counts_the_mock_transcript_matches() {
        let q = vec![("q".to_string(), "이력서".to_string())];
        let found = data_with("GET", "bots/toss/transcript/matches", &q);
        let items = found["data"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|item| item["turnId"] == "turn-toss-1"));
        assert_eq!(found["data"]["total"], 2);
        assert_eq!(
            data_with("GET", "bots/toss/transcript/matches", &[("q".into(), "없는말".into())])["data"]["total"],
            0
        );
    }

    #[test]
    fn a_stream_reply_is_frames_the_chat_parser_reads() {
        let request = exact_runner::Request::get("https://api.test/api/v1/bots/toss/messages/stream");
        let frames = frames(&request, NOW);
        assert_eq!(frames.len(), 3);
        let values: Vec<Value> = frames.iter().map(|frame| serde_json::from_str(&frame.data).expect("a json frame")).collect();
        for value in &values[..2] {
            assert_eq!(value["type"], "token");
            assert!(value["seq"].as_f64().is_some() && value["at"].as_str().is_some() && value["turn"].as_str().is_some());
        }
        assert_eq!(values[2]["type"], "done");
        assert_eq!(values[2]["seq"], 3);
        assert_eq!(values[2]["turn"], values[0]["turn"]);
    }

    #[test]
    fn a_generic_mock_send_uses_one_turn_for_its_user_message_tokens_and_done() {
        let mut request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-turn-frames/messages/stream");
        request.method = "POST".into();
        request.body = json!({ "text": "안녕" }).to_string().into_bytes();
        let turn_of = |frame: &Message| {
            serde_json::from_str::<Value>(&frame.data).expect("a json frame")["turn"]
                .as_str()
                .expect("a turn")
                .to_string()
        };
        let first = frames(&request, NOW);
        let turns: Vec<String> = first.iter().map(turn_of).collect();
        assert!(turns.iter().all(|turn| turn == &turns[0]), "{turns:?}");
        assert!(turns[0].starts_with("mock-turn-"), "{turns:?}");
        let second = frames(&request, NOW + 1.0);
        assert_ne!(turn_of(&second[0]), turns[0]);
    }

    #[test]
    fn a_generic_mock_transcript_includes_turns_sent_in_this_run() {
        let bot = "mock-sent-turns";
        let mut request = exact_runner::Request::get(&format!("https://api.test/api/v1/bots/{bot}/messages/stream"));
        request.method = "POST".into();
        let turn_of = |frame: &Message| {
            serde_json::from_str::<Value>(&frame.data).expect("a json frame")["turn"]
                .as_str()
                .expect("a turn")
                .to_string()
        };
        request.body = json!({ "text": "첫 번째" }).to_string().into_bytes();
        let first = frames(&request, NOW);
        request.body = json!({ "text": "두 번째" }).to_string().into_bytes();
        let second = frames(&request, NOW + 1.0);
        let first_turn = turn_of(&first[0]);
        let second_turn = turn_of(&second[0]);
        assert_ne!(first_turn, second_turn);

        let transcript = data("GET", &format!("bots/{bot}/transcript"));
        let turns = transcript["data"].as_array().expect("turns");
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0]["id"].as_str(), Some(second_turn.as_str()));
        assert_eq!(turns[0]["user"]["text"], "두 번째");
        assert_eq!(
            turns[0]["assistant"]["text"],
            "확인했어요. 자료함과 프로필을 함께 보고 다음에 할 일을 정리해 드릴게요."
        );
        assert_eq!(turns[0]["events"][0]["text"], turns[0]["assistant"]["text"]);
        assert_eq!(turns[1]["id"].as_str(), Some(first_turn.as_str()));
        assert_eq!(turns[1]["user"]["text"], "첫 번째");
        assert_eq!(turns[1]["assistant"]["text"], turns[0]["assistant"]["text"]);
    }

    #[test]
    fn a_posted_mock_stream_echoes_the_user_message_first() {
        let mut request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-site-submit/messages/stream");
        request.method = "POST".into();
        request.body = json!({ "text": "지원해 줘" }).to_string().into_bytes();
        let frames = frames(&request, NOW);
        let first: Value = serde_json::from_str(&frames[0].data).expect("a json frame");
        assert_eq!(first["type"], "user_message");
        assert_eq!(first["text"], "지원해 줘");
        assert_eq!(first["masked"], false);
        let second: Value = serde_json::from_str(&frames[1].data).expect("a json frame");
        assert_eq!(second["type"], "approval");
    }

    #[test]
    fn each_site_submit_bot_opens_with_one_card_and_answers_approvals() {
        let bots = data("GET", "bots");
        let list = bots["data"].as_array().expect("bots");
        for id in ["mock-site-4", "mock-site-7", "mock-site-0", "mock-site-no-rows"] {
            assert!(list.iter().any(|bot| bot["id"] == id), "{id}");
            let transcript = data("GET", &format!("bots/{id}/transcript"));
            let turns = transcript["data"].as_array().expect("turns");
            assert_eq!(turns.len(), 1, "{id}");
            let events = turns[0]["events"].as_array().expect("events");
            assert_eq!(events.len(), 1, "{id}");
            assert_eq!(events[0]["type"], "approval", "{id}");
            assert_eq!(events[0]["id"], id, "{id}");
            let summary = events[0]["summary"].as_str().expect("summary");
            if id == "mock-site-no-rows" {
                assert_eq!(summary, SITE_SUBMIT_TITLE);
            } else {
                assert_eq!(summary, SITE_SUBMIT_SUMMARY);
            }
        }
        let approved = data_body("POST", "bots/mock-site-4/approvals/mock-site-4", &json!({ "optionId": "approve" }));
        assert_eq!(approved["data"]["status"], "APPROVED");
        let rejected = data_body("POST", "bots/mock-site-7/approvals/mock-site-7", &json!({ "optionId": "reject" }));
        assert_eq!(rejected["data"]["status"], "REJECTED");
    }

    #[test]
    fn tests_never_enable_the_mock() {
        assert!(!enabled());
    }
}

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
            vault_site("example.com", "모아모빌리티 채용"),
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

fn vault_frames(at: &str) -> Vec<Message> {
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

fn vault_response(method: &str, path: &str, now: f64) -> Option<Response> {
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
                { "domain": "example.com", "name": "모아모빌리티 채용", "method": "google", "connectedAt": iso_string(now - 5.0 * DAY), "lastLoginAt": null }
            ] } }),
        ),
        ("POST", "secrets") => plain(201, json!({ "data": { "secretRef": "mock-secret-new", "status": "saved" } })),
        ("DELETE", _) => plain(204, Value::Null),
        ("POST", _) | ("PATCH", _) => plain(200, json!({ "data": {} })),
        _ => return None,
    })
}
