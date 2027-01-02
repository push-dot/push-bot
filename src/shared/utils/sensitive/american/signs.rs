use super::super::fold::Ch;
use super::super::stays;

pub(super) fn bad_value(chars: &[Ch], start: usize, end: usize) -> bool {
    let value: String = chars[start..end].iter().map(|ch| ch.c).collect();
    value.chars().filter(|c| c.is_ascii_digit()).count() < 6 || day_or_phone(&value) || phone_kr(&value) || stays::dates_or_phone(&chars[start..end])
}

pub(super) fn day_or_phone(value: &str) -> bool {
    iso_date(value) || us_date(value) || us_phone(value)
}

pub(super) fn iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 8 || !(bytes.starts_with(b"19") || bytes.starts_with(b"20")) || !bytes[2].is_ascii_digit() || !bytes[3].is_ascii_digit() {
        return false;
    }
    let mut cursor = 4;
    if bytes.get(cursor) == Some(&b'-') {
        cursor += 1;
    }
    if !iso_month(&bytes[cursor..]) {
        return false;
    }
    cursor += 2;
    if bytes.get(cursor) == Some(&b'-') {
        cursor += 1;
    }
    iso_day(&bytes[cursor..]) && cursor + 2 == bytes.len()
}

pub(super) fn us_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    for month in [2usize, 1] {
        if bytes.get(month) != Some(&b'-') || !us_month(&bytes[..month]) {
            continue;
        }
        for day in [2usize, 1] {
            let at = month + 1;
            if bytes.get(at + day) != Some(&b'-') || !us_day(&bytes[at..at + day]) {
                continue;
            }
            let year = at + day + 1;
            if year + 4 == bytes.len()
                && (bytes[year..].starts_with(b"19") || bytes[year..].starts_with(b"20"))
                && bytes[year + 2..].iter().all(u8::is_ascii_digit)
            {
                return true;
            }
        }
    }
    false
}

pub(super) fn us_phone(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 12
        && bytes[..3].iter().all(u8::is_ascii_digit)
        && matches!(bytes[3], b' ' | b'-')
        && bytes[4..7].iter().all(u8::is_ascii_digit)
        && matches!(bytes[7], b' ' | b'-')
        && bytes[8..].iter().all(u8::is_ascii_digit)
}

pub(super) fn phone_kr(value: &str) -> bool {
    let bytes = value.as_bytes();
    mobile_kr(bytes) || land_kr(bytes)
}

pub(super) fn mobile_kr(bytes: &[u8]) -> bool {
    if bytes.len() < 3 || !bytes.starts_with(b"01") || !matches!(bytes[2], b'0' | b'1' | b'6' | b'7' | b'8' | b'9') {
        return false;
    }
    let mut start = 3;
    if bytes.get(start) == Some(&b'-') {
        start += 1;
    }
    for middle in [4usize, 3] {
        let mid_end = start + middle;
        if bytes.get(start..mid_end).is_none_or(|slice| slice.iter().any(|byte| !byte.is_ascii_digit())) {
            continue;
        }
        let mut tail = mid_end;
        if bytes.get(tail) == Some(&b'-') {
            tail += 1;
        }
        if tail + 4 == bytes.len() && bytes[tail..].iter().all(u8::is_ascii_digit) {
            return true;
        }
    }
    false
}

pub(super) fn land_kr(bytes: &[u8]) -> bool {
    let Some(head) = land_head(bytes) else { return false };
    if bytes.get(head) != Some(&b'-') {
        return false;
    }
    let start = head + 1;
    for middle in [4usize, 3] {
        let mid_end = start + middle;
        if bytes.get(start..mid_end).is_none_or(|slice| slice.iter().any(|byte| !byte.is_ascii_digit())) || bytes.get(mid_end) != Some(&b'-') {
            continue;
        }
        let tail = mid_end + 1;
        if tail + 4 == bytes.len() && bytes[tail..].iter().all(u8::is_ascii_digit) {
            return true;
        }
    }
    false
}

pub(super) fn land_head(bytes: &[u8]) -> Option<usize> {
    if bytes.len() >= 2 && bytes[1] == b'2' {
        Some(2)
    } else if bytes.starts_with(b"070") || bytes.starts_with(b"080") {
        Some(3)
    } else if bytes.len() >= 3 && (b'3'..=b'6').contains(&bytes[1]) && (b'1'..=b'5').contains(&bytes[2]) {
        Some(3)
    } else if bytes.len() >= 4 && bytes.starts_with(b"050") && bytes[3].is_ascii_digit() {
        Some(4)
    } else {
        None
    }
}

pub(super) fn iso_month(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0', b'1'..=b'9', ..] | [b'1', b'0'..=b'2', ..])
}

pub(super) fn iso_day(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0', b'1'..=b'9', ..] | [b'1'..=b'2', b'0'..=b'9', ..] | [b'3', b'0'..=b'1', ..])
}

pub(super) fn us_month(bytes: &[u8]) -> bool {
    match bytes {
        [b'0', b'1'..=b'9'] | [b'1', b'0'..=b'2'] | [b'1'..=b'9'] => true,
        _ => false,
    }
}

pub(super) fn us_day(bytes: &[u8]) -> bool {
    match bytes {
        [b'0', b'1'..=b'9'] | [b'1'..=b'2', b'0'..=b'9'] | [b'3', b'0'..=b'1'] | [b'1'..=b'9'] => true,
        _ => false,
    }
}

pub(super) fn digit_span(chars: &[Ch], start: usize, least: usize, most: usize) -> Option<usize> {
    if !chars.get(start).is_some_and(|ch| ch.c.is_ascii_digit()) {
        return None;
    }
    let mut ends = vec![start + 1];
    let mut cursor = start + 1;
    while ends.len() < most {
        let sep = chars.get(cursor).is_some_and(|ch| ch.c == ' ' || ch.c == '-');
        let digit_at = if sep { cursor + 1 } else { cursor };
        if !chars.get(digit_at).is_some_and(|ch| ch.c.is_ascii_digit()) {
            break;
        }
        ends.push(digit_at + 1);
        cursor = digit_at + 1;
    }
    while ends.len() >= least {
        let end = ends[ends.len() - 1];
        if !tail_blocked(chars, end) {
            return Some(end);
        }
        ends.pop();
    }
    None
}

pub(super) fn digit_places(chars: &[Ch], start: usize, end: usize) -> Vec<usize> {
    (start..end).filter(|&at| chars[at].c.is_ascii_digit()).collect()
}

pub(super) fn alnum_places(chars: &[Ch], start: usize, end: usize) -> Vec<usize> {
    (start..end).filter(|&at| chars[at].c.is_ascii_alphanumeric()).collect()
}

pub(super) fn take_digits(chars: &[Ch], at: usize) -> usize {
    chars[at..].iter().take_while(|ch| ch.c.is_ascii_digit()).count()
}

pub(super) fn two_number(chars: &[Ch], at: usize) -> Option<u32> {
    let tens = chars.get(at)?.c.to_digit(10)?;
    let ones = chars.get(at + 1)?.c.to_digit(10)?;
    Some(tens * 10 + ones)
}

pub(super) fn skip_spaces(chars: &[Ch], mut at: usize, most: usize) -> usize {
    let mut taken = 0;
    while taken < most && chars.get(at).is_some_and(|ch| ch.c == ' ') {
        at += 1;
        taken += 1;
    }
    at
}

pub(super) fn take_if(chars: &[Ch], at: usize, pred: impl Fn(char) -> bool) -> Option<usize> {
    chars.get(at).is_some_and(|ch| pred(ch.c)).then_some(at + 1)
}

pub(super) fn blocked_before(chars: &[Ch], at: usize) -> bool {
    let digit = |place: usize| chars.get(place).is_some_and(|ch| ch.c.is_ascii_digit());
    digit(at.wrapping_sub(1)) || at >= 2 && chars[at - 1].c == '-' && digit(at - 2)
}

pub(super) fn tail_blocked(chars: &[Ch], end: usize) -> bool {
    let digit = |at: usize| chars.get(at).is_some_and(|ch| ch.c.is_ascii_digit());
    digit(end) || chars.get(end).is_some_and(|ch| ch.c == '-') && digit(end + 1)
}

pub(super) fn letter_before(chars: &[Ch], at: usize) -> bool {
    at > 0 && chars[at - 1].c.is_ascii_alphabetic()
}

pub(super) fn apostrophe(chars: &[Ch], at: usize) -> bool {
    chars.get(at).is_some_and(|ch| ch.c == '\'' || ch.c == '\u{2019}')
}

pub(super) fn starts_with_ci(chars: &[Ch], at: usize, word: &str) -> bool {
    let bytes = word.as_bytes();
    chars.get(at..at + bytes.len()).is_some_and(|slice| {
        slice
            .iter()
            .zip(bytes)
            .all(|(ch, byte)| ch.c.to_ascii_lowercase() as u8 == byte.to_ascii_lowercase())
    })
}

pub(super) fn starts_with_exact(chars: &[Ch], at: usize, word: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    chars
        .get(at..at + word.len())
        .is_some_and(|slice| slice.iter().zip(&word).all(|(ch, c)| ch.c == *c))
}

pub(super) fn link_char(c: char) -> bool {
    matches!(c, ' ' | '\n' | ':' | '#' | '.' | '=' | '-')
}

pub(super) fn is_phrase(chars: &[Ch], at: usize) -> bool {
    starts_with_ci(chars, at, "is") && chars.get(at + 2).is_some_and(|ch| ch.c == ' ')
}

pub(super) fn medicare_letter(c: char) -> bool {
    matches!(c, 'A' | 'C'..='H' | 'J' | 'K' | 'M' | 'N' | 'P'..='R' | 'T'..='Y')
}

pub(super) fn medicare_char(c: char) -> bool {
    c.is_ascii_digit() || medicare_letter(c)
}
