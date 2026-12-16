use serde_json::{Map, Value as Json};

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
    pub details: Option<Json>,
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
    pub google_email: String,
    pub secret_ref: String,
    pub choice: String,
}

pub fn vault_id(request_id: &str) -> String {
    format!("vault-{request_id}")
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
            Frame::A2ui { .. } => "a2ui",
            Frame::Think { .. } => "think",
            Frame::File { .. } => "file",
            Frame::CodeSession { .. } => "codeSession",
            Frame::Notice { .. } => "notice",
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
    },
    AgentText {
        id: String,
        text: String,
        sources: Option<Vec<Attachment>>,
        undo: Option<String>,
    },
    Tool(ToolItem),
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
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            ChatItem::User { .. } => "user",
            ChatItem::AgentText { .. } => "agentText",
            ChatItem::Tool(_) => "tool",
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

#[derive(Debug, Clone, PartialEq)]
pub struct ChatState {
    pub items: Vec<ChatItem>,
    pub run: Run,
    pub link: Link,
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
    Closed(CloseReason),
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
    VaultStatus {
        request_id: String,
        status: String,
        choice: String,
    },
    Reopen {
        surface_id: String,
        error: ServerError,
    },
}

pub fn date_ms(iso: &str) -> f64 {
    Zone::new(0).parse(iso).map_or(f64::NAN, |at| at.ms)
}
