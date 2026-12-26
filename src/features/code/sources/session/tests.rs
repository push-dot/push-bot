use crate::features::chat::{Block, BlockKind};
use crate::features::code::api::{
    events as read_events, outcome_failure, ActionWire, AttachmentWire, EventWire, MessageWire, PublishFileWire, PublishTotalsWire, PublishWire,
};
use crate::features::code::sources::session::actions::set_action_failure;
use crate::features::code::sources::session::frames::{apply_actions, apply_frame, apply_publish, apply_saved, frame_of, Frame};
use crate::features::code::sources::session::request::{
    attachment_shape_in, kind_label, model_rejected_outcome, send_failure, size_label, title_of, with_attachments, with_model,
};
use crate::features::code::sources::session::thread::ended_no_active_stream;
use crate::features::code::sources::session::view::{list_view_counted, md_blocks, md_paragraphs, plan_heading, Desk, View};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use serde_json::json;

const FENCED: &str = "```text\nNPM_INSTALL_EXIT=0 left-pad\nPIP_INSTALL_EXIT=0\nCURL_EXAMPLE_COM_EXIT=0\nBODY=Push Code blocked network access to example.com: this host is not on the allowlist.\nCURL_HTTP_EXIT=0 BODY=Push Code blocked network access to neverssl.com: this host is not on the allowlist.\nGIT_GITHUB_EXIT=0\nKEY_IS_DUMMY=yes\nALLOWLIST_ENV=/etc/ssl/certs/ca-certificates.crt\n```";

const FENCED_BODY: [&str; 8] = [
    "NPM_INSTALL_EXIT=0 left-pad",
    "PIP_INSTALL_EXIT=0",
    "CURL_EXAMPLE_COM_EXIT=0",
    "BODY=Push Code blocked network access to example.com: this host is not on the allowlist.",
    "CURL_HTTP_EXIT=0 BODY=Push Code blocked network access to neverssl.com: this host is not on the allowlist.",
    "GIT_GITHUB_EXIT=0",
    "KEY_IS_DUMMY=yes",
    "ALLOWLIST_ENV=/etc/ssl/certs/ca-certificates.crt",
];

fn line_texts(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .flat_map(|b| b.lines.iter())
        .map(|l| l.parts.iter().map(|p| p.text.as_str()).collect())
        .collect()
}

fn reopened(messages: &[(&str, &str)], events: &[(&str, &str)]) -> View {
    let messages = messages
        .iter()
        .enumerate()
        .map(|(at, (role, body))| MessageWire {
            id: format!("m{at}"),
            role: (*role).into(),
            body: (*body).into(),
            attachments: Vec::new(),
        })
        .collect();
    let events = events
        .iter()
        .enumerate()
        .map(|(at, (kind, text))| EventWire {
            seq: at as f64 + 1.0,
            kind: (*kind).into(),
            text: (*text).into(),
            ..EventWire::default()
        })
        .collect();
    let mut view = View::fresh("s1");
    apply_saved("ko", 0.0, crate::shared::utils::time::KOREA, &mut view, messages, events);
    view
}

const TWO_TURNS: [(&str, &str); 4] = [("user", "q1"), ("assistant", "a1"), ("user", "q2"), ("assistant", "a2")];

const LOST_KO: &str = "서버가 작업을 놓쳤어요. 쓴 크레딧은 없어요.";

const LOST_EN: &str = "The server lost this run. No credits were used.";

fn lost_event(seq: f64, message: &str) -> EventWire {
    EventWire {
        seq,
        kind: "error".into(),
        error_code: "RUN_LOST".into(),
        error_message: message.into(),
        error_reason: "FREE".into(),
        ..EventWire::default()
    }
}

fn live(view: &mut View, data: serde_json::Value) {
    let frame = frame_of("ko", &data.to_string()).unwrap();
    apply_frame("ko", limit_now(), crate::shared::utils::time::KOREA, view, frame);
}

fn limit_now() -> f64 {
    crate::shared::utils::time::KOREA.date(2026, 12, 23).ms + 20.0 * 3_600_000.0
}

fn stored(events: serde_json::Value) -> Vec<EventWire> {
    read_events(&json!({ "events": events }))
}

mod actions;
mod replies;
