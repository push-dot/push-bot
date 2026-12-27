use super::table_columns::column_percents;
use crate::shared::utils::text::{is_js_space, js_trim};
use crate::shared::utils::text::{keep_hangul_words, keep_parts_whole};
pub use inline::{line_depth, parts_of, without_bold_marks};
use inline::{line_link, line_of_with, plain_part};

mod inline;

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub route: String,
    pub mark: u8,
    pub code: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub parts: Vec<Part>,
    pub depth: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub cells: Vec<Line>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading,
    Sub,
    Link,
    Bullets,
    Ordered,
    List,
    Table,
    Code,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    pub level: u8,
    pub route: String,
    pub lines: Vec<Line>,
    pub head: Vec<String>,
    pub rows: Vec<TableRow>,
    pub widths: Vec<String>,
}

const MINOR_HEADING_FROM: usize = 3;

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn dotted(s: &str) -> bool {
    !s.chars().any(is_line_end)
}

fn content(rest: &str) -> Option<&str> {
    let first = rest.chars().next()?;
    if !is_js_space(first) {
        return None;
    }
    let text = rest.trim_matches(is_js_space);
    (!text.is_empty() && dotted(text)).then_some(text)
}

fn after_marker<'a>(line: &'a str, marker: impl Fn(&str) -> Option<usize>) -> Option<&'a str> {
    let rest = line.trim_start_matches(is_js_space);
    content(&rest[marker(rest)?..])
}

fn list_item(line: &str) -> Option<&str> {
    after_marker(line, |r| r.starts_with(['-', '*']).then_some(1))
}

fn bullet_item(line: &str) -> Option<&str> {
    after_marker(line, |r| r.starts_with('•').then_some('•'.len_utf8()))
}

fn ordered_item(line: &str) -> Option<(u8, &str)> {
    let rest = line.trim_start_matches(is_js_space);
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 || !rest[digits..].starts_with(['.', ')']) {
        return None;
    }
    let number = rest[..digits].parse().ok()?;
    let text = content(&rest[digits + 1..])?;
    Some((number, text))
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let hashes = line.len() - line.trim_start_matches('#').len();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    content(&line[hashes..]).map(|text| (hashes, text))
}

fn sub(line: &str) -> Option<&str> {
    content(line.strip_prefix('>')?)
}

fn is_table(line: &str) -> bool {
    let t = js_trim(line);
    t.len() >= 2 && t.starts_with('|') && t.ends_with('|') && dotted(t)
}

fn is_table_rule(line: &str) -> bool {
    let t = js_trim(line);
    if !(t.len() >= 2 && t.starts_with('|') && t.ends_with('|')) {
        return false;
    }
    t[1..t.len() - 1].split('|').all(|segment| {
        let s = js_trim(segment);
        let s = s.strip_prefix(':').unwrap_or(s);
        let s = s.strip_suffix(':').unwrap_or(s);
        s.len() >= 3 && s.bytes().all(|b| b == b'-')
    })
}

fn cells_of(line: &str) -> Vec<String> {
    let t = js_trim(line);
    let inner: String = t
        .chars()
        .skip(1)
        .collect::<Vec<_>>()
        .split_last()
        .map(|(_, rest)| rest.iter().collect())
        .unwrap_or_default();
    let mut cells = vec![];
    let mut current = String::new();
    let mut prev = None;
    for c in inner.chars() {
        if c == '|' && prev != Some('\\') {
            cells.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
        prev = Some(c);
    }
    cells.push(current);
    cells.iter().map(|cell| js_trim(cell).replace("\\|", "|")).collect()
}

fn block(kind: BlockKind) -> Block {
    Block {
        kind,
        level: 0,
        route: String::new(),
        lines: vec![],
        head: vec![],
        rows: vec![],
        widths: vec![],
    }
}

fn list_kind(line: &str) -> Option<(BlockKind, &str, u8)> {
    if let Some((number, text)) = ordered_item(line) {
        return Some((BlockKind::Ordered, text, number));
    }
    if let Some(text) = bullet_item(line) {
        return Some((BlockKind::Bullets, text, 0));
    }
    list_item(line).map(|text| (BlockKind::List, text, 0))
}

fn leading_ticks(line: &str) -> usize {
    line.trim_start_matches(is_js_space).chars().take_while(|&c| c == '`').count()
}

fn fence_open(line: &str) -> Option<usize> {
    let t = js_trim(line);
    let ticks = leading_ticks(line);
    (ticks >= 3 && !t[ticks..].contains("```")).then_some(ticks)
}

fn is_fence_close(line: &str, fence: usize) -> bool {
    let t = js_trim(line);
    leading_ticks(line) >= fence && !t.is_empty() && t.chars().all(|c| c == '`')
}

fn mark_code_lines(text: &str) -> Vec<(&str, bool)> {
    let mut out = vec![];
    let mut fence = 0;
    for line in text.split('\n') {
        if fence > 0 {
            out.push((line, true));
            if is_fence_close(line, fence) {
                fence = 0;
            }
            continue;
        }
        if let Some(ticks) = fence_open(line) {
            fence = ticks;
            out.push((line, true));
            continue;
        }
        out.push((line, false));
    }
    out
}

fn raw_line(text: &str) -> Line {
    Line {
        parts: vec![plain_part(text)],
        depth: 0,
    }
}

fn split_text(text: &str, inline_code: bool, autolink: bool, fences: bool) -> Vec<Block> {
    let mut blocks: Vec<Block> = vec![];
    let lines = mark_code_lines(text);
    let mut at = 0;
    while at < lines.len() {
        let (line, in_code) = lines[at];
        if fences && in_code {
            if let Some(fence) = fence_open(line) {
                let mut code_lines = Vec::new();
                let mut end = at + 1;
                while end < lines.len() {
                    let (inner, _) = lines[end];
                    if is_fence_close(inner, fence) {
                        end += 1;
                        break;
                    }
                    code_lines.push(raw_line(inner.strip_suffix('\r').unwrap_or(inner)));
                    end += 1;
                }
                if !code_lines.is_empty() {
                    blocks.push(Block {
                        lines: code_lines,
                        ..block(BlockKind::Code)
                    });
                }
                at = end;
                continue;
            }
        }
        let code = inline_code && !in_code;
        let links = autolink && !in_code;
        if is_table(line) && is_table_rule(lines.get(at + 1).copied().map_or("", |(l, _)| l)) {
            let mut rows = vec![];
            let mut end = at + 2;
            while let Some((row, _)) = lines.get(end).copied().filter(|(l, _)| is_table(l)) {
                rows.push(TableRow {
                    cells: cells_of(row).iter().map(|c| line_of_with(c, code, links)).collect(),
                });
                end += 1;
            }
            let head = cells_of(line);
            let plain: Vec<Vec<String>> = rows.iter().map(|r| r.cells.iter().map(line_text).collect()).collect();
            blocks.push(Block {
                widths: column_percents(&head, &plain),
                head,
                rows,
                ..block(BlockKind::Table)
            });
            at = end;
            continue;
        }
        at += 1;
        if let Some((hashes, text)) = heading(line) {
            blocks.push(Block {
                level: if hashes < MINOR_HEADING_FROM { 1 } else { 2 },
                lines: vec![line_of_with(text, code, links)],
                ..block(BlockKind::Heading)
            });
            continue;
        }
        if let Some(text) = sub(line) {
            blocks.push(match line_link(text) {
                Some((label, route, tail)) => Block {
                    route: route.into(),
                    lines: vec![line_of_with(&format!("{label}{tail}"), code, links)],
                    ..block(BlockKind::Sub)
                },
                None => Block {
                    lines: vec![line_of_with(text, code, links)],
                    ..block(BlockKind::Sub)
                },
            });
            continue;
        }
        if let Some((label, route, tail)) = line_link(js_trim(line)) {
            blocks.push(Block {
                route: route.into(),
                lines: vec![line_of_with(label, code, links), line_of_with(tail.trim_end_matches(is_js_space), code, links)],
                ..block(BlockKind::Link)
            });
            continue;
        }
        let item = list_kind(line);
        let last = blocks.last_mut();
        let depth = line_depth(line);
        let item_line = |text| Line {
            depth,
            ..line_of_with(text, code, links)
        };
        match (item, last) {
            (Some((kind, text, _)), Some(last)) if last.kind == kind && (kind != BlockKind::Ordered || last.lines.last().is_some_and(|l| l.depth == depth)) => {
                last.lines.push(item_line(text))
            }
            (Some((kind, text, level)), _) => blocks.push(Block {
                level,
                lines: vec![item_line(text)],
                ..block(kind)
            }),
            (None, _) if js_trim(line).is_empty() => {}
            (None, Some(last)) if last.kind == BlockKind::Paragraph => last.lines.push(line_of_with(js_trim(line), code, links)),
            (None, _) => blocks.push(Block {
                lines: vec![line_of_with(js_trim(line), code, links)],
                ..block(BlockKind::Paragraph)
            }),
        }
    }
    blocks
}

pub fn split_bot_text(text: &str) -> Vec<Block> {
    split_text(text, true, true, true)
}

pub fn split_user_text(text: &str) -> Vec<Block> {
    split_text(text, false, false, false)
}

pub fn inline_lines(text: &str) -> Vec<Line> {
    mark_code_lines(text)
        .into_iter()
        .map(|(line, in_code)| line_of_with(line, !in_code, false))
        .collect()
}

pub fn line_text(line: &Line) -> String {
    line.parts.iter().map(|p| p.text.as_str()).collect()
}

pub fn plain_of(blocks: &[Block]) -> String {
    blocks
        .iter()
        .flat_map(|b| {
            b.head
                .iter()
                .cloned()
                .chain(b.lines.iter().map(line_text))
                .chain(b.rows.iter().flat_map(|r| r.cells.iter().map(line_text)))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn keep_line_words(line: &Line) -> Line {
    let texts: Vec<&str> = line.parts.iter().map(|p| p.text.as_str()).collect();
    let kept = keep_parts_whole(&texts);
    Line {
        parts: line.parts.iter().zip(kept).map(|(p, text)| Part { text, ..p.clone() }).collect(),
        depth: line.depth,
    }
}

pub fn keep_block_words(block: &Block) -> Block {
    if block.kind == BlockKind::Code {
        return block.clone();
    }
    Block {
        lines: block.lines.iter().map(keep_line_words).collect(),
        head: block.head.iter().map(|h| keep_hangul_words(h)).collect(),
        rows: block
            .rows
            .iter()
            .map(|r| TableRow {
                cells: r.cells.iter().map(keep_line_words).collect(),
            })
            .collect(),
        ..block.clone()
    }
}

pub fn plain_line(text: &str) -> Line {
    keep_line_words(&raw_line(text))
}

#[cfg(test)]
mod tests;
