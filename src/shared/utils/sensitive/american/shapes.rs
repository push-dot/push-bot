use super::super::fold::Ch;

use super::signs::{
    apostrophe, bad_value, digit_span, is_phrase, letter_before, link_char, medicare_char, medicare_letter, skip_spaces,
    starts_with_ci, starts_with_exact, tail_blocked, take_digits, take_if, two_number,
};

const ROUTE_WEIGHTS: [u32; 3] = [3, 7, 1];
const QUALIFIERS: [&str; 4] = ["member", "policy", "subscriber", "card"];
const NUMBER_WORDS: [&str; 3] = ["number", "num", "no"];

pub(super) fn ssn_shape(chars: &[Ch], at: usize) -> Option<usize> {
    let mut cursor = at;
    for (digits, dash) in [(3, true), (2, true), (4, false)] {
        if take_digits(chars, cursor) != digits {
            return None;
        }
        cursor += digits;
        if dash {
            if chars.get(cursor).is_none_or(|ch| ch.c != '-') {
                return None;
            }
            cursor += 1;
        }
    }
    (!tail_blocked(chars, cursor)).then_some(cursor)
}

pub(super) fn is_ssn(digits: &str) -> bool {
    let area = &digits[..3];
    let group = &digits[3..5];
    let serial = &digits[5..];
    area != "000" && area != "666" && group != "00" && serial != "0000" && (area.as_bytes()[0] != b'9' || group >= "50")
}

pub(super) fn ein(written: &str) -> bool {
    let bytes = written.as_bytes();
    bytes.len() == 10 && bytes[2] == b'-' && bytes.iter().enumerate().all(|(at, byte)| at == 2 || byte.is_ascii_digit())
}

pub(super) fn routing_ok(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .enumerate()
        .map(|(at, byte)| u32::from(byte - b'0') * ROUTE_WEIGHTS[at % 3])
        .sum();
    sum % 10 == 0
}

pub(super) fn account_end(chars: &[Ch], at: usize) -> Option<usize> {
    if letter_before(chars, at) {
        return None;
    }
    if starts_with_ci(chars, at, "account") {
        let next = at + "account".len();
        let word_at = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
        return number_word(chars, word_at);
    }
    if !starts_with_ci(chars, at, "acct") {
        return None;
    }
    let mut next = at + "acct".len();
    if chars.get(next).is_some_and(|ch| ch.c == '.') {
        next += 1;
    }
    let spaced = chars.get(next).is_some_and(|ch| ch.c == ' ');
    let word_at = if spaced { next + 1 } else { next };
    Some(number_word(chars, word_at).unwrap_or(next))
}

pub(super) fn licence_end(chars: &[Ch], at: usize) -> Option<usize> {
    if letter_before(chars, at) {
        return None;
    }
    let end = driving_end(chars, at).or_else(|| driver_end(chars, at)).or_else(|| dl_end(chars, at))?;
    Some(optional_number_word(chars, end))
}

pub(super) fn driving_end(chars: &[Ch], at: usize) -> Option<usize> {
    if !starts_with_ci(chars, at, "driving") {
        return None;
    }
    let next = at + "driving".len();
    let word_at = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
    licence_word(chars, word_at)
}

pub(super) fn driver_end(chars: &[Ch], at: usize) -> Option<usize> {
    if !starts_with_ci(chars, at, "driver") {
        return None;
    }
    let mut next = at + "driver".len();
    if apostrophe(chars, next) {
        next += 1;
    }
    if chars.get(next).is_some_and(|ch| ch.c.to_ascii_lowercase() == 's') {
        next += 1;
    }
    if apostrophe(chars, next) {
        next += 1;
    }
    if chars.get(next).is_some_and(|ch| ch.c == ' ') && licence_word(chars, next + 1).is_some() {
        next += 1;
    }
    licence_word(chars, next)
}

pub(super) fn dl_end(chars: &[Ch], at: usize) -> Option<usize> {
    if !starts_with_ci(chars, at, "dl") {
        return None;
    }
    let next = at + "dl".len();
    let look = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
    let mark = chars.get(look).is_some_and(|ch| ch.c == '#' || ch.c == ':') || starts_with_ci(chars, look, "num") || starts_with_ci(chars, look, "no");
    mark.then_some(next)
}

pub(super) fn member_end(chars: &[Ch], at: usize) -> Option<usize> {
    if letter_before(chars, at) {
        return None;
    }
    let word = ["medicare", "medicaid", "insurance"].into_iter().find(|word| starts_with_ci(chars, at, word))?;
    let mut next = at + word.len();
    let qual_at = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
    if let Some(word) = QUALIFIERS.into_iter().find(|word| starts_with_ci(chars, qual_at, word)) {
        next = qual_at + word.len();
    }
    let id_at = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
    if starts_with_ci(chars, id_at, "id") {
        return Some(id_at + "id".len());
    }
    number_word(chars, id_at)
}

pub(super) fn optional_number_word(chars: &[Ch], at: usize) -> usize {
    if chars.get(at).is_some_and(|ch| ch.c == ' ') {
        number_word(chars, at + 1).unwrap_or(at)
    } else {
        number_word(chars, at).unwrap_or(at)
    }
}

pub(super) fn licence_word(chars: &[Ch], at: usize) -> Option<usize> {
    ["license", "licence"]
        .into_iter()
        .find(|word| starts_with_ci(chars, at, word))
        .map(|word| at + word.len())
}

pub(super) fn number_word(chars: &[Ch], at: usize) -> Option<usize> {
    if let Some(word) = NUMBER_WORDS.into_iter().find(|word| starts_with_ci(chars, at, word)) {
        return Some(at + word.len());
    }
    chars.get(at).is_some_and(|ch| ch.c == '#').then_some(at + 1)
}

pub(super) fn linked_value(chars: &[Ch], at: usize, parse: impl Fn(&[Ch], usize) -> Option<(usize, usize)>) -> Option<(usize, usize)> {
    for taken in (0..=4).rev() {
        let end = at + taken;
        if taken > 0 && !chars.get(at..end).is_some_and(|slice| slice.iter().all(|ch| link_char(ch.c))) {
            continue;
        }
        if is_phrase(chars, end) {
            if let Some(found) = parse(chars, end + "is ".len()) {
                return Some(found);
            }
        }
        if let Some(found) = parse(chars, end) {
            return Some(found);
        }
    }
    None
}

pub(super) fn parse_account(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let end = digit_span(chars, at, 6, 17)?;
    (!bad_value(chars, at, end)).then_some((at, end))
}

pub(super) fn parse_licence(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    if let Some(found) = state_value(chars, at) {
        return Some(found);
    }
    let (start, end) = lettered_digits(chars, at, 3)?;
    (!bad_value(chars, start, end)).then_some((start, end))
}

pub(super) fn parse_member(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let (start, end) = member_value(chars, at)?;
    (!bad_value(chars, start, end)).then_some((start, end))
}

pub(super) fn state_value(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let state = chars.get(at)?.c.is_ascii_alphabetic() && chars.get(at + 1)?.c.is_ascii_alphabetic() && chars.get(at + 2)?.c == ' ';
    if !state {
        return None;
    }
    let (start, end) = lettered_digits(chars, at + 3, 3)?;
    (!bad_value(chars, start, end)).then_some((start, end))
}

pub(super) fn lettered_digits(chars: &[Ch], at: usize, letters: usize) -> Option<(usize, usize)> {
    let mut cursor = at;
    let mut taken = 0;
    while taken < letters && chars.get(cursor).is_some_and(|ch| ch.c.is_ascii_alphabetic()) {
        cursor += 1;
        taken += 1;
    }
    let end = digit_span(chars, cursor, 6, 15)?;
    chars.get(end).is_none_or(|ch| !ch.c.is_ascii_alphanumeric()).then_some((at, end))
}

pub(super) fn member_value(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let mut cursor = at;
    let mut letters = 0;
    while letters < 4 && chars.get(cursor).is_some_and(|ch| ch.c.is_ascii_alphabetic()) {
        cursor += 1;
        letters += 1;
    }
    if !chars.get(cursor).is_some_and(|ch| ch.c.is_ascii_digit()) {
        return None;
    }
    cursor += 1;
    let mut extra = 0;
    let mut end = cursor;
    while extra < 13 && chars.get(end).is_some_and(|ch| ch.c.is_ascii_alphanumeric()) {
        end += 1;
        extra += 1;
    }
    while extra >= 5 {
        if chars.get(end).is_none_or(|ch| !ch.c.is_ascii_alphanumeric()) {
            return Some((at, end));
        }
        end -= 1;
        extra -= 1;
    }
    None
}

pub(super) fn expiry_at(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    if letter_before(chars, at) || !starts_with_ci(chars, at, "exp") || !card_before(chars, at) {
        return None;
    }
    let mut next = at + "exp".len();
    if starts_with_ci(chars, next, "iration") {
        next += "iration".len();
    } else if starts_with_ci(chars, next, "ires") {
        next += "ires".len();
    } else if chars.get(next).is_some_and(|ch| ch.c == '.') {
        next += 1;
    }
    if chars.get(next).is_some_and(|ch| ch.c == ' ') && starts_with_ci(chars, next + 1, "date") {
        next += " date".len();
    } else if starts_with_ci(chars, next, "date") {
        next += "date".len();
    }
    if starts_with_exact(chars, next, "번호") {
        next += 2;
    }
    expiry_body(chars, next)
}

pub(super) fn expiry_body(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    for taken in (0..=4).rev() {
        let end = at + taken;
        if taken > 0
            && !chars
                .get(at..end)
                .is_some_and(|slice| slice.iter().all(|ch| matches!(ch.c, ' ' | '\n' | '|' | ':' | '=')))
        {
            continue;
        }
        if let Some(found) = particle_date(chars, end) {
            return Some(found);
        }
        if let Some(found) = month_year(chars, end) {
            return Some(found);
        }
    }
    None
}

pub(super) fn particle_date(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    if !chars.get(at).is_some_and(|ch| matches!(ch.c, '는' | '은' | '이' | '가')) {
        return None;
    }
    for spaces in (0..=2).rev() {
        let start = at + 1 + spaces;
        if spaces > 0 && !chars.get(at + 1..start).is_some_and(|slice| slice.iter().all(|ch| ch.c == ' ')) {
            continue;
        }
        if let Some(found) = month_year(chars, start) {
            return Some(found);
        }
    }
    None
}

pub(super) fn month_year(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let month = two_number(chars, at)?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let mut cursor = at + 2;
    cursor = skip_spaces(chars, cursor, 2);
    if chars.get(cursor).is_none_or(|ch| ch.c != '-') {
        return None;
    }
    cursor = skip_spaces(chars, cursor + 1, 2);
    let year = if chars
        .get(cursor..cursor + 4)
        .is_some_and(|slice| slice.iter().all(|ch| ch.c.is_ascii_digit()) && slice[0].c == '2' && slice[1].c == '0')
    {
        4
    } else {
        2
    };
    if chars
        .get(cursor..cursor + year)
        .is_none_or(|slice| slice.iter().any(|ch| !ch.c.is_ascii_digit()))
    {
        return None;
    }
    let end = cursor + year;
    (!tail_blocked(chars, end)).then_some((at, end))
}

pub(super) fn medicare_at(chars: &[Ch], at: usize) -> Option<usize> {
    if at > 0 && chars[at - 1].c.is_ascii_alphanumeric() {
        return None;
    }
    let mut cursor = at;
    cursor = take_if(chars, cursor, |c| c.is_ascii_digit() && c != '0')?;
    cursor = take_if(chars, cursor, medicare_letter)?;
    cursor = take_if(chars, cursor, medicare_char)?;
    cursor = take_if(chars, cursor, |c| c.is_ascii_digit())?;
    if chars.get(cursor).is_some_and(|ch| ch.c == '-') {
        cursor += 1;
    }
    cursor = take_if(chars, cursor, medicare_letter)?;
    cursor = take_if(chars, cursor, medicare_char)?;
    cursor = take_if(chars, cursor, |c| c.is_ascii_digit())?;
    if chars.get(cursor).is_some_and(|ch| ch.c == '-') {
        cursor += 1;
    }
    cursor = take_if(chars, cursor, medicare_letter)?;
    cursor = take_if(chars, cursor, medicare_letter)?;
    cursor = take_if(chars, cursor, |c| c.is_ascii_digit())?;
    cursor = take_if(chars, cursor, |c| c.is_ascii_digit())?;
    chars.get(cursor).is_none_or(|ch| !ch.c.is_ascii_alphanumeric()).then_some(cursor)
}

pub(super) fn card_before(chars: &[Ch], at: usize) -> bool {
    let window: String = chars[at.saturating_sub(80)..at].iter().map(|ch| ch.c).collect();
    let lower = window.to_ascii_lowercase();
    lower.contains("card") || window.contains("카드") || digit_run(&window)
}

pub(super) fn digit_run(window: &str) -> bool {
    let bytes = window.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        let mut cursor = start;
        let mut digits = 0;
        while digits < 14 && cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            digits += 1;
            cursor += 1;
            if cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'-') {
                cursor += 1;
            }
        }
        if digits == 14 {
            return true;
        }
        start += 1;
    }
    false
}
