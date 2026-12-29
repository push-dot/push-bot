use super::fold::{folded, push, Ch};
use super::{numbers, Kind};

const BREAKS: &str = "/?=&#;";
const ENDS: &str = "\"'<>()[]{}|`,";

pub fn end_of(text: &str, at: usize) -> Option<usize> {
    let rest = &text[at..];
    if !rest.starts_with("https://") && !rest.starts_with("http://") {
        return None;
    }
    let ends = |c: char| c.is_whitespace() || folded(c).is_some_and(|c| ENDS.contains(c));
    Some(at + rest.find(ends).unwrap_or(rest.len()))
}

fn ssn_name(name: &str) -> bool {
    name.split(['_', '-']).any(|part| part == "ssn") || name.contains("socialsecurity") || name.contains("social_security") || name.contains("social-security")
}

fn named(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    if ssn_name(&name) {
        return Some("ssn ");
    }
    [
        ("rrn", "rrn "),
        ("resident", "resident "),
        ("card", "card "),
        ("passport", "passport "),
        ("account", "account "),
        ("license", "driver "),
        ("licence", "driver "),
        ("cvc", "cvc "),
    ]
    .into_iter()
    .find(|(key, _)| name.contains(key))
    .map(|(_, word)| word)
}

fn decoded(segment: &str, from: usize) -> Vec<Ch> {
    let bytes = segment.as_bytes();
    let escape = |at: usize| {
        let hex = segment.get(at + 1..at + 3)?;
        (bytes[at] == b'%').then(|| u8::from_str_radix(hex, 16).ok())?
    };
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if let Some(first) = escape(at) {
            let size = match first {
                0xF0.. => 4,
                0xE0.. => 3,
                0xC0.. => 2,
                _ => 1,
            };
            let raw: Vec<u8> = (0..size).map_while(|i| escape(at + i * 3)).collect();
            if let Some(c) = std::str::from_utf8(&raw).ok().and_then(|s| s.chars().next()) {
                push(&mut out, c, from + at, size * 3, size * 3);
                at += size * 3;
                continue;
            }
        }
        let c = segment[at..].chars().next().unwrap_or(char::REPLACEMENT_CHARACTER);
        push(&mut out, c, from + at, c.len_utf8(), 1);
        at += c.len_utf8();
    }
    out
}

fn signed(chars: &[Ch]) -> bool {
    chars.len() == 14 && chars.iter().enumerate().all(|(i, ch)| if i == 6 { ch.c == '-' } else { ch.c.is_ascii_digit() })
}

pub fn scan(url: &str, from: usize, now_ms: f64, out: &mut Vec<(usize, usize, usize)>, found: &mut Vec<Kind>) {
    let mut start = url.find("://").map_or(0, |at| at + 3);
    let mut name: Option<&str> = None;
    while start <= url.len() {
        let end = url[start..].find(|c| BREAKS.contains(c)).map_or(url.len(), |at| start + at);
        let segment = &url[start..end];
        let word = name.and_then(named);
        let mut chars: Vec<Ch> = word
            .unwrap_or_default()
            .chars()
            .map(|c| Ch {
                c,
                raw: c,
                at: 0,
                len: 0,
                stars: 0,
            })
            .collect();
        chars.extend(decoded(segment, from + start));
        let value = &chars[word.map_or(0, str::len)..];
        if word.is_some() || signed(value) {
            let mut hide = vec![false; chars.len()];
            let mut kinds = Vec::new();
            numbers::scan(&chars, now_ms, &mut hide, &mut kinds);
            out.extend(chars.iter().zip(&hide).filter(|(_, hidden)| **hidden).map(|(ch, _)| (ch.at, ch.len, ch.stars)));
            found.append(&mut kinds);
        }
        name = url[end..].starts_with('=').then_some(segment);
        start = end + 1;
    }
}
