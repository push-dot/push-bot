use serde_json::{Map, Value as Json};

use super::constants::STREAM_PARSE;
use super::types::{date_ms, Attachment, Awaiting, Frame, ServerError, StatusPhase, StreamEvent, ToolFrame, ToolState};

const EVENT_TYPES: [&str; 10] = ["token", "status", "tool", "a2ui", "think", "file", "notice", "cancelled", "done", "error"];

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
        "a2ui" => &[("kind", Field::Text), ("surfaceId", Field::Text), ("messages", Field::Array)],
        "think" => &[("seconds", Field::Number)],
        "file" => &[("name", Field::Text), ("fileId", Field::Text), ("downloadUrl", Field::Text)],
        "notice" => &[("text", Field::Text)],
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
    if kind == "error" {
        return value["error"].get("code").is_some_and(Json::is_string);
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
    })
}

pub fn server_error_of(value: &Json) -> ServerError {
    let empty = Map::new();
    let v = value.as_object().unwrap_or(&empty);
    ServerError {
        code: text(v, "code"),
        message: text(v, "message"),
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
        }),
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
        "notice" => Frame::Notice { text: text(v, "text") },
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
        let events = [
            json!({ "type": "token", "text": "안녕" }),
            json!({ "type": "tool", "name": "draft_posting", "state": "ok", "summary": "공고 초안을 저장해요", "result": { "draft": { "id": "p1" } } }),
            json!({ "type": "a2ui", "kind": "approval", "surfaceId": "a1", "messages": [{ "version": "v0.9.1", "createSurface": { "surfaceId": "a1" } }] }),
            json!({ "type": "status", "text": "대기 중", "phase": "queued", "since": "2026-11-25T21:26:30Z", "ahead": 2 }),
            json!({ "type": "status", "text": "답을 기다려요", "phase": "waiting", "since": "2026-11-25T21:26:30Z", "for": "answer", "cardId": "a1" }),
            json!({ "type": "think", "seconds": 3, "phase": "plan" }),
            json!({ "type": "file", "name": "05_final_resume.md", "mime": "text/markdown", "fileId": "f1", "documentId": "d1", "downloadUrl": "/files/f1" }),
            json!({ "type": "notice", "text": "사이트를 읽지 못했어요" }),
            json!({ "type": "cancelled", "resumable": true }),
            json!({ "type": "done", "operation": null, "awaiting": "approval" }),
        ];
        for (i, body) in events.into_iter().enumerate() {
            let event = with_stamp(i as f64 + 1.0, body);
            let parsed = parse(&event).unwrap();
            assert_eq!(parsed, event_of(&event).unwrap());
            assert_eq!(parsed.frame.type_name(), event["type"]);
            assert_eq!((parsed.seq, parsed.turn.as_deref()), (Some(i as f64 + 1.0), Some("turn-1")));
        }
        let Some(StreamEvent {
            frame: Frame::Status { phase, .. },
            ..
        }) = parse(&with_stamp(
            1.0,
            json!({ "type": "status", "text": "x", "phase": "queued", "since": "2026-11-25T21:26:30Z", "ahead": 2 }),
        ))
        else {
            panic!()
        };
        assert_eq!(phase, StatusPhase::Queued { ahead: 2.0 });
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
}
