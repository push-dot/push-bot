use super::card;
use crate::features::chat::{Block, BlockKind, ChatRow, Line, Mascot, RowKind, ThreadView};
use crate::shapes;

fn row_kind(kind: RowKind) -> &'static str {
    match kind {
        RowKind::User => "user",
        RowKind::Bot => "bot",
        RowKind::Notice => "notice",
        RowKind::ReadOff => "readOff",
        RowKind::Surface => "surface",
        RowKind::File => "file",
        RowKind::Queued => "queued",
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

fn line(l: &Line) -> shapes::Line {
    shapes::Line {
        parts: l
            .parts
            .iter()
            .map(|p| shapes::Part {
                text: p.text.clone(),
                bold: p.bold,
                route: p.route.clone(),
                mark: f64::from(p.mark),
            })
            .collect(),
    }
}

fn block(b: &Block) -> shapes::Block {
    shapes::Block {
        kind: block_kind(b.kind).into(),
        level: f64::from(b.level),
        route: b.route.clone(),
        lines: b.lines.iter().map(line).collect(),
        head: b.head.clone(),
        rows: b
            .rows
            .iter()
            .map(|r| shapes::TableRow {
                cells: r.cells.iter().map(line).collect(),
            })
            .collect(),
        widths: b.widths.clone(),
    }
}

pub fn row(r: &ChatRow) -> shapes::ChatRow {
    shapes::ChatRow {
        id: r.id.clone(),
        kind: row_kind(r.kind).into(),
        text: r.text.clone(),
        blocks: r.blocks.iter().map(block).collect(),
        sources: r
            .sources
            .iter()
            .map(|s| shapes::SourceLink {
                key: s.key.clone(),
                title: s.title.clone(),
                path: s.path.clone(),
            })
            .collect(),
        surface_kind: r.surface_kind.clone(),
        url: r.url.clone(),
        marked: line(&r.marked),
        live: r.live,
        card: r.card.iter().map(|c| card::view(c)).collect(),
        undo: r.undo.clone(),
        label: r.label.clone(),
    }
}

pub struct Extra {
    pub rows: Vec<ChatRow>,
    pub version: f64,
    pub sending: bool,
    pub flushable: bool,
    pub stop_error: String,
    pub consent: bool,
}

pub fn chat_view(t: &ThreadView, extra: Extra) -> shapes::ChatView {
    shapes::ChatView {
        rows: extra.rows.iter().map(row).collect(),
        running: t.running,
        status: t.status.clone(),
        mascot: mascot(t.mascot).into(),
        link: t.link.into(),
        delay_ms: t.delay_ms,
        refresh: t.refresh,
        answerable: t.answerable.clone(),
        newest_result: t.newest_result.clone(),
        version: extra.version,
        sending: extra.sending,
        flushable: extra.flushable,
        stop_error: extra.stop_error,
        elapsed: t.elapsed,
        consent: extra.consent,
        awaiting: t.awaiting,
        credits_out: t.credits_out,
        failed: t.failed,
    }
}

pub fn rows(rows: &[ChatRow]) -> Vec<shapes::ChatRow> {
    rows.iter().map(row).collect()
}
