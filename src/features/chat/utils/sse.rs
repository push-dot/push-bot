use serde_json::{Map, Value as Json};

use crate::features::chat::constants::STREAM_PARSE;
use crate::features::chat::types::{
    date_ms, vault_id, Attachment, Awaiting, EvidenceDraftCard, Frame, ServerError, StatusPhase, StreamEvent, ToolActionArgs, ToolActionCard, ToolActionField,
    ToolActionOption, ToolActionRow, ToolFieldKind, ToolFrame, ToolState, VaultCard,
};
use crate::features::vault::{FLOW_SECRET_USE, FLOW_SECURE_INPUT};

const EVENT_TYPES: [&str; 17] = [
    "token",
    "status",
    "tool",
    "approval",
    "choice",
    "a2ui",
    "think",
    "file",
    "codeSession",
    "notice",
    "user_message",
    "request_secure_input",
    "request_secret_use",
    "secret_in_chat",
    "cancelled",
    "done",
    "error",
];

enum Field {
    Text,
    Number,
    Array,
    Object,
    Date,
    OneOf(&'static [&'static str]),
}

const STAMP: [(&str, Field); 3] = [("seq", Field::Number), ("at", Field::Date), ("turn", Field::Text)];

fn fields(kind: &str) -> &'static [(&'static str, Field)] {
    match kind {
        "token" => &[("text", Field::Text)],
        "status" => &[
            ("text", Field::Text),
            ("phase", Field::OneOf(&["queued", "thinking", "working", "waiting"])),
            ("since", Field::Date),
        ],
        "tool" => &[
            ("name", Field::Text),
            ("state", Field::OneOf(&["run", "ok", "err", "wait"])),
            ("summary", Field::Text),
        ],
        "approval" => &[("id", Field::Text), ("kind", Field::Text)],
        "choice" => &[
            ("id", Field::Text),
            ("kind", Field::Text),
            ("title", Field::Text),
            ("options", Field::Array),
            ("evidenceId", Field::Text),
            ("summary", Field::Text),
        ],
        "a2ui" => &[("kind", Field::Text), ("surfaceId", Field::Text), ("messages", Field::Array)],
        "think" => &[("seconds", Field::Number)],
        "file" => &[("name", Field::Text), ("fileId", Field::Text), ("downloadUrl", Field::Text)],
        "codeSession" => &[
            ("sessionId", Field::Text),
            ("title", Field::Text),
            ("status", Field::OneOf(&["creating", "ready", "active", "failed", "archived"])),
            ("createdAt", Field::Date),
        ],
        "notice" => &[("text", Field::Text)],
        "request_secure_input" => &[
            ("requestId", Field::Text),
            ("kind", Field::OneOf(&["login", "otp", "secret"])),
            ("label", Field::Text),
            ("status", Field::OneOf(&["pending", "done", "canceled", "expired"])),
        ],
        "request_secret_use" => &[
            ("requestId", Field::Text),
            ("status", Field::OneOf(&["pending", "approved", "denied", "expired"])),
        ],
        "secret_in_chat" => &[("messageId", Field::Text)],
        "error" => &[("error", Field::Object)],
        _ => &[],
    }
}

fn is_kind(value: Option<&Json>, kind: &Field) -> bool {
    match (value, kind) {
        (Some(Json::String(s)), Field::OneOf(values)) => values.contains(&s.as_str()),
        (Some(Json::String(_)), Field::Text) => true,
        (Some(Json::Number(_)), Field::Number) => true,
        (Some(Json::Array(_)), Field::Array) => true,
        (Some(Json::Object(_)), Field::Object) => true,
        (Some(Json::String(s)), Field::Date) => !date_ms(s).is_nan(),
        _ => false,
    }
}

fn has_fields(value: &Map<String, Json>, fields: &[(&str, Field)]) -> bool {
    fields.iter().all(|(key, kind)| is_kind(value.get(*key), kind))
}

fn is_valid(value: &Map<String, Json>, kind: &str) -> bool {
    if !has_fields(value, fields(kind)) {
        return false;
    }
    if kind == "codeSession" {
        let repo_ok = match value.get("repo") {
            None | Some(Json::Null) => true,
            Some(Json::Object(map)) => ["owner", "name", "ref"].iter().all(|k| map.get(*k).is_some_and(Json::is_string)),
            Some(_) => false,
        };
        if !repo_ok {
            return false;
        }
    }
    if kind == "error" {
        return value["error"].get("code").is_some_and(Json::is_string);
    }
    if kind == "user_message" {
        return ["id", "text"].iter().all(|k| value.get(*k).is_some_and(Json::is_string)) && value.get("masked").is_some_and(Json::is_boolean);
    }
    if !has_fields(value, &STAMP) {
        return false;
    }
    let phase = value.get("phase").and_then(Json::as_str);
    match kind {
        "done" => value.get("awaiting").is_none_or(|a| is_kind(Some(a), &Field::OneOf(&["approval", "choice"]))),
        "status" if phase == Some("queued") => value.get("ahead").is_some_and(Json::is_number),
        "status" if phase == Some("waiting") => value.get("cardId").is_some_and(Json::is_string),
        _ => true,
    }
}

fn parse_error() -> StreamEvent {
    StreamEvent {
        seq: None,
        at: None,
        turn: None,
        frame: Frame::Error {
            error: ServerError {
                code: STREAM_PARSE.into(),
                message: "malformed stream frame".into(),
                user_message: String::new(),
                details: None,
            },
        },
    }
}

fn text(v: &Map<String, Json>, key: &str) -> String {
    v.get(key).and_then(Json::as_str).unwrap_or_default().to_string()
}

fn opt_text(v: &Map<String, Json>, key: &str) -> Option<String> {
    v.get(key).and_then(Json::as_str).map(str::to_string)
}

fn number(v: &Map<String, Json>, key: &str) -> f64 {
    v.get(key).and_then(Json::as_f64).unwrap_or(f64::NAN)
}

fn strings(v: Option<&Json>) -> Option<Vec<String>> {
    Some(v?.as_array()?.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
}

pub fn attachment_of(value: &Json) -> Option<Attachment> {
    let v = value.as_object()?;
    Some(Attachment {
        kind: text(v, "kind"),
        id: text(v, "id"),
        title: text(v, "title"),
        unread_reason: None,
    })
}

pub fn server_error_of(value: &Json) -> ServerError {
    let empty = Map::new();
    let v = value.as_object().unwrap_or(&empty);
    ServerError {
        code: text(v, "code"),
        message: text(v, "message"),
        user_message: text(v, "userMessage"),
        details: v.get("details").cloned(),
    }
}

fn status_phase(v: &Map<String, Json>) -> StatusPhase {
    match v.get("phase").and_then(Json::as_str) {
        Some("queued") => StatusPhase::Queued { ahead: number(v, "ahead") },
        Some("waiting") => StatusPhase::Waiting {
            card_id: text(v, "cardId"),
            waiting_for: text(v, "for"),
        },
        Some("thinking") => StatusPhase::Thinking,
        _ => StatusPhase::Working,
    }
}

fn tool_field(value: &Json) -> Option<ToolActionField> {
    let field = value.as_object()?;
    Some(ToolActionField {
        label: field.get("label")?.as_str()?.to_string(),
        value: field.get("value")?.as_str()?.to_string(),
        kind: ToolFieldKind::of(field.get("kind")?.as_str()?)?,
    })
}

fn tool_option(value: &Json) -> Option<ToolActionOption> {
    let option = value.as_object()?;
    Some(ToolActionOption {
        id: option.get("id")?.as_str()?.to_string(),
        label: option.get("label")?.as_str()?.to_string(),
    })
}

fn tool_row(value: &Json) -> Option<ToolActionRow> {
    let row = value.as_object()?;
    Some(ToolActionRow {
        label: row.get("label")?.as_str()?.to_string(),
        value: row.get("value")?.as_str()?.to_string(),
    })
}

fn tool_action(v: &Map<String, Json>) -> Option<ToolActionCard> {
    if v.get("kind").and_then(Json::as_str) != Some("TOOL_ACTION") {
        return None;
    }
    let id = v.get("id").and_then(Json::as_str).filter(|id| !id.is_empty())?;
    let args = v.get("args")?.as_object()?;
    let fields = match args.get("fields") {
        None => Vec::new(),
        Some(Json::Array(list)) => list.iter().map(tool_field).collect::<Option<Vec<_>>>()?,
        Some(_) => return None,
    };
    let options = v.get("options")?.as_array()?.iter().map(tool_option).collect::<Option<Vec<_>>>()?;
    let rows = match v.get("rows") {
        None | Some(Json::Null) => None,
        Some(Json::Array(list)) => Some(list.iter().map(tool_row).collect::<Option<Vec<_>>>()?),
        Some(_) => return None,
    };
    Some(ToolActionCard {
        id: id.into(),
        title: text(v, "title"),
        summary: text(v, "summary"),
        tool: text(v, "toolName"),
        args: ToolActionArgs {
            i: args.get("i").and_then(Json::as_i64).unwrap_or_default(),
            label: text(args, "label"),
            url: text(args, "url"),
            fields,
        },
        options,
        rows,
        foot: opt_text(v, "foot").unwrap_or_default(),
    })
}

fn evidence_draft(v: &Map<String, Json>) -> Option<EvidenceDraftCard> {
    if v.get("kind").and_then(Json::as_str) != Some("EVIDENCE_DRAFT") {
        return None;
    }
    let id = v.get("id").and_then(Json::as_str).filter(|id| !id.is_empty())?;
    let evidence_id = v.get("evidenceId").and_then(Json::as_str).filter(|id| !id.is_empty())?;
    let options = v.get("options")?.as_array()?.iter().map(tool_option).collect::<Option<Vec<_>>>()?;
    Some(EvidenceDraftCard {
        id: id.into(),
        title: text(v, "title"),
        summary: text(v, "summary"),
        evidence_id: evidence_id.into(),
        options,
    })
}

fn frame_of(v: &Map<String, Json>, kind: &str) -> Option<Frame> {
    Some(match kind {
        "token" => Frame::Token { text: text(v, "text") },
        "status" => Frame::Status {
            text: text(v, "text"),
            phase: status_phase(v),
            since: text(v, "since"),
        },
        "tool" => Frame::Tool(ToolFrame {
            name: text(v, "name"),
            state: v.get("state").and_then(Json::as_str).and_then(ToolState::of).unwrap_or(ToolState::Run),
            summary: text(v, "summary"),
            target: opt_text(v, "target"),
            result_line: opt_text(v, "resultLine"),
            extra: strings(v.get("extra")),
            warning: opt_text(v, "warning"),
            result: v.get("result").and_then(Json::as_object).cloned(),
            label: opt_text(v, "label"),
            status: opt_text(v, "status"),
            started_at: opt_text(v, "startedAt"),
            ended_at: opt_text(v, "endedAt"),
        }),
        "approval" => Frame::ToolAction(tool_action(v)?),
        "choice" => Frame::EvidenceDraft(evidence_draft(v)?),
        "a2ui" => Frame::A2ui {
            kind: text(v, "kind"),
            surface_id: text(v, "surfaceId"),
            messages: v.get("messages").and_then(Json::as_array).cloned().unwrap_or_default(),
        },
        "think" => Frame::Think {
            seconds: number(v, "seconds"),
            phase: text(v, "phase"),
        },
        "file" => Frame::File {
            name: text(v, "name"),
            mime: text(v, "mime"),
            file_id: text(v, "fileId"),
            document_id: opt_text(v, "documentId"),
            download_url: text(v, "downloadUrl"),
        },
        "codeSession" => {
            let repo = v.get("repo").and_then(Json::as_object);
            Frame::CodeSession {
                session_id: text(v, "sessionId"),
                title: text(v, "title"),
                status: text(v, "status"),
                repo_owner: repo.and_then(|m| m.get("owner")).and_then(Json::as_str).unwrap_or_default().to_string(),
                repo_name: repo.and_then(|m| m.get("name")).and_then(Json::as_str).unwrap_or_default().to_string(),
                repo_ref: repo.and_then(|m| m.get("ref")).and_then(Json::as_str).unwrap_or_default().to_string(),
                created_at: text(v, "createdAt"),
            }
        }
        "notice" => Frame::Notice { text: text(v, "text") },
        "user_message" => Frame::UserMessage {
            id: text(v, "id"),
            text: text(v, "text"),
            masked: v.get("masked") == Some(&Json::Bool(true)),
        },
        "request_secure_input" | "request_secret_use" => Frame::Vault(vault_card(v, kind)),
        "secret_in_chat" => Frame::SecretInChat {
            message_id: text(v, "messageId"),
        },
        "cancelled" => Frame::Cancelled {
            resumable: v.get("resumable") == Some(&Json::Bool(true)),
        },
        "done" => Frame::Done {
            operation: v.get("operation").cloned().unwrap_or(Json::Null),
            awaiting: v.get("awaiting").and_then(Json::as_str).and_then(Awaiting::of),
            sources: v.get("sources").and_then(Json::as_array).map(|s| s.iter().filter_map(attachment_of).collect()),
        },
        "error" => Frame::Error {
            error: server_error_of(v.get("error").unwrap_or(&Json::Null)),
        },
        _ => return None,
    })
}

pub fn vault_card(v: &Map<String, Json>, kind: &str) -> VaultCard {
    let site = v.get("site").and_then(Json::as_object);
    let site_text = |key: &str| site.map(|s| text(s, key)).unwrap_or_default();
    let flow = match kind {
        "request_secret_use" => FLOW_SECRET_USE,
        _ => FLOW_SECURE_INPUT,
    };
    let request_id = text(v, "requestId");
    VaultCard {
        id: vault_id(&request_id),
        request_id,
        flow: flow.into(),
        kind: text(v, "kind"),
        label: text(v, "label"),
        site_name: site_text("name"),
        site_domain: site_text("domain"),
        mode: text(v, "mode"),
        identity: v.get("identity") == Some(&Json::Bool(true)),
        status: text(v, "status"),
        secret_ref: text(v, "secretRef"),
    }
}

pub fn event_of(value: &Json) -> Option<StreamEvent> {
    let v = value.as_object()?;
    let frame = frame_of(v, v.get("type")?.as_str()?)?;
    Some(StreamEvent {
        seq: v.get("seq").and_then(Json::as_f64),
        at: opt_text(v, "at"),
        turn: opt_text(v, "turn"),
        frame,
    })
}

pub fn parse_data(data: &str) -> Option<StreamEvent> {
    let Ok(Json::Object(value)) = serde_json::from_str::<Json>(data) else {
        return Some(parse_error());
    };
    let kind = match value.get("type") {
        Some(Json::String(kind)) if EVENT_TYPES.contains(&kind.as_str()) => kind.clone(),
        Some(Json::String(_)) => return None,
        _ => return Some(parse_error()),
    };
    if !is_valid(&value, &kind) {
        return Some(parse_error());
    }
    event_of(&Json::Object(value))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn stamp(seq: f64) -> Json {
        json!({ "seq": seq, "at": "2026-11-25T21:26:38Z", "turn": "turn-1" })
    }

    fn with_stamp(seq: f64, body: Json) -> Json {
        let mut all = stamp(seq);
        all.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
        all
    }

    fn parse(event: &Json) -> Option<StreamEvent> {
        parse_data(&event.to_string())
    }

    fn is_parse_error(event: Option<StreamEvent>) -> bool {
        matches!(event, Some(StreamEvent { frame: Frame::Error { error }, .. }) if error.code == STREAM_PARSE)
    }

    #[test]
    fn parses_every_frame_type_of_the_bot_contract() {
        let since = "2026-11-25T21:26:30Z".to_string();
        let stamped = |seq: f64, frame: Frame| StreamEvent {
            seq: Some(seq),
            at: Some("2026-11-25T21:26:38Z".into()),
            turn: Some("turn-1".into()),
            frame,
        };
        let cases = [
            (json!({ "type": "token", "text": "안녕" }), Frame::Token { text: "안녕".into() }),
            (
                json!({ "type": "tool", "name": "draft_posting", "state": "ok", "summary": "공고 초안을 저장해요", "result": { "draft": { "id": "p1" } } }),
                Frame::Tool(ToolFrame {
                    name: "draft_posting".into(),
                    state: ToolState::Ok,
                    summary: "공고 초안을 저장해요".into(),
                    target: None,
                    result_line: None,
                    extra: None,
                    warning: None,
                    result: json!({ "draft": { "id": "p1" } }).as_object().cloned(),
                    label: None,
                    status: None,
                    started_at: None,
                    ended_at: None,
                }),
            ),
            (
                json!({ "type": "a2ui", "kind": "approval", "surfaceId": "a1", "messages": [{ "version": "v0.9.1", "createSurface": { "surfaceId": "a1" } }] }),
                Frame::A2ui {
                    kind: "approval".into(),
                    surface_id: "a1".into(),
                    messages: vec![json!({ "version": "v0.9.1", "createSurface": { "surfaceId": "a1" } })],
                },
            ),
            (
                json!({ "type": "status", "text": "대기 중", "phase": "queued", "since": since, "ahead": 2 }),
                Frame::Status {
                    text: "대기 중".into(),
                    phase: StatusPhase::Queued { ahead: 2.0 },
                    since: since.clone(),
                },
            ),
            (
                json!({ "type": "status", "text": "답을 기다려요", "phase": "waiting", "since": since, "for": "answer", "cardId": "a1" }),
                Frame::Status {
                    text: "답을 기다려요".into(),
                    phase: StatusPhase::Waiting {
                        card_id: "a1".into(),
                        waiting_for: "answer".into(),
                    },
                    since: since.clone(),
                },
            ),
            (
                json!({ "type": "think", "seconds": 3, "phase": "plan" }),
                Frame::Think {
                    seconds: 3.0,
                    phase: "plan".into(),
                },
            ),
            (
                json!({ "type": "file", "name": "05_final_resume.md", "mime": "text/markdown", "fileId": "f1", "documentId": "d1", "downloadUrl": "/files/f1" }),
                Frame::File {
                    name: "05_final_resume.md".into(),
                    mime: "text/markdown".into(),
                    file_id: "f1".into(),
                    document_id: Some("d1".into()),
                    download_url: "/files/f1".into(),
                },
            ),
            (
                json!({
                    "type": "codeSession",
                    "sessionId": "cs1",
                    "title": "버그 수정",
                    "status": "ready",
                    "repo": { "owner": "acme", "name": "api", "ref": "main" },
                    "createdAt": "2026-11-25T21:26:38Z"
                }),
                Frame::CodeSession {
                    session_id: "cs1".into(),
                    title: "버그 수정".into(),
                    status: "ready".into(),
                    repo_owner: "acme".into(),
                    repo_name: "api".into(),
                    repo_ref: "main".into(),
                    created_at: "2026-11-25T21:26:38Z".into(),
                },
            ),
            (
                json!({ "type": "notice", "text": "사이트를 읽지 못했어요" }),
                Frame::Notice {
                    text: "사이트를 읽지 못했어요".into(),
                },
            ),
            (json!({ "type": "cancelled", "resumable": true }), Frame::Cancelled { resumable: true }),
            (
                json!({ "type": "done", "operation": null, "awaiting": "approval" }),
                Frame::Done {
                    operation: Json::Null,
                    awaiting: Some(Awaiting::Approval),
                    sources: None,
                },
            ),
        ];
        for (i, (body, frame)) in cases.into_iter().enumerate() {
            let seq = i as f64 + 1.0;
            assert_eq!(parse(&with_stamp(seq, body)), Some(stamped(seq, frame)));
        }
    }

    #[test]
    fn a_tool_action_approval_reads_the_top_level_id_args_options_and_rows() {
        let event = with_stamp(
            1.0,
            json!({
                "type": "approval",
                "id": "5b0e6c1e-9a1f-5d1c-8c55-2f7d3a1b9e40",
                "kind": "TOOL_ACTION",
                "title": "사이트에서 제출해요",
                "summary": "사이트에서 제출해요",
                "toolName": "site_submit",
                "args": {
                    "i": 3,
                    "label": "지원하기",
                    "url": "https://example.co.kr/apply/123",
                    "fields": [
                        { "label": "이름", "value": "김푸시", "kind": "text" },
                        { "label": "희망 직무", "value": "백엔드", "kind": "select" },
                        { "label": "이력서", "value": "이력서.pdf", "kind": "file" },
                        { "label": "비밀번호", "value": "••••", "kind": "secret" }
                    ]
                },
                "options": [
                    { "id": "approve", "label": "실행" },
                    { "id": "reject", "label": "닫기" }
                ],
                "rows": [
                    { "label": "사이트", "value": "https://example.co.kr/apply/123" },
                    { "label": "누를 버튼", "value": "지원하기" },
                    { "label": "이름", "value": "김푸시" },
                    { "label": "희망 직무", "value": "백엔드" },
                    { "label": "이력서", "value": "이력서.pdf" },
                    { "label": "비밀번호", "value": "••••" },
                    { "label": "되돌릴 수 없어요", "value": "누르면 사이트에 바로 보내져요. 보낸 뒤에는 여기서 취소할 수 없어요." }
                ]
            }),
        );
        let Frame::ToolAction(card) = parse(&event).unwrap().frame else {
            panic!("not a tool action")
        };
        assert_eq!(card.id, "5b0e6c1e-9a1f-5d1c-8c55-2f7d3a1b9e40");
        assert_eq!(card.tool, "site_submit");
        assert_eq!(card.args.i, 3);
        assert_eq!(card.args.label, "지원하기");
        assert_eq!(
            card.args.fields.iter().map(|field| field.kind).collect::<Vec<_>>(),
            [ToolFieldKind::Text, ToolFieldKind::Select, ToolFieldKind::File, ToolFieldKind::Secret]
        );
        assert_eq!(card.args.fields[3].value, "••••");
        assert_eq!(card.options.iter().map(|option| option.id.as_str()).collect::<Vec<_>>(), ["approve", "reject"]);
        let rows = card.rows.unwrap();
        assert_eq!(rows[5].label, "비밀번호");
        assert_eq!(rows[5].value, "••••");
    }

    #[test]
    fn a_tool_action_without_rows_keeps_its_title_and_summary() {
        let event = with_stamp(
            1.0,
            json!({
                "type": "approval",
                "id": "card-1",
                "kind": "TOOL_ACTION",
                "title": "사이트에서 제출해요",
                "summary": "사이트에서 제출해요",
                "toolName": "site_submit",
                "args": { "i": 3, "label": "지원하기", "url": "https://example.co.kr/apply/123", "fields": [] },
                "options": [{ "id": "approve", "label": "실행" }]
            }),
        );
        let Frame::ToolAction(card) = parse(&event).unwrap().frame else {
            panic!("not a tool action")
        };
        assert_eq!(card.id, "card-1");
        assert!(card.rows.is_none());
    }

    #[test]
    fn a_stage_change_approval_reads_the_posting_stage_and_note_rows() {
        let event = with_stamp(
            1.0,
            json!({
                "type": "approval",
                "id": "card-stage",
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
            }),
        );
        let Frame::ToolAction(card) = parse(&event).unwrap().frame else {
            panic!("not a tool action")
        };
        assert_eq!(card.tool, "update_application_stage");
        assert!(card.args.fields.is_empty());
        assert_eq!(card.options.iter().map(|option| option.id.as_str()).collect::<Vec<_>>(), ["approve", "reject"]);
        let rows = card.rows.unwrap();
        assert_eq!(
            rows.iter().map(|row| (row.label.as_str(), row.value.as_str())).collect::<Vec<_>>(),
            [("지원", "백엔드 엔지니어"), ("단계", "서류 심사 → 면접"), ("메모", "면접 일정 조율"),]
        );
    }

    #[test]
    fn a_stage_change_approval_without_a_note_has_no_memo_row() {
        let event = with_stamp(
            1.0,
            json!({
                "type": "approval",
                "id": "card-stage-no-note",
                "kind": "TOOL_ACTION",
                "title": "지원 단계를 바꿔요",
                "summary": "지원 단계를 바꿔요",
                "toolName": "update_application_stage",
                "args": {
                    "application_id": "9f1c0b6e-1f6a-4b1e-9a7f-0b0a1f2f3c4d",
                    "stage": "SCREENING",
                    "note": null
                },
                "options": [
                    { "id": "approve", "label": "실행" },
                    { "id": "reject", "label": "닫기" }
                ],
                "rows": [
                    { "label": "지원", "value": "백엔드 엔지니어" },
                    { "label": "단계", "value": "지원함 → 서류 심사" }
                ]
            }),
        );
        let Frame::ToolAction(card) = parse(&event).unwrap().frame else {
            panic!("not a tool action")
        };
        let rows = card.rows.unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.label != "메모"));
    }

    #[test]
    fn a_tool_action_without_fields_still_reads_its_args_and_options() {
        let event = with_stamp(
            1.0,
            json!({
                "type": "approval",
                "id": "card-no-fields",
                "kind": "TOOL_ACTION",
                "title": "지원 단계를 바꿔요",
                "summary": "지원 단계를 바꿔요",
                "toolName": "update_application_stage",
                "args": {
                    "application_id": "9f1c0b6e-1f6a-4b1e-9a7f-0b0a1f2f3c4d",
                    "stage": "INTERVIEW"
                },
                "options": [{ "id": "approve", "label": "실행" }]
            }),
        );
        let Frame::ToolAction(card) = parse(&event).unwrap().frame else {
            panic!("not a tool action")
        };
        assert_eq!(card.id, "card-no-fields");
        assert!(card.args.fields.is_empty());
        assert!(card.rows.is_none());
    }

    #[test]
    fn an_evidence_draft_choice_reads_the_top_level_id_and_keeps_the_options_in_order() {
        let event = with_stamp(
            1.0,
            json!({
                "type": "choice",
                "id": "approval-1",
                "kind": "EVIDENCE_DRAFT",
                "title": "프로젝트를 경력에 넣을까요?",
                "options": [
                    { "id": "add", "label": "넣기" },
                    { "id": "edit", "label": "고치기" },
                    { "id": "skip", "label": "안 넣기" }
                ],
                "evidenceId": "evidence-1",
                "summary": "한 단락 요약"
            }),
        );
        let Frame::EvidenceDraft(card) = parse(&event).unwrap().frame else {
            panic!("not an evidence draft")
        };
        assert_eq!(card.id, "approval-1");
        assert_eq!(card.evidence_id, "evidence-1");
        assert_eq!(card.title, "프로젝트를 경력에 넣을까요?");
        assert_eq!(card.summary, "한 단락 요약");
        assert_eq!(
            card.options.iter().map(|option| option.id.as_str()).collect::<Vec<_>>(),
            ["add", "edit", "skip"]
        );
        assert_eq!(
            card.options.iter().map(|option| option.label.as_str()).collect::<Vec<_>>(),
            ["넣기", "고치기", "안 넣기"]
        );
    }

    #[test]
    fn a_date_is_an_rfc_3339_time_or_day_and_nothing_else() {
        let token = |at: &str| {
            let mut event = with_stamp(1.0, json!({ "type": "token", "text": "a" }));
            event["at"] = json!(at);
            parse(&event)
        };
        for at in [
            "2026-11-25T21:26:38+0900",
            "2026-11-25t21:26:38z",
            "2026-11-25 21:26:38.5Z",
            "2026-11-25 21:26:38-05:30",
            "2026-11-25",
            "2026-02-30T00:00:00Z",
        ] {
            assert!(!is_parse_error(token(at)), "{at}");
        }
        for at in [
            "2026-11-25T21:26:38+09",
            "Tue, 25 Nov 2026 21:26:38 GMT",
            "2026/11/25",
            "26-11-25",
            "2026-11-25 21",
            "2026-13-01",
        ] {
            assert!(is_parse_error(token(at)), "{at}");
        }
    }

    #[test]
    fn takes_an_error_frame_without_a_stamp_as_the_stream_itself_raises_it() {
        let parsed = parse(&json!({ "type": "error", "error": { "code": "FEATURE_DISABLED", "message": "" } })).unwrap();
        assert_eq!(
            parsed,
            StreamEvent {
                seq: None,
                at: None,
                turn: None,
                frame: Frame::Error {
                    error: ServerError {
                        code: "FEATURE_DISABLED".into(),
                        message: String::new(),
                        user_message: String::new(),
                        details: None
                    }
                },
            }
        );
    }

    #[test]
    fn turns_unreadable_json_into_a_stream_parse_error() {
        assert!(is_parse_error(parse_data("{\"type\":\"tok")));
        assert!(is_parse_error(parse_data("[1,2]")));
    }

    #[test]
    fn rejects_a_known_frame_whose_fields_break_the_contract() {
        assert!(is_parse_error(parse(&json!({ "type": "token", "text": "a" }))));
        assert!(is_parse_error(parse(&with_stamp(1.0, json!({ "type": "token", "text": 1 })))));
        assert!(is_parse_error(parse(&with_stamp(
            1.0,
            json!({ "type": "status", "text": "x", "phase": "waiting", "since": "2026-11-25T21:26:30Z" })
        ))));
        assert!(is_parse_error(parse(&with_stamp(
            1.0,
            json!({ "type": "status", "text": "x", "phase": "queued", "since": "2026-11-25T21:26:30Z" })
        ))));
        assert!(is_parse_error(parse(&json!({ "type": "error", "error": { "message": "no code" } }))));
    }

    #[test]
    fn rejects_values_outside_the_contract_bad_dates_tool_states_status_phases_awaiting_kinds() {
        let mut bad_at = with_stamp(1.0, json!({ "type": "token", "text": "a" }));
        bad_at["at"] = json!("yesterday");
        assert!(is_parse_error(parse(&bad_at)));
        assert!(is_parse_error(parse(&with_stamp(
            1.0,
            json!({ "type": "status", "text": "x", "phase": "working", "since": "now" })
        ))));
        assert!(is_parse_error(parse(&with_stamp(
            1.0,
            json!({ "type": "status", "text": "x", "phase": "sleeping", "since": "2026-11-25T21:26:30Z" })
        ))));
        assert!(is_parse_error(parse(&with_stamp(
            1.0,
            json!({ "type": "tool", "name": "x", "state": "done", "summary": "x" })
        ))));
        assert!(is_parse_error(parse(&with_stamp(
            1.0,
            json!({ "type": "done", "operation": null, "awaiting": "payment" })
        ))));
    }

    #[test]
    fn skips_a_frame_type_it_does_not_know_yet() {
        assert_eq!(parse(&with_stamp(1.0, json!({ "type": "heartbeat" }))), None);
    }

    #[test]
    fn parses_the_stored_user_message_frame_without_a_stamp() {
        let parsed = parse_data(r#"{"type":"user_message","id":"m1","text":"my password is ••••","masked":true}"#).unwrap();
        assert_eq!(parsed.frame.type_name(), "user_message");
        assert_eq!((parsed.seq, parsed.at, parsed.turn), (None, None, None));
    }

    #[test]
    fn a_user_message_frame_without_its_stored_fields_is_a_parse_error() {
        assert!(is_parse_error(parse_data(r#"{"type":"user_message","id":"m1","text":"x"}"#)));
        assert!(is_parse_error(parse_data(r#"{"type":"user_message","id":"m1","text":"x","masked":"yes"}"#)));
    }

    #[test]
    fn vault_frames_read_the_card_and_never_a_value() {
        let secure = parse(&with_stamp(
            1.0,
            json!({ "type": "request_secure_input", "requestId": "r1", "kind": "otp", "label": "인증 코드", "site": { "domain": "a.kr", "name": "A" }, "mode": "ephemeral", "identity": true, "status": "pending", "expiresAt": "2026-11-25T21:10:00Z" }),
        ))
        .unwrap();
        let Frame::Vault(card) = secure.frame else { panic!("a vault card") };
        assert_eq!(
            (
                card.request_id.as_str(),
                card.flow.as_str(),
                card.kind.as_str(),
                card.site_domain.as_str(),
                card.identity
            ),
            ("r1", "secureInput", "otp", "a.kr", true)
        );
        let used = parse(&with_stamp(2.0, json!({ "type": "request_secret_use", "requestId": "u1", "secretRef": "s1", "site": { "domain": "a.kr", "name": "A" }, "label": "로그인", "status": "approved", "expiresAt": "2026-11-25T21:10:00Z" }))).unwrap();
        let Frame::Vault(card) = used.frame else { panic!("a vault card") };
        assert_eq!((card.flow.as_str(), card.secret_ref.as_str()), ("secretUse", "s1"));
        let chat = parse(&with_stamp(3.0, json!({ "type": "secret_in_chat", "messageId": "m1" }))).unwrap();
        assert_eq!(chat.frame, Frame::SecretInChat { message_id: "m1".into() });
    }

    #[test]
    fn a_vault_frame_with_an_unknown_kind_or_status_is_a_parse_error() {
        let bad_kind = with_stamp(
            1.0,
            json!({ "type": "request_secure_input", "requestId": "r1", "kind": "card", "label": "x", "status": "pending" }),
        );
        let bad_status = with_stamp(2.0, json!({ "type": "request_secret_use", "requestId": "u1", "status": "pending-ish" }));
        assert!(is_parse_error(parse(&bad_kind)) && is_parse_error(parse(&bad_status)));
    }
}
