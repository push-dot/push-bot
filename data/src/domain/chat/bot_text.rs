use super::table_columns::column_percents;
use crate::domain::text::{keep_hangul_words, keep_parts_whole};

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub text: String,
    pub bold: bool,
    pub route: String,
    pub mark: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub parts: Vec<Part>,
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

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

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

fn ordered_item(line: &str) -> Option<&str> {
    after_marker(line, |r| {
        let digits = r.len() - r.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        (digits > 0 && r[digits..].starts_with(['.', ')'])).then_some(digits + 1)
    })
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

fn app_path_len(s: &str) -> Option<usize> {
    let rest = s.strip_prefix('/')?;
    if rest.starts_with(['/', '\\']) {
        return None;
    }
    let len = rest.find(|c: char| c == ')' || is_js_space(c)).unwrap_or(rest.len());
    Some(1 + len)
}

fn link_at(s: &str) -> Option<(&str, &str, usize)> {
    let rest = s.strip_prefix('[')?;
    let close = rest.find(']')?;
    if close == 0 {
        return None;
    }
    let label = &rest[..close];
    let target = rest[close + 1..].strip_prefix('(')?;
    let path_len = app_path_len(target)?;
    if !target[path_len..].starts_with(')') {
        return None;
    }
    let end = 1 + close + 1 + 1 + path_len + 1;
    Some((label, &target[..path_len], end))
}

fn line_link(line: &str) -> Option<(&str, &str, &str)> {
    let (label, route, end) = link_at(line)?;
    let tail = &line[end..];
    dotted(tail).then_some((label, route, tail))
}

fn bold_at(s: &str) -> Option<usize> {
    let rest = s.strip_prefix("**")?;
    let mut chars = rest.char_indices();
    let (_, first) = chars.next()?;
    if is_line_end(first) {
        return None;
    }
    for (at, c) in chars {
        if rest[at..].starts_with("**") {
            return Some(2 + at + 2);
        }
        if is_line_end(c) {
            return None;
        }
    }
    None
}

fn plain_part(text: &str) -> Part {
    Part {
        text: text.into(),
        bold: false,
        route: String::new(),
        mark: 0,
    }
}

pub fn parts_of(text: &str) -> Vec<Part> {
    let mut parts = vec![];
    let mut plain_from = 0;
    let mut at = 0;
    while at < text.len() {
        let here = &text[at..];
        let found = match bold_at(here) {
            Some(end) => Some((
                end,
                Part {
                    text: here[2..end - 2].into(),
                    bold: true,
                    route: String::new(),
                    mark: 0,
                },
            )),
            None => link_at(here).map(|(label, route, end)| {
                (
                    end,
                    Part {
                        route: route.into(),
                        ..plain_part(label)
                    },
                )
            }),
        };
        match found {
            Some((end, part)) => {
                parts.push(plain_part(&text[plain_from..at]));
                parts.push(part);
                at += end;
                plain_from = at;
            }
            None => at += here.chars().next().map_or(1, char::len_utf8),
        }
    }
    parts.push(plain_part(&text[plain_from..]));
    parts.retain(|p| !p.text.is_empty());
    parts
}

fn line_of(text: &str) -> Line {
    Line { parts: parts_of(text) }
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

fn list_kind(line: &str) -> Option<(BlockKind, &str)> {
    if let Some(text) = ordered_item(line) {
        return Some((BlockKind::Ordered, text));
    }
    if let Some(text) = bullet_item(line) {
        return Some((BlockKind::Bullets, text));
    }
    list_item(line).map(|text| (BlockKind::List, text))
}

pub fn split_bot_text(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = vec![];
    let lines: Vec<&str> = text.split('\n').collect();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if is_table(line) && is_table_rule(lines.get(at + 1).copied().unwrap_or_default()) {
            let mut rows = vec![];
            let mut end = at + 2;
            while lines.get(end).is_some_and(|l| is_table(l)) {
                rows.push(TableRow {
                    cells: cells_of(lines[end]).iter().map(|c| line_of(c)).collect(),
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
                lines: vec![line_of(text)],
                ..block(BlockKind::Heading)
            });
            continue;
        }
        if let Some(text) = sub(line) {
            blocks.push(match line_link(text) {
                Some((label, route, tail)) => Block {
                    route: route.into(),
                    lines: vec![line_of(&format!("{label}{tail}"))],
                    ..block(BlockKind::Sub)
                },
                None => Block {
                    lines: vec![line_of(text)],
                    ..block(BlockKind::Sub)
                },
            });
            continue;
        }
        if let Some((label, route, tail)) = line_link(js_trim(line)) {
            blocks.push(Block {
                route: route.into(),
                lines: vec![line_of(label), line_of(tail.trim_end_matches(is_js_space))],
                ..block(BlockKind::Link)
            });
            continue;
        }
        let item = list_kind(line);
        let last = blocks.last_mut();
        match (item, last) {
            (Some((kind, text)), Some(last)) if last.kind == kind => last.lines.push(line_of(text)),
            (Some((kind, text)), _) => blocks.push(Block {
                lines: vec![line_of(text)],
                ..block(kind)
            }),
            (None, _) if js_trim(line).is_empty() => {}
            (None, Some(last)) if last.kind == BlockKind::Paragraph => last.lines.push(line_of(js_trim(line))),
            (None, _) => blocks.push(Block {
                lines: vec![line_of(js_trim(line))],
                ..block(BlockKind::Paragraph)
            }),
        }
    }
    blocks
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
    }
}

pub fn keep_block_words(block: &Block) -> Block {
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
    keep_line_words(&Line { parts: vec![plain_part(text)] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn routes(text: &str) -> Vec<String> {
        split_bot_text(text)
            .into_iter()
            .flat_map(|b| std::iter::once(b.route).chain(b.lines.into_iter().flat_map(|l| l.parts.into_iter().map(|p| p.route))))
            .filter(|r| !r.is_empty())
            .collect()
    }

    fn part(text: &str, bold: bool, route: &str) -> Part {
        Part {
            text: text.into(),
            bold,
            route: route.into(),
            mark: 0,
        }
    }

    #[test]
    fn an_app_path_in_a_reply_is_a_link_inline_and_on_its_own_line() {
        assert_eq!(
            parts_of("[공고](/postings/p1) 보기"),
            [part("공고", false, "/postings/p1"), part(" 보기", false, "")]
        );
        assert_eq!(routes("[지원함](/applications) 열기\n> [자료함](/materials)"), ["/applications", "/materials"]);
    }

    #[test]
    fn a_protocol_relative_or_backslash_path_is_another_site_so_it_stays_plain_text() {
        for to in ["//evil.com/x", "/\\evil.com/x"] {
            assert!(routes(&format!("[로그인]({to})\n> [로그인]({to})\n본문 [로그인]({to}) 끝")).is_empty());
            let joined: String = parts_of(&format!("[로그인]({to})")).iter().map(|p| p.text.as_str()).collect();
            assert_eq!(joined, format!("[로그인]({to})"));
        }
    }

    #[test]
    fn a_reply_splits_into_headings_lists_links_and_a_table_with_inline_bold_and_app_links() {
        let blocks = split_bot_text(
            &[
                "## 요약",
                "**토스** 공고를 봤어요.",
                "- 필수 3개",
                "- 우대 [공고](/postings/p1)",
                "",
                "| 항목 | 내 이력 |",
                "| --- | --- |",
                "| 경력 | **5년** |",
                "> 출처 메모",
            ]
            .join("\n"),
        );
        let kinds: Vec<BlockKind> = blocks.iter().map(|b| b.kind).collect();
        use BlockKind::*;
        assert_eq!(kinds, [Heading, Paragraph, List, Table, Sub]);
        assert_eq!(blocks[1].lines[0].parts, [part("토스", true, ""), part(" 공고를 봤어요.", false, "")]);
        assert_eq!(blocks[2].lines[1].parts.last(), Some(&part("공고", false, "/postings/p1")));
        assert_eq!(blocks[3].head, ["항목", "내 이력"]);
        assert_eq!(blocks[3].rows[0].cells[0].parts, [part("경력", false, "")]);
        assert_eq!(blocks[3].rows[0].cells[1].parts, [part("5년", true, "")]);
        assert_eq!(
            plain_of(&split_bot_text(
                "**굵게** 그리고 [링크](/x)\n\n| 항목 | 값 |\n| --- | --- |\n| 경력 | **5년** |"
            )),
            "굵게 그리고 링크 항목 값 경력 5년"
        );
    }

    #[test]
    fn a_lone_app_link_line_keeps_its_tail() {
        let block = &split_bot_text("[자료 보기](/materials/file/f1) 에서 확인")[0];
        assert_eq!((block.kind, block.route.as_str()), (BlockKind::Link, "/materials/file/f1"));
        assert_eq!(line_text(&block.lines[1]), " 에서 확인");
    }

    #[test]
    fn markdown_marks_read_as_fo_mobile_reads_them() {
        let kinds = |text: &str| split_bot_text(text).iter().map(|b| (b.kind, b.level)).collect::<Vec<_>>();
        assert_eq!(
            kinds("####### 일곱\n### 셋\n1) 하나\n• 점"),
            [
                (BlockKind::Paragraph, 0),
                (BlockKind::Heading, 2),
                (BlockKind::Ordered, 0),
                (BlockKind::Bullets, 0)
            ]
        );
        assert_eq!(parts_of("****"), [part("****", false, "")]);
        assert_eq!(cells_of("| a \\| b | c |"), ["a | b", "c"]);
        assert!(!is_table_rule("| -- |"));
        assert!(is_table_rule(" |:---:| --- | "));
    }
}
