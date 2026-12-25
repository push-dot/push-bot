use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde_json::Value as Json;

use super::answer::{credit_refusal, usage_exhausted, CreditRefusal};
use super::bot_text::{keep_block_words, plain_line, plain_of, split_bot_text, Block, Line};
use crate::features::a2ui::{surface_view, CardInput, ModelEdit, SurfaceView, ViewInput};
use crate::features::chat::constants::{
    MS_PER_SECOND, NEEDS_PERSON, STREAM_LOST, UNREADABLE_SOURCE, UPLOAD_FAILED, UPLOAD_NO_BODY, UPLOAD_PAGE_LIMIT, UPLOAD_QUOTA, UPLOAD_REJECTED,
    UPLOAD_TOO_LARGE, UPLOAD_TOO_LONG,
};
use crate::features::chat::types::{
    Attachment, Awaiting, ChatItem, ChatState, EvidenceAnswer, EvidenceDraftCard, HandoverView, Link, Run, RunNotice, ServerError, ToolActionCard,
    ToolActionRowView, ToolActionView, ToolAnswer, ToolItem, ToolRowView, ToolState, VaultCard,
};
use crate::features::files::storage_quota_text;
use crate::features::vault::{is_refused_label, secret_use_title, site_line, FLOW_SECRET_USE, KIND_LOGIN, MODE_EPHEMERAL};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::SITE_ACTIONS_ENABLED;
use crate::shared::utils::names::display_name;
use crate::shared::utils::text::{encode_uri_component, keep_hangul_words, split_paragraphs};

pub const READ_OFF_CODE: &str = "FILES_READ_OFF";
const STORED_THINKING: [&str; 3] = ["생각 중", "생각하는 중…", "Thinking"];
const CARD_BUTTON: [&str; 2] = ["누를 버튼", "Button to click"];
const CARD_WARNING: [&str; 2] = ["되돌릴 수 없어요", "This can't be undone"];
const CARD_SITE: [&str; 2] = ["사이트", "Site"];
const QUEUE_BUSY: &str = "QUEUE_BUSY";
const BILLING_LOCKED: &str = "BILLING_LOCKED";
const TURN_INTERRUPTED: &str = "TURN_INTERRUPTED";
const SECONDS_PER_MINUTE: f64 = 60.0;
const ANSWERS_KEPT: usize = 500;
const CARDS_KEPT: usize = 500;

pub fn awaiting_text(language: &str, awaiting: Awaiting) -> String {
    match awaiting {
        Awaiting::Approval => catalog_text(language, "chat.awaiting.approval", &[]),
        Awaiting::Choice => catalog_text(language, "chat.awaiting.choice", &[]),
    }
}

fn unread_file(attachment: &Attachment) -> UnreadFile {
    let reason = match attachment.unread_reason.as_deref() {
        None => "",
        Some("CONSENT_REQUIRED") => "CONSENT_REQUIRED",
        Some("AI_TRANSFER_UPDATE_REQUIRED") => "AI_TRANSFER_UPDATE_REQUIRED",
        Some("UNREADABLE_SOURCE") => "UNREADABLE_SOURCE",
        Some(_) => "TRY_AGAIN",
    };
    UnreadFile {
        id: attachment.id.clone(),
        title: display_name(&attachment.title).to_string(),
        reason: reason.into(),
        notice: matches!(reason, "CONSENT_REQUIRED" | "AI_TRANSFER_UPDATE_REQUIRED"),
        updated: reason == "AI_TRANSFER_UPDATE_REQUIRED",
    }
}

fn error_text_of(language: &str, code: &str) -> Option<String> {
    Some(match code {
        "FEATURE_DISABLED" | "INSUFFICIENT_CREDITS" => catalog_text(language, "chat.error.usageBody", &[]),
        "NO_ANSWER" => catalog_text(language, "chat.error.noAnswer", &[]),
        "PLAN_REQUIRED" => catalog_text(language, "chat.error.planRequired", &[]),
        QUEUE_BUSY => catalog_text(language, "chat.error.queueBusy", &[]),
        "APPROVAL_ALREADY_RESOLVED" => catalog_text(language, "chat.error.approvalResolved", &[]),
        "APPROVAL_EXPIRED" => catalog_text(language, "chat.error.approvalExpired", &[]),
        "NOT_CONFIGURED" => catalog_text(language, "chat.error.notConfigured", &[]),
        "SAMPLE_POSTING" => catalog_text(language, "chat.error.samplePosting", &[]),
        READ_OFF_CODE => catalog_text(language, "chat.error.readOff", &[]),
        UPLOAD_FAILED => catalog_text(language, "chat.error.uploadFailed", &[]),
        UPLOAD_NO_BODY => catalog_text(language, "chat.error.uploadNoBody", &[]),
        UNREADABLE_SOURCE => catalog_text(language, "chat.unread.unreadableSource", &[]),
        UPLOAD_REJECTED => catalog_text(language, "chat.error.uploadRejected", &[]),
        UPLOAD_TOO_LARGE => catalog_text(language, "chat.error.uploadTooLarge", &[]),
        UPLOAD_QUOTA => catalog_text(language, "chat.error.uploadQuota", &[]),
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    User,
    Sending,
    Failed,
    Bot,
    Notice,
    ReadOff,
    Surface,
    ToolAction,
    Handover,
    EvidenceDraft,
    File,
    CodeSession,
    Vault,
    Queued,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    Succeeded,
    Interrupted,
    Cancelled,
    Failed,
}

pub fn run_outcome(status: &str) -> Option<RunOutcome> {
    Some(match status {
        "succeeded" | "completed" | "done" => RunOutcome::Succeeded,
        "interrupted" | "waiting_input" | "waiting" => RunOutcome::Interrupted,
        "cancelled" | "canceled" => RunOutcome::Cancelled,
        "failed" | "error" => RunOutcome::Failed,
        _ => return None,
    })
}

pub fn code_session_status_label(language: &str, status: &str) -> String {
    match run_outcome(status) {
        Some(RunOutcome::Succeeded) => catalog_text(language, "code.session.status.completed", &[]),
        Some(RunOutcome::Interrupted) => catalog_text(language, "code.session.status.waiting", &[]),
        Some(RunOutcome::Cancelled) => catalog_text(language, "code.session.status.cancelled", &[]),
        Some(RunOutcome::Failed) => catalog_text(language, "code.session.status.failed", &[]),
        None => match status {
            "creating" => catalog_text(language, "chat.codeSession.creating", &[]),
            "ready" => catalog_text(language, "chat.codeSession.ready", &[]),
            "active" => catalog_text(language, "code.session.status.running", &[]),
            "archived" => catalog_text(language, "chat.codeSession.archived", &[]),
            "running" => catalog_text(language, "code.session.status.running", &[]),
            "idle" => catalog_text(language, "chat.codeSession.idle", &[]),
            _ => String::new(),
        },
    }
}

pub fn tool_status_label(language: &str, status: &str) -> String {
    match run_outcome(status) {
        Some(RunOutcome::Succeeded) => catalog_text(language, "code.session.status.completed", &[]),
        Some(RunOutcome::Interrupted) => catalog_text(language, "chat.toolStatus.waiting", &[]),
        Some(RunOutcome::Cancelled) => catalog_text(language, "chat.tool.cancelled", &[]),
        Some(RunOutcome::Failed) => catalog_text(language, "code.session.status.failed", &[]),
        None => match status {
            "running" => catalog_text(language, "code.session.status.running", &[]),
            _ => String::new(),
        },
    }
}

fn tool_elapsed(language: &str, tool: &ToolItem) -> String {
    if !matches!(tool.status.as_str(), "done" | "failed") {
        return String::new();
    }
    tool.elapsed_seconds()
        .filter(|seconds| *seconds >= 1.0)
        .map(|seconds| {
            let seconds = format!("{seconds:.1}");
            catalog_text(language, "chat.tool.elapsed", &[("s", &seconds)])
        })
        .unwrap_or_default()
}

fn tool_line(language: &str, tool: &ToolItem, label: &str) -> String {
    let text = match tool.status.as_str() {
        "done" | "failed" if !tool.summary.is_empty() => tool.summary.clone(),
        "done" | "failed" => label.to_string(),
        _ => label.to_string(),
    };
    let elapsed = tool_elapsed(language, tool);
    if elapsed.is_empty() {
        text
    } else {
        format!("{text} · {elapsed}")
    }
}

fn repo_label(owner: &str, name: &str, reference: &str) -> String {
    if owner.is_empty() && name.is_empty() {
        return String::new();
    }
    let repo = if owner.is_empty() {
        name.to_string()
    } else if name.is_empty() {
        owner.to_string()
    } else {
        format!("{owner}/{name}")
    };
    if reference.is_empty() {
        repo
    } else {
        format!("{repo} @ {reference}")
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VaultRow {
    pub flow: String,
    pub kind: String,
    pub request_id: String,
    pub status: String,
    pub title: String,
    pub site: String,
    pub note: String,
    pub refused: bool,
    pub identity: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceDraftView {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub evidence_id: String,
    pub options: Vec<crate::features::chat::ToolActionOption>,
    pub answer: String,
    pub answerable: bool,
}

fn vault_row(language: &str, card: &VaultCard) -> VaultRow {
    let site = site_line(&card.site_name, &card.site_domain);
    let base = VaultRow {
        flow: card.flow.clone(),
        kind: card.kind.clone(),
        request_id: card.request_id.clone(),
        status: card.status.clone(),
        site: site.clone(),
        identity: card.identity,
        ..VaultRow::default()
    };
    match card.flow.as_str() {
        FLOW_SECRET_USE => VaultRow {
            title: secret_use_title(&card.site_name, &card.site_domain),
            note: card.label.clone(),
            ..base
        },
        _ => VaultRow {
            title: card.label.clone(),
            note: catalog_text(
                language,
                if card.mode == MODE_EPHEMERAL {
                    "vault.note.ephemeral"
                } else {
                    "vault.note.persistent"
                },
                &[],
            ),
            refused: is_refused_label(&card.label),
            ..base
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceLink {
    pub key: String,
    pub title: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnreadFile {
    pub id: String,
    pub title: String,
    pub reason: String,
    pub notice: bool,
    pub updated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatRow {
    pub id: String,
    pub message_id: String,
    pub kind: RowKind,
    pub text: String,
    pub error_code: String,
    pub retryable: bool,
    pub retry: bool,
    pub retry_turn: String,
    pub blocks: Arc<Vec<Block>>,
    pub paragraphs: Arc<Vec<Vec<Block>>>,
    pub sources: Vec<SourceLink>,
    pub surface_kind: String,
    pub url: String,
    pub marked: Line,
    pub live: bool,
    pub card: Vec<Arc<SurfaceView>>,
    pub tool_action: Option<ToolActionView>,
    pub handover: Option<HandoverView>,
    pub tool: Option<ToolRowView>,
    pub evidence: Option<EvidenceDraftView>,
    pub undo: String,
    pub label: String,
    pub files: Vec<UnreadFile>,
    pub session_id: String,
    pub code_status: String,
    pub repo_label: String,
    pub vault: VaultRow,
}

impl ChatRow {
    pub fn new(id: &str, kind: RowKind) -> ChatRow {
        ChatRow {
            id: id.into(),
            message_id: String::new(),
            kind,
            text: String::new(),
            error_code: String::new(),
            retryable: true,
            retry: false,
            retry_turn: String::new(),
            blocks: Arc::new(vec![]),
            paragraphs: Arc::new(vec![]),
            sources: vec![],
            surface_kind: String::new(),
            url: String::new(),
            marked: Line::default(),
            live: false,
            card: vec![],
            tool_action: None,
            handover: None,
            tool: None,
            evidence: None,
            undo: String::new(),
            label: String::new(),
            files: vec![],
            session_id: String::new(),
            code_status: String::new(),
            repo_label: String::new(),
            vault: VaultRow::default(),
        }
    }
}

pub type Edits = BTreeMap<String, Vec<ModelEdit>>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CardContext {
    pub edits: Edits,
    pub answerable: String,
    pub busy: bool,
    pub newest_result: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mascot {
    Idle,
    Think,
    Work,
    Help,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThreadView {
    pub rows: Vec<ChatRow>,
    pub running: bool,
    pub status: String,
    pub mascot: Mascot,
    pub link: &'static str,
    pub delay_ms: f64,
    pub refresh: bool,
    pub reconnecting_banner: bool,
    pub reconnect_started_at: f64,
    pub elapsed: f64,
    pub answerable: String,
    pub newest_result: String,
    pub awaiting: bool,
    pub credits_out: bool,
    pub credits_held: bool,
    pub failed: bool,
}

struct Kept<T> {
    limit: usize,
    tick: u64,
    entries: HashMap<String, (u64, T)>,
}

impl<T: Clone> Kept<T> {
    fn new(limit: usize) -> Kept<T> {
        Kept {
            limit,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    fn take(&mut self, id: &str, fresh: impl FnOnce(Option<T>) -> T) -> T {
        self.tick += 1;
        let value = fresh(self.entries.remove(id).map(|(_, v)| v));
        self.entries.insert(id.into(), (self.tick, value.clone()));
        if self.entries.len() > self.limit {
            if let Some(oldest) = self.entries.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone()) {
                self.entries.remove(&oldest);
            }
        }
        value
    }
}

#[derive(Clone)]
struct Answer {
    text: String,
    blocks: Arc<Vec<Block>>,
    paragraphs: Arc<Vec<Vec<Block>>>,
    plain: String,
}

thread_local! {
    static ANSWERS: RefCell<Kept<Answer>> = RefCell::new(Kept::new(ANSWERS_KEPT));
    static CARDS: RefCell<Kept<(String, Arc<SurfaceView>)>> = RefCell::new(Kept::new(CARDS_KEPT));
}

fn drawn_answer(id: &str, text: &str) -> Answer {
    ANSWERS.with(|kept| {
        kept.borrow_mut().take(id, |hit| match hit {
            Some(hit) if hit.text == text => hit,
            _ => {
                let blocks = split_bot_text(text);
                let parts = split_paragraphs(text);
                let paragraphs = if parts.len() > 1 {
                    Arc::new(parts.iter().map(|part| split_bot_text(part).iter().map(keep_block_words).collect()).collect())
                } else {
                    Arc::new(vec![])
                };
                Answer {
                    text: text.into(),
                    plain: plain_of(&blocks),
                    blocks: Arc::new(blocks.iter().map(keep_block_words).collect()),
                    paragraphs,
                }
            }
        })
    })
}

fn card_of(language: &str, surface_id: &str, kind: &str, messages: &str, ctx: &CardContext) -> Arc<SurfaceView> {
    let input = ViewInput {
        card: CardInput {
            surface_id: surface_id.into(),
            kind: kind.into(),
            messages: messages.into(),
        },
        edits: ctx.edits.get(surface_id).cloned().unwrap_or_default(),
        interactive: ctx.answerable == surface_id,
        busy: ctx.busy,
        newest_result: ctx.newest_result.clone(),
        language: language.into(),
    };
    let key = format!("{input:?}");
    CARDS.with(|kept| {
        kept.borrow_mut()
            .take(surface_id, |hit| match hit {
                Some(hit) if hit.0 == key => hit,
                _ => (key.clone(), Arc::new(surface_view(&input))),
            })
            .1
    })
}

fn retry_after_of(details: Option<&Json>) -> f64 {
    match details.and_then(|d| d.get("retryAfterSec")).and_then(Json::as_f64) {
        Some(sec) if sec > 0.0 => sec.ceil(),
        _ => 0.0,
    }
}

fn default_error(language: &str) -> String {
    catalog_text(language, "chat.error.default", &[])
}

fn queue_busy_text(language: &str, details: Option<&Json>) -> String {
    let sec = retry_after_of(details);
    if sec == 0.0 {
        return error_text_of(language, QUEUE_BUSY).unwrap_or_else(|| default_error(language));
    }
    let billing = details.and_then(|d| d.get("reason")).and_then(Json::as_str) == Some(BILLING_LOCKED);
    let prefix = if billing {
        catalog_text(language, "chat.error.billingPrefix", &[])
    } else {
        catalog_text(language, "chat.error.busyPrefix", &[])
    };
    let sec = sec.to_string();
    let suffix = catalog_text(language, "chat.error.retrySuffix", &[("n", &sec)]);
    format!("{prefix} {suffix}")
}

pub fn error_text(language: &str, code: &str, details: Option<&Json>) -> String {
    match code {
        STREAM_LOST => catalog_text(language, "chat.error.lost", &[]),
        QUEUE_BUSY => queue_busy_text(language, details),
        "INSUFFICIENT_CREDITS" if credit_refusal(details) == CreditRefusal::RunningTurns => catalog_text(language, "chat.error.runningTurns", &[]),
        UPLOAD_QUOTA => storage_quota_text(language, details)
            .map(|body| catalog_text(language, "chat.error.storageFull", &[("body", &body)]))
            .unwrap_or_else(|| error_text_of(language, code).unwrap_or_else(|| default_error(language))),
        UPLOAD_PAGE_LIMIT => {
            let count = details.and_then(|d| d.get("count")).and_then(Json::as_u64).unwrap_or_default().to_string();
            scan_refusal(language, &catalog_text(language, "files.scan.pageLimit", &[("count", &count)]))
        }
        UPLOAD_TOO_LONG => scan_refusal(language, &catalog_text(language, "files.scan.tooLong", &[])),
        _ => error_text_of(language, code).unwrap_or_else(|| default_error(language)),
    }
}

fn scan_refusal(language: &str, body: &str) -> String {
    format!("{}. {body}", catalog_text(language, "files.rejected.title", &[]))
}

fn error_row_text(language: &str, error: &ServerError) -> String {
    if error.code == NEEDS_PERSON {
        return error.user_message.clone();
    }
    error_text(language, &error.code, error.details.as_ref())
}

pub fn elapsed_text(language: &str, seconds: f64) -> String {
    let min = (seconds / SECONDS_PER_MINUTE).floor();
    let sec = seconds % SECONDS_PER_MINUTE;
    if min > 0.0 {
        let min = min.to_string();
        let sec = sec.to_string();
        catalog_text(language, "chat.elapsed.minutes", &[("minutes", &min), ("seconds", &sec)])
    } else {
        let sec = sec.to_string();
        catalog_text(language, "chat.elapsed.seconds", &[("seconds", &sec)])
    }
}

fn notice_text(language: &str, notice: &RunNotice) -> String {
    match notice {
        RunNotice::Failed { text } => text.clone(),
        RunNotice::Stopped { resumable: true } => catalog_text(language, "chat.stop.resumable", &[]),
        RunNotice::Stopped { resumable: false } => catalog_text(language, "chat.stop.dropped", &[]),
    }
}

pub fn source_path(a: &Attachment) -> String {
    format!("/materials/{}/{}", a.kind, encode_uri_component(&a.id))
}

pub fn text_row(id: &str, kind: RowKind, text: &str) -> ChatRow {
    ChatRow {
        text: text.into(),
        marked: plain_line(text),
        ..ChatRow::new(id, kind)
    }
}

fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url).ok()?.host_str().map(str::to_string)
}

fn tool_action_view(card: &ToolActionCard, answer: Option<ToolAnswer>, answerable: bool) -> ToolActionView {
    let raw = card.rows.clone().unwrap_or_default();
    let button = raw.iter().position(|row| CARD_BUTTON.contains(&row.label.as_str()));
    let warning = raw.iter().position(|row| CARD_WARNING.contains(&row.label.as_str()));
    let fields = match (button, warning) {
        (Some(button), Some(warning)) if button < warning => Some(button + 1..warning),
        _ => None,
    };
    let mut field_index = -1i64;
    let mut field_count = 0i64;
    let rows = raw
        .iter()
        .enumerate()
        .map(|(at, row)| {
            let is_field = fields.as_ref().is_some_and(|range| range.contains(&at));
            if is_field {
                field_count += 1;
            }
            let value = if !is_field && CARD_SITE.contains(&row.label.as_str()) {
                host_of(&card.args.url).unwrap_or_else(|| row.value.clone())
            } else {
                row.value.clone()
            };
            ToolActionRowView {
                label: row.label.clone(),
                value,
                field_index: if is_field {
                    field_index += 1;
                    field_index
                } else {
                    -1
                },
            }
        })
        .collect();
    ToolActionView {
        id: card.id.clone(),
        title: card.title.clone(),
        summary: card.summary.clone(),
        tool: card.tool.clone(),
        rows,
        has_rows: card.rows.as_ref().is_some_and(|rows| !rows.is_empty()),
        field_count,
        foot: card.foot.clone(),
        options: card.options.clone(),
        answered: answer.map_or("", ToolAnswer::as_str).into(),
        answerable,
    }
}

fn evidence_view(card: &EvidenceDraftCard, answer: Option<EvidenceAnswer>) -> EvidenceDraftView {
    EvidenceDraftView {
        id: card.id.clone(),
        title: card.title.clone(),
        summary: card.summary.clone(),
        evidence_id: card.evidence_id.clone(),
        options: card.options.clone(),
        answer: answer.map_or("", EvidenceAnswer::as_str).into(),
        answerable: answer.is_none(),
    }
}

fn site_action_tool(tool: &str) -> bool {
    matches!(tool, "site_submit" | "submit_form" | "site_login" | "site_fill_secret")
}

fn row_of(language: &str, item: &ChatItem, ctx: &CardContext) -> Option<ChatRow> {
    if !SITE_ACTIONS_ENABLED {
        match item {
            ChatItem::Vault(card) if card.kind == KIND_LOGIN => return None,
            ChatItem::ToolAction { card, .. } if site_action_tool(&card.tool) => return None,
            _ => {}
        }
    }
    Some(match item {
        ChatItem::User { id, text, chips, attachments } => {
            let unread = attachments.iter().any(|a| a.unread_reason.is_some());
            let chip_label = chips.iter().flatten().map(|c| display_name(c)).collect::<Vec<_>>().join(", ");
            let label = if chip_label.is_empty() {
                attachments.iter().map(|a| display_name(&a.title)).collect::<Vec<_>>().join(", ")
            } else {
                chip_label
            };
            ChatRow {
                text: text.clone(),
                marked: plain_line(text),
                label,
                files: if unread { attachments.iter().map(unread_file).collect() } else { vec![] },
                ..ChatRow::new(id, RowKind::User)
            }
        }
        ChatItem::AgentText {
            id,
            text,
            sources,
            undo,
            message_id,
        } => {
            let drawn = drawn_answer(id, text);
            ChatRow {
                text: text.clone(),
                blocks: drawn.blocks,
                paragraphs: drawn.paragraphs,
                label: drawn.plain,
                sources: sources
                    .iter()
                    .flatten()
                    .map(|s| SourceLink {
                        key: format!("{}-{}", s.kind, s.id),
                        title: keep_hangul_words(display_name(&s.title)),
                        path: source_path(s),
                    })
                    .collect(),
                undo: undo.clone().unwrap_or_default(),
                message_id: message_id.clone().unwrap_or_else(|| id.clone()),
                ..ChatRow::new(id, RowKind::Bot)
            }
        }
        ChatItem::Notice { id, notice } => text_row(id, RowKind::Notice, &notice_text(language, notice)),
        ChatItem::Tool(tool) => {
            let label = tool.label.clone().filter(|l| !l.is_empty())?;
            let line = tool_line(language, tool, &label);
            ChatRow {
                tool: Some(ToolRowView {
                    label,
                    status: tool_status_label(language, &tool.status),
                    state: match run_outcome(&tool.status) {
                        Some(RunOutcome::Succeeded) => "done",
                        Some(RunOutcome::Failed | RunOutcome::Cancelled) => "failed",
                        _ => "",
                    },
                    elapsed: tool_elapsed(language, tool),
                    summary: tool.summary.clone(),
                    line,
                }),
                ..ChatRow::new(&tool.id, RowKind::Tool)
            }
        }
        ChatItem::Error { error, .. } if usage_exhausted(error) => return None,
        ChatItem::Error { id, error, .. } if error.code == READ_OFF_CODE => text_row(id, RowKind::ReadOff, &catalog_text(language, "chat.error.readOff", &[])),
        ChatItem::Error { id, error, retry, retry_turn } => {
            let sample = error.code == "SAMPLE_POSTING";
            let text = if sample
                || error.code == TURN_INTERRUPTED
                || (error.code == "INSUFFICIENT_CREDITS" && credit_refusal(error.details.as_ref()) == CreditRefusal::RunningTurns)
            {
                error_row_text(language, error)
            } else if *retry && !error.user_message.is_empty() {
                error.user_message.clone()
            } else {
                error_row_text(language, error)
            };
            ChatRow {
                error_code: if error.code == NEEDS_PERSON || error.code == STREAM_LOST {
                    error.code.clone()
                } else {
                    String::new()
                },
                retry: *retry && !sample,
                retry_turn: retry_turn.clone().unwrap_or_default(),
                ..text_row(id, RowKind::Notice, &text)
            }
        }
        ChatItem::ToolAction { card, answer } => ChatRow {
            tool_action: Some(tool_action_view(card, *answer, ctx.answerable == card.id)),
            ..ChatRow::new(&card.id, RowKind::ToolAction)
        },
        ChatItem::Handover {
            id,
            operation_id,
            status,
            error,
        } => ChatRow {
            handover: Some(HandoverView {
                id: operation_id.clone(),
                operation_id: operation_id.clone(),
                status: status.as_str().into(),
                error: error.clone(),
            }),
            ..ChatRow::new(id, RowKind::Handover)
        },
        ChatItem::EvidenceDraft { card, answer } => ChatRow {
            evidence: Some(evidence_view(card, *answer)),
            ..ChatRow::new(&card.id, RowKind::EvidenceDraft)
        },
        ChatItem::Surface { id, kind, messages } => {
            let messages = Json::Array(messages.clone()).to_string();
            ChatRow {
                surface_kind: kind.clone(),
                card: vec![card_of(language, id, kind, &messages, ctx)],
                text: messages,
                ..ChatRow::new(id, RowKind::Surface)
            }
        }
        ChatItem::File { id, name, url } => ChatRow {
            text: name.clone(),
            url: url.clone(),
            label: display_name(name).into(),
            ..ChatRow::new(id, RowKind::File)
        },
        ChatItem::CodeSession {
            id,
            session_id,
            title,
            status,
            repo_owner,
            repo_name,
            repo_ref,
            ..
        } => ChatRow {
            text: if title.is_empty() { "Code".into() } else { title.clone() },
            label: code_session_status_label(language, status),
            session_id: session_id.clone(),
            code_status: status.clone(),
            repo_label: repo_label(repo_owner, repo_name, repo_ref),
            ..ChatRow::new(id, RowKind::CodeSession)
        },
        ChatItem::Vault(card) => ChatRow {
            vault: vault_row(language, card),
            ..ChatRow::new(&card.id, RowKind::Vault)
        },
        ChatItem::Think { .. } | ChatItem::Worked { .. } => return None,
    })
}

fn answer_says_it_was_cut(items: &[ChatItem], at: usize) -> bool {
    let ChatItem::Error { error, retry: true, .. } = &items[at] else {
        return false;
    };
    let said = error.message.trim();
    if error.code != TURN_INTERRUPTED || said.is_empty() {
        return false;
    }
    let asked = |i: &ChatItem| matches!(i, ChatItem::User { .. });
    let from = items[..at].iter().rposition(asked).map_or(0, |user| user + 1);
    let to = items[at..].iter().position(asked).map_or(items.len(), |user| at + user);
    let answer = items[from..to].iter().rev().find_map(|i| match i {
        ChatItem::AgentText { text, .. } => Some(text),
        _ => None,
    });
    answer.is_some_and(|text| text.trim_end().ends_with(said))
}

pub fn rows_of(language: &str, items: &[ChatItem], ctx: &CardContext) -> Vec<ChatRow> {
    items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| {
            let row = row_of(language, item, ctx)?;
            Some(if answer_says_it_was_cut(items, at) {
                ChatRow {
                    text: String::new(),
                    marked: plain_line(""),
                    ..row
                }
            } else {
                row
            })
        })
        .collect()
}

fn status_of(language: &str, s: &ChatState) -> (String, Mascot) {
    match &s.run {
        Run::Awaiting { awaiting: Some(awaiting), .. } => (awaiting_text(language, *awaiting), Mascot::Help),
        Run::Running { status, waiting_on, .. } => match status {
            _ if waiting_on.is_some() => (status.as_ref().map(|s| s.text.clone()).unwrap_or_default(), Mascot::Help),
            _ if s.liveness.slow && status.as_ref().is_none_or(|st| st.ahead.is_none()) => (catalog_text(language, "chat.status.slow", &[]), Mascot::Work),
            None => (catalog_text(language, "chat.status.thinking", &[]), Mascot::Think),
            Some(st) if STORED_THINKING.contains(&st.text.as_str()) => (catalog_text(language, "chat.status.thinking", &[]), Mascot::Think),
            Some(st) => match st.ahead {
                Some(ahead) if ahead > 0.0 => {
                    let queue = catalog_text(language, "chat.status.queue", &[]);
                    let ahead = ahead.to_string();
                    (
                        catalog_text(language, "chat.status.queueAhead", &[("queue", &queue), ("n", &ahead)]),
                        Mascot::Idle,
                    )
                }
                Some(_) => (catalog_text(language, "chat.status.queue", &[]), Mascot::Idle),
                None => (st.text.strip_suffix('…').unwrap_or(&st.text).into(), Mascot::Work),
            },
        },
        _ => (String::new(), Mascot::Idle),
    }
}

fn elapsed_of(s: &ChatState, now: f64) -> f64 {
    match &s.run {
        Run::Running { started_at, .. } => ((now - started_at) / MS_PER_SECOND).floor().max(0.0),
        Run::Awaiting { awaiting: Some(_), .. } => 0.0,
        _ => -1.0,
    }
}

fn failed_item(item: &ChatItem) -> bool {
    const UNCOUNTED: [&str; 8] = [
        UPLOAD_FAILED,
        UPLOAD_NO_BODY,
        UPLOAD_REJECTED,
        UPLOAD_TOO_LARGE,
        UPLOAD_QUOTA,
        UPLOAD_PAGE_LIMIT,
        UPLOAD_TOO_LONG,
        QUEUE_BUSY,
    ];
    match item {
        ChatItem::Error { error, .. } => !UNCOUNTED.contains(&error.code.as_str()),
        ChatItem::Tool(tool) => tool.state == ToolState::Err && tool.error.as_deref().is_some_and(|e| !e.is_empty()),
        ChatItem::Notice { notice, .. } => !matches!(notice, RunNotice::Stopped { .. }),
        _ => false,
    }
}

pub fn turn_failed(items: &[ChatItem]) -> bool {
    let from = items.iter().rposition(|i| matches!(i, ChatItem::User { .. })).map_or(0, |i| i + 1);
    items[from..].iter().any(failed_item)
}

fn credits_refused(items: &[ChatItem]) -> bool {
    matches!(items.last(), Some(ChatItem::Error { error, .. }) if usage_exhausted(error))
}

fn credits_held(items: &[ChatItem]) -> bool {
    matches!(
        items.last(),
        Some(ChatItem::Error { error, .. })
            if error.code == "INSUFFICIENT_CREDITS"
                && credit_refusal(error.details.as_ref()) == CreditRefusal::RunningTurns
    )
}

pub fn thread_of(language: &str, s: &ChatState, now: f64, edits: &Edits, queued: bool) -> ThreadView {
    let answerable = match &s.run {
        Run::Awaiting { surface_id, .. } => surface_id.clone().unwrap_or_default(),
        _ => String::new(),
    };
    let newest_result = s
        .items
        .iter()
        .rev()
        .find(|x| matches!(x, ChatItem::Surface { kind, .. } if kind == "result"))
        .map(|x| x.id().to_string())
        .unwrap_or_default();
    let running = matches!(s.run, Run::Running { .. });
    let ctx = CardContext {
        edits: edits.clone(),
        answerable: answerable.clone(),
        busy: running || queued,
        newest_result: newest_result.clone(),
    };
    let (status, mascot) = status_of(language, s);
    ThreadView {
        rows: rows_of(language, &s.items, &ctx),
        running,
        status,
        mascot,
        link: s.link.phase(),
        delay_ms: match s.link {
            Link::Resume { delay_ms, .. } => delay_ms,
            _ => 0.0,
        },
        refresh: matches!(s.link, Link::Resume { refresh: true, .. }),
        reconnecting_banner: s.reconnecting_banner,
        reconnect_started_at: s.reconnect_started_at.unwrap_or(-1.0),
        elapsed: elapsed_of(s, now),
        answerable,
        newest_result,
        awaiting: matches!(s.run, Run::Awaiting { awaiting: Some(_), .. }),
        credits_out: credits_refused(&s.items),
        credits_held: credits_held(&s.items),
        failed: turn_failed(&s.items)
            || matches!(s.run, Run::Running { waiting_on: Some(_), .. })
            || matches!(s.run, Run::Awaiting { surface_id: Some(_), .. }),
    }
}
