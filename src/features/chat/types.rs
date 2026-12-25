use serde_json::{Map, Value as Json};

use crate::features::chat::constants::MS_PER_SECOND;
use crate::shared::utils::time::Zone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Awaiting {
    Approval,
    Choice,
}

impl Awaiting {
    pub fn of(value: &str) -> Option<Awaiting> {
        match value {
            "approval" => Some(Awaiting::Approval),
            "choice" => Some(Awaiting::Choice),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportReason {
    Harmful,
    Wrong,
    Other,
}

impl ReportReason {
    pub const ALL: [ReportReason; 3] = [ReportReason::Harmful, ReportReason::Wrong, ReportReason::Other];

    pub fn of(value: &str) -> Option<ReportReason> {
        match value {
            "harmful" => Some(ReportReason::Harmful),
            "wrong" => Some(ReportReason::Wrong),
            "other" => Some(ReportReason::Other),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ReportReason::Harmful => "harmful",
            ReportReason::Wrong => "wrong",
            ReportReason::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    Run,
    Ok,
    Err,
    Wait,
}

impl ToolState {
    pub fn of(value: &str) -> Option<ToolState> {
        match value {
            "run" => Some(ToolState::Run),
            "ok" => Some(ToolState::Ok),
            "err" => Some(ToolState::Err),
            "wait" => Some(ToolState::Wait),
            _ => None,
        }
    }
}

pub use crate::shared::api::contract::Attachment;

#[derive(Debug, Clone, PartialEq)]
pub struct ServerError {
    pub code: String,
    pub message: String,
    pub user_message: String,
    pub details: Option<Json>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoverStatus {
    Waiting,
    Sending,
    Done,
    Expired,
}

impl HandoverStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            HandoverStatus::Waiting => "waiting",
            HandoverStatus::Sending => "sending",
            HandoverStatus::Done => "done",
            HandoverStatus::Expired => "expired",
        }
    }
}

pub fn handover_operation(operation: &Json) -> Option<String> {
    let operation = operation.as_object()?;
    if operation.get("status")?.as_str()? != "NEEDS_INPUT" {
        return None;
    }
    if operation.get("type")?.as_str()? != "BROWSER_HANDOVER" {
        return None;
    }
    let request = operation.get("inputRequest")?.as_object()?;
    if request.get("code")?.as_str()? != "HANDOVER" {
        return None;
    }
    Some(operation.get("id")?.as_str()?.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatusPhase {
    Queued { ahead: f64 },
    Thinking,
    Working,
    Waiting { card_id: String, waiting_for: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolFrame {
    pub name: String,
    pub state: ToolState,
    pub summary: String,
    pub target: Option<String>,
    pub result_line: Option<String>,
    pub extra: Option<Vec<String>>,
    pub warning: Option<String>,
    pub result: Option<Map<String, Json>>,
    pub label: Option<String>,
    pub status: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VaultCard {
    pub id: String,
    pub request_id: String,
    pub flow: String,
    pub kind: String,
    pub label: String,
    pub site_name: String,
    pub site_domain: String,
    pub mode: String,
    pub identity: bool,
    pub status: String,
    pub secret_ref: String,
}

pub fn vault_id(request_id: &str) -> String {
    format!("vault-{request_id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolFieldKind {
    Text,
    Select,
    File,
    Secret,
}

impl ToolFieldKind {
    pub fn of(value: &str) -> Option<ToolFieldKind> {
        match value {
            "text" => Some(ToolFieldKind::Text),
            "select" => Some(ToolFieldKind::Select),
            "file" => Some(ToolFieldKind::File),
            "secret" => Some(ToolFieldKind::Secret),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionField {
    pub label: String,
    pub value: String,
    pub kind: ToolFieldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionArgs {
    pub i: i64,
    pub label: String,
    pub url: String,
    pub fields: Vec<ToolActionField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionRow {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionCard {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub tool: String,
    pub args: ToolActionArgs,
    pub options: Vec<ToolActionOption>,
    pub rows: Option<Vec<ToolActionRow>>,
    pub foot: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceDraftCard {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub evidence_id: String,
    pub options: Vec<ToolActionOption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceAnswer {
    Added,
    Skipped,
    Edited,
    Resolved,
}

impl EvidenceAnswer {
    pub fn of_option(value: &str) -> Option<EvidenceAnswer> {
        match value {
            "add" => Some(EvidenceAnswer::Added),
            "skip" => Some(EvidenceAnswer::Skipped),
            "edit" => Some(EvidenceAnswer::Edited),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceAnswer::Added => "added",
            EvidenceAnswer::Skipped => "skipped",
            EvidenceAnswer::Edited => "edited",
            EvidenceAnswer::Resolved => "resolved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolAnswer {
    Approved,
    Rejected,
    Resolved,
}

impl ToolAnswer {
    pub fn of_option(value: &str) -> Option<ToolAnswer> {
        match value {
            "approve" => Some(ToolAnswer::Approved),
            "reject" => Some(ToolAnswer::Rejected),
            _ => None,
        }
    }

    pub fn of_status(value: &str) -> Option<ToolAnswer> {
        match value {
            "APPROVED" => Some(ToolAnswer::Approved),
            "REJECTED" => Some(ToolAnswer::Rejected),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ToolAnswer::Approved => "approved",
            ToolAnswer::Rejected => "rejected",
            ToolAnswer::Resolved => "resolved",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionRowView {
    pub label: String,
    pub value: String,
    pub field_index: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolActionView {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub tool: String,
    pub rows: Vec<ToolActionRowView>,
    pub has_rows: bool,
    pub field_count: i64,
    pub foot: String,
    pub options: Vec<ToolActionOption>,
    pub answered: String,
    pub answerable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandoverView {
    pub id: String,
    pub operation_id: String,
    pub status: String,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolRowView {
    pub label: String,
    pub status: String,
    pub state: &'static str,
    pub elapsed: String,
    pub summary: String,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Token {
        text: String,
    },
    Status {
        text: String,
        phase: StatusPhase,
        since: String,
    },
    Tool(ToolFrame),
    ToolAction(ToolActionCard),
    EvidenceDraft(EvidenceDraftCard),
    A2ui {
        kind: String,
        surface_id: String,
        messages: Vec<Json>,
    },
    Think {
        seconds: f64,
        phase: String,
    },
    File {
        name: String,
        mime: String,
        file_id: String,
        document_id: Option<String>,
        download_url: String,
    },
    CodeSession {
        session_id: String,
        title: String,
        status: String,
        repo_owner: String,
        repo_name: String,
        repo_ref: String,
        created_at: String,
    },
    Notice {
        text: String,
    },
    UserMessage {
        id: String,
        text: String,
        masked: bool,
    },
    Vault(VaultCard),
    SecretInChat {
        message_id: String,
    },
    Cancelled {
        resumable: bool,
    },
    Done {
        operation: Json,
        awaiting: Option<Awaiting>,
        sources: Option<Vec<Attachment>>,
    },
    Error {
        error: ServerError,
    },
}

impl Frame {
    pub fn type_name(&self) -> &'static str {
        match self {
            Frame::Token { .. } => "token",
            Frame::Status { .. } => "status",
            Frame::Tool(_) => "tool",
            Frame::ToolAction(_) => "approval",
            Frame::EvidenceDraft(_) => "choice",
            Frame::A2ui { .. } => "a2ui",
            Frame::Think { .. } => "think",
            Frame::File { .. } => "file",
            Frame::CodeSession { .. } => "codeSession",
            Frame::Notice { .. } => "notice",
            Frame::UserMessage { .. } => "user_message",
            Frame::Vault(_) => "vault",
            Frame::SecretInChat { .. } => "secretInChat",
            Frame::Cancelled { .. } => "cancelled",
            Frame::Done { .. } => "done",
            Frame::Error { .. } => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamEvent {
    pub seq: Option<f64>,
    pub at: Option<String>,
    pub turn: Option<String>,
    pub frame: Frame,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunNotice {
    Stopped { resumable: bool },
    Failed { text: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatItem {
    User {
        id: String,
        text: String,
        chips: Option<Vec<String>>,
        attachments: Vec<crate::shared::api::contract::Attachment>,
    },
    AgentText {
        id: String,
        text: String,
        sources: Option<Vec<Attachment>>,
        undo: Option<String>,
        message_id: Option<String>,
    },
    Tool(ToolItem),
    ToolAction {
        card: ToolActionCard,
        answer: Option<ToolAnswer>,
    },
    Handover {
        id: String,
        operation_id: String,
        status: HandoverStatus,
        error: String,
    },
    EvidenceDraft {
        card: EvidenceDraftCard,
        answer: Option<EvidenceAnswer>,
    },
    Surface {
        id: String,
        kind: String,
        messages: Vec<Json>,
    },
    Think {
        id: String,
        seconds: f64,
    },
    File {
        id: String,
        name: String,
        url: String,
    },
    CodeSession {
        id: String,
        session_id: String,
        title: String,
        status: String,
        repo_owner: String,
        repo_name: String,
        repo_ref: String,
        created_at: String,
    },
    Notice {
        id: String,
        notice: RunNotice,
    },
    Vault(VaultCard),
    Worked {
        id: String,
        seconds: f64,
    },
    Error {
        id: String,
        error: ServerError,
        retry: bool,
        retry_turn: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolItem {
    pub id: String,
    pub name: String,
    pub action: String,
    pub state: ToolState,
    pub target: Option<String>,
    pub result: Option<String>,
    pub extra: Option<Vec<String>>,
    pub warning: Option<String>,
    pub error: Option<String>,
    pub label: Option<String>,
    pub status: String,
    pub status_explicit: bool,
    pub summary: String,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
}

impl ToolItem {
    pub fn elapsed_seconds(&self) -> Option<f64> {
        let start = date_ms(self.started_at.as_deref()?);
        let end = date_ms(self.ended_at.as_deref()?);
        if start.is_nan() || end.is_nan() {
            return None;
        }
        Some((end - start) / MS_PER_SECOND)
    }
}

impl ChatItem {
    pub fn id(&self) -> &str {
        match self {
            ChatItem::User { id, .. }
            | ChatItem::AgentText { id, .. }
            | ChatItem::Surface { id, .. }
            | ChatItem::Think { id, .. }
            | ChatItem::File { id, .. }
            | ChatItem::CodeSession { id, .. }
            | ChatItem::Notice { id, .. }
            | ChatItem::Worked { id, .. }
            | ChatItem::Error { id, .. } => id,
            ChatItem::Tool(tool) => &tool.id,
            ChatItem::Vault(card) => &card.id,
            ChatItem::ToolAction { card, .. } => &card.id,
            ChatItem::Handover { id, .. } => id,
            ChatItem::EvidenceDraft { card, .. } => &card.id,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            ChatItem::User { .. } => "user",
            ChatItem::AgentText { .. } => "agentText",
            ChatItem::Tool(_) => "tool",
            ChatItem::ToolAction { .. } => "toolAction",
            ChatItem::Handover { .. } => "handover",
            ChatItem::EvidenceDraft { .. } => "evidenceDraft",
            ChatItem::Surface { .. } => "surface",
            ChatItem::Think { .. } => "think",
            ChatItem::File { .. } => "file",
            ChatItem::CodeSession { .. } => "codeSession",
            ChatItem::Notice { .. } => "notice",
            ChatItem::Vault(_) => "vault",
            ChatItem::Worked { .. } => "worked",
            ChatItem::Error { .. } => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunStatus {
    pub text: String,
    pub ahead: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    Idle {
        interrupted: bool,
    },
    Running {
        started_at: f64,
        status: Option<RunStatus>,
        waiting_on: Option<String>,
        after: Option<String>,
    },
    Awaiting {
        awaiting: Option<Awaiting>,
        surface_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    Closed,
    Reload,
    Open {
        turn: Option<String>,
        seq: Option<f64>,
        retries: usize,
        resend: bool,
    },
    Resend,
    Resume {
        turn: Option<String>,
        seq: f64,
        retries: usize,
        delay_ms: f64,
        refresh: bool,
        reload: bool,
    },
}

impl Link {
    pub fn phase(&self) -> &'static str {
        match self {
            Link::Closed => "closed",
            Link::Reload => "reload",
            Link::Open { .. } => "open",
            Link::Resend => "resend",
            Link::Resume { .. } => "resume",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Liveness {
    pub last_byte_at: f64,
    pub last_event_at: f64,
    pub last_lost_read_at: f64,
    pub reconnect_since: Option<f64>,
    pub server_user: bool,
    pub stream_gone_turn: Option<String>,
    pub slow: bool,
    pub reread_ms: f64,
    pub reread_key: f64,
    pub turn: Option<String>,
    pub previous_turn: Option<String>,
    pub bytes: u64,
    pub events: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatState {
    pub items: Vec<ChatItem>,
    pub run: Run,
    pub link: Link,
    pub reconnecting_banner: bool,
    pub reconnect_failures: usize,
    pub reconnect_started_at: Option<f64>,
    pub language: String,
    pub liveness: Liveness,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CloseReason {
    Ended,
    Idle,
    Unauthorized,
    Rejected(ServerError),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatAction {
    Send {
        id: String,
        text: String,
        at: f64,
        chips: Option<Vec<String>>,
    },
    Follow {
        turn: Option<String>,
        after: Option<f64>,
        at: f64,
        send: bool,
    },
    Frame(StreamEvent),
    UserMessage {
        local: String,
        id: String,
        text: String,
        masked: bool,
    },
    Closed {
        reason: CloseReason,
        at: f64,
    },
    Tick {
        at: f64,
        now: f64,
    },
    Stopped {
        resumable: bool,
    },
    Paused,
    Resent,
    Answer {
        surface_id: String,
        picked: Vec<String>,
        at: f64,
    },
    AnswerDone,
    Vault(Vec<VaultCard>),
    VaultExpire(Vec<String>),
    VaultStatus {
        request_id: String,
        status: String,
    },
    AnswerStatus {
        id: String,
        status: String,
    },
    HandoverSend {
        operation_id: String,
    },
    HandoverDone {
        operation_id: String,
    },
    HandoverFailed {
        operation_id: String,
        message: String,
        expired: bool,
    },
    EvidenceAnswered {
        id: String,
        option: String,
    },
    Reopen {
        surface_id: String,
        error: ServerError,
    },
}

pub fn date_ms(iso: &str) -> f64 {
    Zone::new(0).parse(iso).map_or(f64::NAN, |at| at.ms)
}
