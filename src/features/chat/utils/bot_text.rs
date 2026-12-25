use super::table_columns::column_percents;
use crate::shared::utils::text::{is_js_space, js_trim};
use crate::shared::utils::text::{keep_hangul_words, keep_parts_whole};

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

fn app_path_len(s: &str) -> Option<usize> {
    let rest = s.strip_prefix('/')?;
    if rest.starts_with(['/', '\\']) {
        return None;
    }
    let len = rest.find(|c: char| c == ')' || is_js_space(c)).unwrap_or(rest.len());
    Some(1 + len)
}

fn link_target_len(target: &str) -> Option<usize> {
    if let Some(len) = app_path_len(target) {
        return Some(len);
    }
    let prefix = url_prefix_len(target)?;
    let mut end = 0;
    for (at, c) in target.char_indices() {
        if is_url_stop(c) {
            break;
        }
        end = at + c.len_utf8();
    }
    (end > prefix).then_some(end)
}

fn link_at(s: &str) -> Option<(&str, &str, usize)> {
    let rest = s.strip_prefix('[')?;
    let close = rest.find(']')?;
    if close == 0 {
        return None;
    }
    let label = &rest[..close];
    let target = rest[close + 1..].strip_prefix('(')?;
    let target_len = link_target_len(target)?;
    if !target[target_len..].starts_with(')') {
        return None;
    }
    let end = 1 + close + 1 + 1 + target_len + 1;
    Some((label, &target[..target_len], end))
}

fn backtick_run(s: &str) -> usize {
    s.chars().take_while(|&c| c == '`').count()
}

fn code_at(s: &str) -> Option<(String, usize)> {
    let open = backtick_run(s);
    if open == 0 {
        return None;
    }
    let after = &s[open..];
    let mut at = 0;
    while at < after.len() {
        let rest = &after[at..];
        let run = backtick_run(rest);
        if run == open {
            return Some((after[..at].into(), open + at + run));
        }
        at += if run > 0 { run } else { rest.chars().next().map_or(1, char::len_utf8) };
    }
    None
}

fn url_prefix_len(s: &str) -> Option<usize> {
    if s.starts_with("https://") {
        Some("https://".len())
    } else if s.starts_with("http://") {
        Some("http://".len())
    } else {
        None
    }
}

fn is_url_stop(c: char) -> bool {
    !c.is_ascii() || is_js_space(c) || matches!(c, '`' | '"' | '<' | '>' | ')' | ']' | '}')
}

fn is_url_trailing(c: char) -> bool {
    matches!(
        c,
        '.' | ','
            | ';'
            | ':'
            | '!'
            | '?'
            | ')'
            | ']'
            | '}'
            | '>'
            | '\''
            | '"'
            | '`'
            | '。'
            | '、'
            | '，'
            | '．'
            | '：'
            | '；'
            | '！'
            | '？'
            | '」'
            | '』'
            | '〉'
            | '》'
            | '】'
            | '）'
            | '］'
            | '｝'
            | '”'
            | '’'
            | '…'
    )
}

fn url_at(s: &str) -> Option<(String, usize)> {
    let prefix = url_prefix_len(s)?;
    let mut end = 0;
    for (at, c) in s.char_indices() {
        if is_url_stop(c) {
            break;
        }
        end = at + c.len_utf8();
    }
    let url = s[..end].trim_end_matches(is_url_trailing);
    (url.len() > prefix).then(|| (url.into(), url.len()))
}

fn line_link(line: &str) -> Option<(&str, &str, &str)> {
    let (label, route, end) = link_at(line)?;
    if !route.starts_with('/') {
        return None;
    }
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

fn italic_at(text: &str, at: usize) -> Option<usize> {
    let inner = text[at..].strip_prefix('*')?;
    let before = text[..at].chars().next_back();
    if before.is_some_and(|c| c == '*' || c.is_ascii_alphanumeric()) || inner.starts_with(|c: char| c == '*' || is_js_space(c)) {
        return None;
    }
    let close = inner.find('*')?;
    let span = &inner[..close];
    let closes = !span.is_empty()
        && dotted(span)
        && !span.ends_with(is_js_space)
        && !inner[close + 1..].starts_with('*')
        && !["`", "](", "://"].iter().any(|mark| span.contains(mark));
    closes.then_some(close + 2)
}

pub fn line_depth(line: &str) -> u8 {
    let columns: usize = line
        .chars()
        .map_while(|c| match c {
            ' ' => Some(1),
            '\t' => Some(2),
            _ => None,
        })
        .sum();
    (columns / 2).min(3) as u8
}

fn bold_italic_at(s: &str) -> Option<usize> {
    let inner = s.strip_prefix("***")?;
    let close = inner.find("***")?;
    let span = &inner[..close];
    let closes = !span.is_empty() && !span.starts_with(is_js_space) && !span.ends_with(is_js_space) && !span.contains(['*', '\n']);
    closes.then_some(close + 6)
}

fn plain_part(text: &str) -> Part {
    Part {
        text: text.into(),
        bold: false,
        italic: false,
        route: String::new(),
        mark: 0,
        code: false,
    }
}

fn part_at(s: &str, inline_code: bool, autolink: bool) -> Option<(usize, Part)> {
    if inline_code {
        if let Some((text, end)) = code_at(s) {
            return Some((
                end,
                Part {
                    text,
                    bold: false,
                    italic: false,
                    route: String::new(),
                    mark: 0,
                    code: true,
                },
            ));
        }
    }
    if let Some(end) = inline_code.then(|| bold_italic_at(s)).flatten() {
        return Some((
            end,
            Part {
                bold: true,
                italic: true,
                ..plain_part(&s[3..end - 3])
            },
        ));
    }
    if let Some(end) = bold_at(s) {
        return Some((
            end,
            Part {
                text: s[2..end - 2].into(),
                bold: true,
                italic: false,
                route: String::new(),
                mark: 0,
                code: false,
            },
        ));
    }
    if let Some((label, route, end)) = link_at(s) {
        return Some((
            end,
            Part {
                route: route.into(),
                ..plain_part(label)
            },
        ));
    }
    if autolink {
        if let Some((url, end)) = url_at(s) {
            return Some((
                end,
                Part {
                    text: url.clone(),
                    bold: false,
                    italic: false,
                    route: url,
                    mark: 0,
                    code: false,
                },
            ));
        }
    }
    None
}

fn parts_of_with(text: &str, inline_code: bool, autolink: bool) -> Vec<Part> {
    let mut parts = vec![];
    let mut plain_from = 0;
    let mut at = 0;
    while at < text.len() {
        let here = &text[at..];
        let italic = inline_code.then(|| italic_at(text, at)).flatten().map(|end| {
            let part = Part {
                italic: true,
                ..plain_part(&here[1..end - 1])
            };
            (end, part)
        });
        match italic.or_else(|| part_at(here, inline_code, autolink)) {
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

pub fn parts_of(text: &str) -> Vec<Part> {
    parts_of_with(text, true, true)
}

fn line_of_with(text: &str, inline_code: bool, autolink: bool) -> Line {
    Line {
        parts: parts_of_with(text, inline_code, autolink),
        depth: 0,
    }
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
            italic: false,
            route: route.into(),
            mark: 0,
            code: false,
        }
    }

    fn code_part(text: &str) -> Part {
        Part {
            text: text.into(),
            bold: false,
            italic: false,
            route: String::new(),
            mark: 0,
            code: true,
        }
    }

    #[test]
    fn a_single_star_pair_is_italic_and_sums_stay_as_typed() {
        let italic = |text: &str| parts_of(text).iter().filter(|p| p.italic).map(|p| p.text.clone()).collect::<Vec<_>>();
        assert_eq!(italic("*작은 오차*도 *둘*"), ["작은 오차", "둘"]);
        for typed in ["a * b_c", "2 * 3 * 4", "3*4*5", "*열기만", "**굵게**", "`*코드*`", "*줄\n넘김*", "** *x** *"] {
            assert!(italic(typed).is_empty(), "{typed}");
        }
    }

    #[test]
    fn a_posting_link_of_the_server_on_either_job_web_host_opens_as_it_came() {
        for url in [
            "https://personal.push.devcyjoon.tech/postings/p1",
            "https://company.push.devcyjoon.tech/postings/p1",
        ] {
            assert_eq!(parts_of(&format!("[공고]({url})")), [part("공고", false, url)]);
            assert_eq!(parts_of(url), [part(url, false, url)]);
            let blocks = split_bot_text(&format!("> [공고]({url})\n\n| 링크 |\n| --- |\n| [공고]({url}) |"));
            let routes: Vec<&str> = blocks
                .iter()
                .flat_map(|b| b.lines.iter().chain(b.rows.iter().flat_map(|r| r.cells.iter())))
                .flat_map(|line| line.parts.iter())
                .map(|p| p.route.as_str())
                .filter(|route| !route.is_empty())
                .collect();
            assert_eq!(routes, [url, url]);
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
    fn a_list_line_keeps_its_depth_of_two_spaces_or_a_tab_up_to_three() {
        let blocks = split_bot_text("- a\n  - b\n\t- c\n          - d\n• e\n  • f\n1. g\n  1. h\n2. i");
        let depths: Vec<Vec<u8>> = blocks.iter().map(|b| b.lines.iter().map(|l| l.depth).collect()).collect();
        assert_eq!(depths, [vec![0, 1, 1, 3], vec![0, 1], vec![0], vec![1], vec![0]]);
        assert_eq!(
            blocks.iter().filter(|b| b.kind == BlockKind::Ordered).map(|b| b.level).collect::<Vec<_>>(),
            [1, 1, 2]
        );
    }

    #[test]
    fn three_stars_are_bold_and_italic() {
        let parts = parts_of("***둘 다*** 끝");
        assert_eq!((parts[0].text.as_str(), parts[0].bold, parts[0].italic), ("둘 다", true, true));
        assert_eq!(parts[1].text, " 끝");
    }

    #[test]
    fn ordered_blocks_keep_the_number_they_start_with() {
        let blocks = split_bot_text("14. a\ntext\n15. b");
        assert_eq!(
            blocks.iter().map(|b| (b.kind, b.level)).collect::<Vec<_>>(),
            [(BlockKind::Ordered, 14), (BlockKind::Paragraph, 0), (BlockKind::Ordered, 15)]
        );
        let blocks = split_bot_text("1. a\n2. b");
        assert_eq!(blocks.len(), 1);
        assert_eq!((blocks[0].kind, blocks[0].level, blocks[0].lines.len()), (BlockKind::Ordered, 1, 2));
        let blocks = split_bot_text("9. a\n10. b\n11. c");
        assert_eq!(blocks.len(), 1);
        assert_eq!((blocks[0].kind, blocks[0].level, blocks[0].lines.len()), (BlockKind::Ordered, 9, 3));
    }

    #[test]
    fn markdown_marks_read_as_fo_mobile_reads_them() {
        let kinds = |text: &str| split_bot_text(text).iter().map(|b| (b.kind, b.level)).collect::<Vec<_>>();
        assert_eq!(
            kinds("####### 일곱\n### 셋\n1) 하나\n• 점"),
            [
                (BlockKind::Paragraph, 0),
                (BlockKind::Heading, 2),
                (BlockKind::Ordered, 1),
                (BlockKind::Bullets, 0)
            ]
        );
        assert_eq!(parts_of("****"), [part("****", false, "")]);
        assert_eq!(cells_of("| a \\| b | c |"), ["a | b", "c"]);
        assert!(!is_table_rule("| -- |"));
        assert!(is_table_rule(" |:---:| --- | "));
    }

    #[test]
    fn a_bare_url_is_a_link_and_trailing_punctuation_stays_plain() {
        assert_eq!(
            parts_of("이어져요: https://toss.im/career"),
            [part("이어져요: ", false, ""), part("https://toss.im/career", false, "https://toss.im/career")]
        );
        assert_eq!(
            parts_of("https://a.com."),
            [part("https://a.com", false, "https://a.com"), part(".", false, "")]
        );
        assert_eq!(
            parts_of("(https://a.com)"),
            [part("(", false, ""), part("https://a.com", false, "https://a.com"), part(")", false, "")]
        );
    }

    #[test]
    fn an_https_markdown_link_is_one_link_part_and_keeps_the_korean_tail() {
        assert_eq!(
            parts_of("[토스 채용](https://toss.im/career)에서"),
            [part("토스 채용", false, "https://toss.im/career"), part("에서", false, "")]
        );
        assert_eq!(parts_of("[이력서](/documents/d1)"), [part("이력서", false, "/documents/d1")]);
    }

    #[test]
    fn a_bare_url_stops_at_a_closing_bracket_or_the_first_non_ascii_character() {
        assert_eq!(
            parts_of("https://toss.im/career/jobs 에"),
            [
                part("https://toss.im/career/jobs", false, "https://toss.im/career/jobs"),
                part(" 에", false, "")
            ]
        );
        assert_eq!(
            parts_of("https://a.com/x에서"),
            [part("https://a.com/x", false, "https://a.com/x"), part("에서", false, "")]
        );
    }

    #[test]
    fn an_https_link_at_the_start_of_a_line_stays_an_inline_link() {
        let blocks = split_bot_text("[토스 채용](https://toss.im/career)에서");
        assert_eq!(blocks[0].kind, BlockKind::Paragraph);
        assert_eq!(blocks[0].route, "");
        assert_eq!(
            blocks[0].lines[0].parts,
            [part("토스 채용", false, "https://toss.im/career"), part("에서", false, "")]
        );
    }

    #[test]
    fn two_bare_urls_in_one_line_are_two_links() {
        assert_eq!(
            parts_of("https://a.com 그리고 https://b.com"),
            [
                part("https://a.com", false, "https://a.com"),
                part(" 그리고 ", false, ""),
                part("https://b.com", false, "https://b.com"),
            ]
        );
    }

    #[test]
    fn inline_code_keeps_urls_and_markers_literal() {
        assert_eq!(parts_of("`https://a.com`"), [code_part("https://a.com")]);
        assert_eq!(
            parts_of("명령은 `git status` 예요"),
            [part("명령은 ", false, ""), code_part("git status"), part(" 예요", false, "")]
        );
    }

    #[test]
    fn code_fences_and_user_text_do_not_autolink_or_parse_inline_code() {
        for blocks in [split_bot_text("```\nhttps://a.com `ok`\n```"), split_user_text("https://a.com `ok`")] {
            let parts: Vec<&Part> = blocks.iter().flat_map(|b| b.lines.iter()).flat_map(|l| l.parts.iter()).collect();
            assert!(parts.iter().all(|p| p.route.is_empty()));
            assert!(parts.iter().all(|p| !p.code));
        }
    }

    #[test]
    fn a_fenced_code_block_keeps_its_lines_literal_without_the_fences() {
        let blocks = split_bot_text("```text\n# 제목\n- 항목\n\n  들여쓰기 **굵게** [링크](/x)\n```");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].kind, BlockKind::Code);
        let lines: Vec<String> = blocks[0].lines.iter().map(line_text).collect();
        assert_eq!(lines, ["# 제목", "- 항목", "", "  들여쓰기 **굵게** [링크](/x)"]);
        assert!(blocks[0]
            .lines
            .iter()
            .all(|line| line.parts.iter().all(|p| !p.bold && p.route.is_empty() && !p.code)));
    }

    #[test]
    fn an_unclosed_fence_is_code_to_the_end_and_an_empty_one_draws_nothing() {
        let blocks = split_bot_text("앞\n```sh\ncargo test");
        let kinds: Vec<BlockKind> = blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Code]);
        assert_eq!(line_text(&blocks[1].lines[0]), "cargo test");
        assert!(split_bot_text("```sh\n```").is_empty());
    }

    #[test]
    fn prose_before_and_after_a_fence_stays_outside_the_code_block() {
        let blocks = split_bot_text("본문\n```text\n코드\n```\n뒤");
        let kinds: Vec<BlockKind> = blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Code, BlockKind::Paragraph]);
        assert_eq!(line_text(&blocks[0].lines[0]), "본문");
        assert_eq!(line_text(&blocks[1].lines[0]), "코드");
        assert_eq!(line_text(&blocks[2].lines[0]), "뒤");
    }

    #[test]
    fn an_indented_fence_opens_a_block_but_a_fence_after_text_stays_plain() {
        let indented = split_bot_text("  ```text\n  code\n  ```");
        assert_eq!(indented[0].kind, BlockKind::Code);
        assert_eq!(line_text(&indented[0].lines[0]), "  code");
        let joined = split_bot_text("앞 ```text\ncode\n```");
        assert!(joined.iter().all(|b| b.kind != BlockKind::Code));
    }

    #[test]
    fn user_text_keeps_its_fences_as_plain_lines() {
        let blocks = split_user_text("```\ncode\n```");
        assert!(blocks.iter().all(|b| b.kind != BlockKind::Code));
        let lines: Vec<String> = blocks.iter().flat_map(|b| b.lines.iter().map(line_text)).collect();
        assert_eq!(lines, ["```", "code", "```"]);
    }

    #[test]
    fn keep_block_words_leaves_a_code_block_byte_identical() {
        let block = &split_bot_text("```\n한국어 단어\n```")[0];
        assert_eq!(line_text(&keep_block_words(block).lines[0]), "한국어 단어");
    }

    #[test]
    fn a_publish_summary_parses_inline_code_but_not_bare_urls() {
        assert_eq!(
            inline_lines("`qa.txt` 그리고 https://a.com")[0].parts,
            [code_part("qa.txt"), part(" 그리고 https://a.com", false, "")]
        );
    }
}
