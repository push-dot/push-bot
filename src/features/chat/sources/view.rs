use super::card;
use crate::features::chat::{Block, BlockKind, ChatRow, EvidenceDraftView, HandoverView, Line, Mascot, RowKind, ThreadView, ToolActionView};
use crate::shapes;
use crate::shared::utils::evidence::evidence_summary_lines_in;

fn row_kind(kind: RowKind) -> &'static str {
    match kind {
        RowKind::User => "user",
        RowKind::Sending => "sending",
        RowKind::Failed => "failed",
        RowKind::Bot => "bot",
        RowKind::Notice => "notice",
        RowKind::ReadOff => "readOff",
        RowKind::Surface => "surface",
        RowKind::ToolAction => "toolAction",
        RowKind::Handover => "handover",
        RowKind::EvidenceDraft => "evidence",
        RowKind::File => "file",
        RowKind::CodeSession => "codeSession",
        RowKind::Vault => "vault",
        RowKind::Queued => "queued",
        RowKind::Tool => "tool",
    }
}

fn block_kind(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Paragraph => "paragraph",
        BlockKind::Heading => "heading",
        BlockKind::Sub => "sub",
        BlockKind::Link => "link",
        BlockKind::Bullets => "bullets",
        BlockKind::Ordered => "ordered",
        BlockKind::List => "list",
        BlockKind::Table => "table",
        BlockKind::Code => "code",
    }
}

fn mascot(m: Mascot) -> &'static str {
    match m {
        Mascot::Idle => "idle",
        Mascot::Think => "think",
        Mascot::Work => "work",
        Mascot::Help => "help",
    }
}

pub(crate) fn line(l: Line) -> shapes::Line {
    shapes::Line {
        depth: f64::from(l.depth),
        parts: l
            .parts
            .into_iter()
            .map(|p| shapes::Part {
                text: p.text,
                bold: p.bold,
                italic: p.italic,
                route: p.route,
                mark: f64::from(p.mark),
                code: p.code,
            })
            .collect(),
    }
}

pub(crate) fn block(b: Block) -> shapes::Block {
    shapes::Block {
        kind: block_kind(b.kind).into(),
        level: f64::from(b.level),
        route: b.route,
        lines: b.lines.into_iter().map(line).collect(),
        head: b.head,
        rows: b
            .rows
            .into_iter()
            .map(|r| shapes::TableRow {
                cells: r.cells.into_iter().map(line).collect(),
            })
            .collect(),
        widths: b.widths,
    }
}

fn tool_action(view: ToolActionView) -> shapes::ToolActionView {
    shapes::ToolActionView {
        id: view.id,
        title: view.title,
        summary: view.summary,
        tool: view.tool,
        rows: view
            .rows
            .into_iter()
            .map(|row| shapes::ToolActionRow {
                label: row.label,
                value: row.value,
                field_index: row.field_index as f64,
            })
            .collect(),
        has_rows: view.has_rows,
        field_count: view.field_count as f64,
        foot: view.foot,
        options: view
            .options
            .into_iter()
            .map(|option| shapes::ToolActionOption {
                id: option.id,
                label: option.label,
            })
            .collect(),
        answered: view.answered,
        answerable: view.answerable,
    }
}

fn handover(view: HandoverView) -> shapes::HandoverView {
    shapes::HandoverView {
        id: view.id,
        operation_id: view.operation_id,
        status: view.status,
        error: view.error,
    }
}

fn evidence(language: &str, view: EvidenceDraftView) -> shapes::EvidenceDraftView {
    shapes::EvidenceDraftView {
        id: view.id,
        title: view.title,
        summary_lines: evidence_summary_lines_in(language, &view.summary),
        summary: view.summary,
        evidence_id: view.evidence_id,
        options: view
            .options
            .into_iter()
            .map(|option| shapes::ToolActionOption {
                id: option.id,
                label: option.label,
            })
            .collect(),
        answer: view.answer,
        answerable: view.answerable,
    }
}

pub fn row(language: &str, r: ChatRow) -> shapes::ChatRow {
    shapes::ChatRow {
        id: r.id,
        message_id: r.message_id,
        kind: row_kind(r.kind).into(),
        text: r.text,
        error_code: r.error_code,
        retryable: r.retryable,
        retry: r.retry,
        retry_turn: r.retry_turn,
        blocks: std::sync::Arc::unwrap_or_clone(r.blocks).into_iter().map(block).collect(),
        paragraphs: std::sync::Arc::unwrap_or_clone(r.paragraphs)
            .into_iter()
            .map(|p| p.into_iter().map(block).collect())
            .collect(),
        sources: r
            .sources
            .into_iter()
            .map(|s| shapes::SourceLink {
                key: s.key,
                title: s.title,
                path: s.path,
            })
            .collect(),
        surface_kind: r.surface_kind,
        url: r.url,
        marked: line(r.marked),
        live: r.live,
        card: r.card.into_iter().map(|c| card::view(&c)).collect(),
        tool_action: r.tool_action.map(tool_action),
        handover: r.handover.map(handover),
        tool: r.tool.map(|tool| shapes::ToolRow {
            label: tool.label,
            status: tool.status,
            state: tool.state.into(),
            elapsed: tool.elapsed,
            summary: tool.summary,
            line: tool.line,
        }),
        evidence: r.evidence.map(|view| evidence(language, view)),
        undo: r.undo,
        label: r.label,
        files: r
            .files
            .into_iter()
            .map(|f| shapes::UnreadFile {
                id: f.id,
                title: f.title,
                reason: f.reason,
                notice: f.notice,
                updated: f.updated,
            })
            .collect(),
        session_id: r.session_id,
        code_status: r.code_status,
        repo_label: r.repo_label,
        vault: shapes::VaultRow {
            flow: r.vault.flow,
            kind: r.vault.kind,
            request_id: r.vault.request_id,
            status: r.vault.status,
            title: r.vault.title,
            site: r.vault.site,
            note: r.vault.note,
            refused: r.vault.refused,
            identity: r.vault.identity,
        },
    }
}

pub struct Extra {
    pub language: String,
    pub rows: Vec<ChatRow>,
    pub version: f64,
    pub sending: bool,
    pub flushable: bool,
    pub stop_error: String,
    pub consent: bool,
    pub unaccepted: bool,
    pub accept_in_ms: f64,
    pub retrying: bool,
    pub reread_ms: f64,
    pub reread_key: f64,
    pub history: bool,
}

pub fn chat_view(t: &ThreadView, extra: Extra) -> shapes::ChatView {
    shapes::ChatView {
        rows: rows(&extra.language, extra.rows),
        running: t.running,
        status: t.status.clone(),
        mascot: mascot(t.mascot).into(),
        link: t.link.into(),
        delay_ms: t.delay_ms,
        refresh: t.refresh,
        reconnecting_banner: t.reconnecting_banner,
        reconnect_started_at: t.reconnect_started_at,
        answerable: t.answerable.clone(),
        newest_result: t.newest_result.clone(),
        version: extra.version,
        sending: extra.sending,
        reading: false,
        flushable: extra.flushable,
        stop_error: extra.stop_error,
        elapsed: t.elapsed,
        consent: extra.consent,
        awaiting: t.awaiting,
        credits_out: t.credits_out,
        credits_held: t.credits_held,
        failed: t.failed,
        unaccepted: extra.unaccepted,
        accept_in_ms: extra.accept_in_ms,
        retrying: extra.retrying,
        reread_ms: extra.reread_ms,
        reread_key: extra.reread_key,
        diagnostics_pending: false,
        last_event_at: 0.0,
        last_byte_at: 0.0,
        byte_seq: 0.0,
        event_seq: 0.0,
        history: extra.history,
        notice: String::new(),
        notice_seq: 0.0,
        returned: String::new(),
        returned_seq: 0.0,
        stopped_unsent: false,
    }
}

pub fn rows(language: &str, rows: Vec<ChatRow>) -> Vec<shapes::ChatRow> {
    rows.into_iter().map(|r| row(language, r)).collect()
}
