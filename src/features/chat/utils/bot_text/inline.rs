use super::{dotted, is_line_end, Line, Part};
use crate::shared::utils::text::is_js_space;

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

pub(super) fn line_link(line: &str) -> Option<(&str, &str, &str)> {
    let (label, route, end) = link_at(line)?;
    if !route.starts_with('/') {
        return None;
    }
    let tail = &line[end..];
    dotted(tail).then_some((label, route, tail))
}

const MASK_RUN: &str = "****";

fn mask_rest(text: &str, at: usize) -> Option<usize> {
    let here = &text[at..];
    if !here.starts_with('*') {
        return None;
    }
    let from = text[..at]
        .rfind(is_js_space)
        .map_or(0, |space| space + text[space..].chars().next().map_or(1, char::len_utf8));
    let end = here.find(is_js_space).unwrap_or(here.len());
    text[from..at + end].contains(MASK_RUN).then_some(end)
}

pub fn without_bold_marks(text: &str) -> String {
    text.split_inclusive(is_js_space)
        .map(|word| if word.contains(MASK_RUN) { word.into() } else { word.replace("**", "") })
        .collect()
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

pub(super) fn plain_part(text: &str) -> Part {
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
        if let Some(end) = mask_rest(text, at) {
            at += end;
            continue;
        }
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

pub(super) fn line_of_with(text: &str, inline_code: bool, autolink: bool) -> Line {
    Line {
        parts: parts_of_with(text, inline_code, autolink),
        depth: 0,
    }
}
