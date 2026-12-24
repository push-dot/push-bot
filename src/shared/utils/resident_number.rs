use super::constants::DAY_MS;
use super::text::is_js_space;
use super::time::Zone;

const CONTEXT_UNITS: usize = 12;
const OTHER_NUMBER: [&str; 18] = [
    "주문",
    "계좌",
    "카드",
    "송장",
    "등기",
    "법인",
    "전화",
    "바코드",
    "상품",
    "order",
    "account",
    "card",
    "tracking",
    "invoice",
    "tel",
    "phone",
    "barcode",
    "isbn",
];
const RESIDENT: [&str; 4] = ["주민", "외국인", "resident", "rrn"];
const COMPANY_KINDS: [&str; 8] = ["11", "12", "13", "14", "15", "21", "22", "31"];
const DASHES: [char; 4] = ['-', '\u{2010}', '\u{2011}', '\u{2013}'];
const GAP_SPACES: [char; 3] = [' ', '\t', '\u{00A0}'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Masked {
    pub text: String,
    pub found: bool,
}

struct Number {
    end: usize,
    yy: u32,
    mm: u32,
    dd: u32,
    seventh: char,
    has_gap: bool,
}

pub fn mask_resident_numbers(text: &str, now_ms: f64) -> Masked {
    let now_year = Zone::new(0).at(now_ms).year;
    let mut out = String::with_capacity(text.len());
    let mut found = false;
    let mut at = 0;
    while at < text.len() {
        if let Some(end) = url_end(text, at) {
            out.push_str(&text[at..end]);
            at = end;
            continue;
        }
        if let Some(number) = number_at(text, at) {
            let matched = &text[at..number.end];
            if masks(text, at, matched, &number, now_ms, now_year) {
                out.push_str(&matched[..matched.len() - 6]);
                out.push_str("******");
                found = true;
            } else {
                out.push_str(matched);
            }
            at = number.end;
            continue;
        }
        let ch = text[at..].chars().next().unwrap_or('\u{FFFD}');
        out.push(ch);
        at += ch.len_utf8();
    }
    Masked { text: out, found }
}

fn url_end(text: &str, at: usize) -> Option<usize> {
    let rest = text.get(at..)?;
    let prefix = if rest.starts_with("https://") {
        8
    } else if rest.starts_with("http://") {
        7
    } else {
        return None;
    };
    let mut end = None;
    for (offset, ch) in rest[prefix..].char_indices() {
        if is_js_space(ch) {
            break;
        }
        end = Some(at + prefix + offset + ch.len_utf8());
    }
    end
}

fn number_at(text: &str, at: usize) -> Option<Number> {
    let bytes = text.as_bytes();
    let first = text.get(at..)?.chars().next()?;
    if !first.is_ascii_digit() {
        return None;
    }
    let mut back = text[..at].chars().rev();
    if let Some(previous) = back.next() {
        if previous.is_ascii_digit() {
            return None;
        }
        if matches!(previous, '-' | '.') && back.next().is_some_and(|ch| ch.is_ascii_digit()) {
            return None;
        }
    }
    let head = bytes.get(at..at + 6)?;
    if head.iter().any(|byte| !byte.is_ascii_digit()) {
        return None;
    }
    let digit = |offset: usize| u32::from(bytes[at + offset] - b'0');
    let yy = digit(0) * 10 + digit(1);
    let mm = digit(2) * 10 + digit(3);
    let dd = digit(4) * 10 + digit(5);
    let mut cursor = at + 6;
    let mut has_gap = false;
    let mut probe = cursor;
    if let Some(space) = gap_space(text, probe) {
        probe += space.len_utf8();
    }
    let dash = text.get(probe..)?.chars().next().filter(|ch| DASHES.contains(ch));
    if let Some(dash) = dash {
        probe += dash.len_utf8();
        if let Some(space) = gap_space(text, probe) {
            probe += space.len_utf8();
        }
        cursor = probe;
        has_gap = true;
    } else if let Some(space) = gap_space(text, cursor) {
        cursor += space.len_utf8();
        has_gap = true;
    }
    let seventh = text.get(cursor..)?.chars().next()?;
    if !matches!(seventh, '1'..='8') {
        return None;
    }
    cursor += seventh.len_utf8();
    let tail = bytes.get(cursor..cursor + 6)?;
    if tail.iter().any(|byte| !byte.is_ascii_digit()) {
        return None;
    }
    let end = cursor + 6;
    if let Some(next) = text[end..].chars().next() {
        if next.is_ascii_digit() {
            return None;
        }
        if next == '-' && text[end + 1..].chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
            return None;
        }
    }
    Some(Number {
        end,
        yy,
        mm,
        dd,
        seventh,
        has_gap,
    })
}

fn gap_space(text: &str, at: usize) -> Option<char> {
    text.get(at..)?.chars().next().filter(|ch| GAP_SPACES.contains(ch))
}

fn masks(text: &str, at: usize, matched: &str, number: &Number, now_ms: f64, now_year: i64) -> bool {
    if !is_birthday(number, now_ms, now_year) {
        return false;
    }
    let before = before_context(text, at);
    let digits: String = matched.chars().filter(|ch| ch.is_ascii_digit()).collect();
    let other = mentions(&before, &OTHER_NUMBER) || is_company(&digits);
    if other && !mentions(&before, &RESIDENT) {
        return false;
    }
    if !number.has_gap {
        let after = &text[at + matched.len()..];
        let letter_before = before.chars().last().is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_');
        let letter_after = after.chars().next().is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_');
        if letter_before || letter_after || is_timestamp(matched, now_ms) {
            return false;
        }
    }
    true
}

fn is_birthday(number: &Number, now_ms: f64, now_year: i64) -> bool {
    let year = if "1256".contains(number.seventh) { 1900 } else { 2000 } + i64::from(number.yy);
    let day = Zone::new(0).date(year, number.mm, number.dd);
    day.year == year && day.month == number.mm && day.day == number.dd && day.ms <= now_ms && year >= now_year - 100
}

fn before_context(text: &str, at: usize) -> String {
    let units: Vec<u16> = text[..at].encode_utf16().collect();
    let start = units.len().saturating_sub(CONTEXT_UNITS);
    String::from_utf16_lossy(&units[start..])
}

fn mentions(before: &str, words: &[&str]) -> bool {
    let lower = before.to_lowercase();
    words.iter().any(|word| lower.contains(word))
}

fn is_company(digits: &str) -> bool {
    if digits.len() != 13 || !(digits >= "11" && digits < "29") {
        return false;
    }
    if !COMPANY_KINDS.contains(&&digits[4..6]) {
        return false;
    }
    let bytes = digits.as_bytes();
    let total: u32 = bytes[..12]
        .iter()
        .enumerate()
        .map(|(index, digit)| u32::from(digit - b'0') * (1 + index as u32 % 2))
        .sum();
    (total + u32::from(bytes[12] - b'0')) % 10 == 0
}

fn is_timestamp(matched: &str, now_ms: f64) -> bool {
    matched.parse::<f64>().is_ok_and(|value| (value - now_ms).abs() < 400.0 * DAY_MS)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextPiece {
    pub index: usize,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn same_line(a: &TextPiece, b: &TextPiece) -> bool {
    let middle = a.y + a.height / 2.0;
    let other = b.y + b.height / 2.0;
    (middle - other).abs() <= 0.5 * a.height.max(b.height)
}

fn has_digit(piece: &TextPiece) -> bool {
    piece.text.chars().any(|ch| ch.is_ascii_digit())
}

fn is_separator(piece: &TextPiece) -> bool {
    let text = piece.text.trim();
    !text.is_empty()
        && text
            .chars()
            .all(|ch| matches!(ch, '-' | '.' | '\u{2010}' | '\u{2011}' | '\u{2013}' | ' ' | '\t' | '\u{00A0}'))
}

pub fn pieces_with_numbers(pieces: &[TextPiece], now_ms: f64) -> Vec<usize> {
    let mut lines: Vec<Vec<&TextPiece>> = Vec::new();
    for piece in pieces {
        if let Some(line) = lines.iter_mut().find(|line| line.iter().any(|other| same_line(other, piece))) {
            line.push(piece);
        } else {
            lines.push(vec![piece]);
        }
    }
    lines.sort_by(|a, b| b[0].y.partial_cmp(&a[0].y).unwrap_or(std::cmp::Ordering::Equal));
    let mut found = Vec::new();
    for line in &mut lines {
        line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        for start in 0..line.len() {
            for len in 1..=3 {
                let Some(window) = line.get(start..start + len) else {
                    continue;
                };
                let joined = window
                    .iter()
                    .map(|piece| piece.text.trim())
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !mask_resident_numbers(&joined, now_ms).found {
                    continue;
                }
                for piece in window {
                    if (has_digit(piece) || is_separator(piece)) && !found.contains(&piece.index) {
                        found.push(piece.index);
                    }
                }
            }
        }
    }
    found.sort_unstable();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str = include_str!("../fixtures/resident-number-vectors.json");

    fn now_ms() -> f64 {
        let vectors: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let today = vectors["today"].as_str().unwrap();
        let mut parts = today.split('-');
        let year = parts.next().unwrap().parse().unwrap();
        let month = parts.next().unwrap().parse().unwrap();
        let day = parts.next().unwrap().parse().unwrap();
        Zone::new(0).date(year, month, day).ms
    }

    #[test]
    fn masks_every_shared_vector() {
        let vectors: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let now = now_ms();
        for case in vectors["masked"].as_array().unwrap() {
            let input = case[0].as_str().unwrap();
            let expected = case[1].as_str().unwrap();
            let masked = mask_resident_numbers(input, now);
            assert_eq!(masked.text, expected, "{input}");
            assert!(masked.found, "{input}");
        }
    }

    #[test]
    fn keeps_every_shared_vector() {
        let vectors: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let now = now_ms();
        for case in vectors["kept"].as_array().unwrap() {
            let input = case.as_str().unwrap();
            let masked = mask_resident_numbers(input, now);
            assert_eq!(masked.text, input, "{input}");
            assert!(!masked.found, "{input}");
        }
    }

    #[test]
    fn a_number_from_two_neighbouring_pieces_on_one_line_is_masked() {
        let now = now_ms();
        for (input, expected) in [
            ("900101-1234567", "900101-1******"),
            ("900101- 1234567", "900101- 1******"),
            ("900101 - 1234567", "900101 - 1******"),
        ] {
            let masked = mask_resident_numbers(input, now);
            assert_eq!(masked.text, expected, "{input}");
            assert!(masked.found, "{input}");
        }
    }

    #[test]
    fn impossible_birthdays_are_kept_without_a_panic() {
        let now = now_ms();
        for input in ["000000-1234567", "900001-1234567", "901332-1234567", "990229-1234567"] {
            let masked = mask_resident_numbers(input, now);
            assert_eq!(masked.text, input, "{input}");
            assert!(!masked.found, "{input}");
        }
    }

    #[test]
    fn a_number_at_the_end_and_after_an_emoji_is_masked_without_a_panic() {
        let now = now_ms();
        for (input, expected) in [("주민번호 900101-1234567", "주민번호 900101-1******"), ("😀900101-1234567", "😀900101-1******")] {
            let masked = mask_resident_numbers(input, now);
            assert_eq!(masked.text, expected, "{input}");
            assert!(masked.found, "{input}");
        }
    }

    fn piece(index: usize, text: &str, x: f64, y: f64) -> TextPiece {
        TextPiece {
            index,
            text: text.into(),
            x,
            y,
            width: 0.15,
            height: 0.1,
        }
    }

    #[test]
    fn pieces_with_numbers_reads_lines_from_top_to_bottom_and_left_to_right() {
        let now = now_ms();
        let shuffled = [piece(2, "1234567", 0.4, 0.0), piece(0, "주민등록번호", 0.0, 0.0), piece(1, "900101-", 0.2, 0.0)];
        assert_eq!(pieces_with_numbers(&shuffled, now), vec![1, 2]);
        let three = [piece(0, "900101", 0.0, 0.0), piece(1, "-", 0.2, 0.0), piece(2, "1234567", 0.4, 0.0)];
        assert_eq!(pieces_with_numbers(&three, now), vec![0, 1, 2]);
        let columns = [
            piece(0, "주민등록번호", 0.0, 0.0),
            piece(1, "900101-1234567", 0.6, 0.0),
            piece(2, "다른 줄", 0.0, 0.3),
        ];
        assert_eq!(pieces_with_numbers(&columns, now), vec![1]);
        let split_columns = [piece(0, "900101-", 0.0, 0.0), piece(1, "1234567", 0.6, 0.0)];
        assert_eq!(pieces_with_numbers(&split_columns, now), vec![0, 1]);
    }

    #[test]
    fn pieces_with_numbers_marks_a_number_split_across_two_pieces_on_one_line() {
        let now = now_ms();
        let pieces = [
            TextPiece {
                index: 0,
                text: "주민등록번호".into(),
                x: 0.0,
                y: 0.0,
                width: 0.2,
                height: 0.1,
            },
            TextPiece {
                index: 1,
                text: "900101-".into(),
                x: 0.2,
                y: 0.0,
                width: 0.2,
                height: 0.1,
            },
            TextPiece {
                index: 2,
                text: "1234567".into(),
                x: 0.4,
                y: 0.0,
                width: 0.2,
                height: 0.1,
            },
            TextPiece {
                index: 3,
                text: "다음 줄 900101-1234567".into(),
                x: 0.0,
                y: 0.2,
                width: 0.4,
                height: 0.1,
            },
        ];
        assert_eq!(pieces_with_numbers(&pieces, now), vec![1, 2, 3]);
        let single = [TextPiece {
            index: 0,
            text: "주민번호 900101-1234567".into(),
            x: 0.0,
            y: 0.0,
            width: 0.4,
            height: 0.1,
        }];
        assert_eq!(pieces_with_numbers(&single, now), vec![0]);
        let order = [
            TextPiece {
                index: 0,
                text: "주문번호".into(),
                x: 0.0,
                y: 0.0,
                width: 0.2,
                height: 0.1,
            },
            TextPiece {
                index: 1,
                text: "2401011234567".into(),
                x: 0.2,
                y: 0.0,
                width: 0.2,
                height: 0.1,
            },
        ];
        assert!(pieces_with_numbers(&order, now).is_empty());
    }
}
