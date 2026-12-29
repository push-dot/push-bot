use super::fold::Ch;
use super::loose::{self, Run};
use super::numbers::{Found, CONTEXT};
use super::stays;
use super::words;
use super::Kind;

const SSN_PHRASES: [&str; 6] = ["social security", "socialsecurity", "taxpayer id", "taxpayerid", "사회보장", "사회 보장"];
const SSN_WORDS: [&str; 2] = ["ssn", "itin"];
const ROUTE_WORDS: [&str; 3] = ["routing", "aba", "rtn"];
const ROUTE_WEIGHTS: [u32; 3] = [3, 7, 1];
const QUALIFIERS: [&str; 4] = ["member", "policy", "subscriber", "card"];
const NUMBER_WORDS: [&str; 3] = ["number", "num", "no"];

pub fn numbers(chars: &[Ch], found: &mut Vec<Found>) {
    let korean: Vec<(usize, usize)> = found
        .iter()
        .filter(|find| find.kind == Kind::DriverLicence)
        .map(|find| (find.start, find.end))
        .collect();
    let mut extra = Vec::new();
    dashed_ssn(chars, &mut extra);
    behind_ssn(chars, &mut extra);
    behind_routing(chars, &mut extra);
    accounts(chars, &mut extra);
    licences(chars, &mut extra);
    members(chars, &mut extra);
    medicare(chars, &mut extra);
    expiry(chars, &mut extra);
    extra.retain(|find| find.kind != Kind::DriverLicence || !korean.iter().any(|&(start, end)| start < find.end && find.start < end));
    found.extend(extra);
}

fn dashed_ssn(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        if blocked_before(chars, at) {
            at += 1;
            continue;
        }
        let Some(end) = ssn_shape(chars, at) else {
            at += 1;
            continue;
        };
        let digits: String = digit_places(chars, at, end).iter().map(|&place| chars[place].c).collect();
        if is_ssn(&digits) {
            found.push(Found {
                kind: Kind::Ssn,
                start: at,
                end,
                hide: digit_places(chars, at, end),
                near: ssn_near(chars, at),
            });
        }
        at = end;
    }
}

fn behind_ssn(chars: &[Ch], found: &mut Vec<Found>) {
    for run in loose::loose(chars, 9) {
        if run.places.len() != 9 {
            continue;
        }
        let near = ssn_near(chars, run.start);
        let written: String = chars[run.start..run.end].iter().map(|ch| ch.c).collect();
        if near <= CONTEXT && !ein(&written) {
            push_run(found, Kind::Ssn, &run, run.places.clone(), near);
        }
    }
}

fn behind_routing(chars: &[Ch], found: &mut Vec<Found>) {
    for run in loose::loose(chars, 9) {
        if run.places.len() != 9 {
            continue;
        }
        let near = bounded_near(chars, run.start, &ROUTE_WORDS);
        let digits: String = run.places.iter().map(|&place| chars[place].c).collect();
        if near <= CONTEXT && routing_ok(&digits) {
            push_run(found, Kind::Account, &run, run.places[..run.places.len() - 3].to_vec(), near);
        }
    }
}

fn accounts(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        let Some(end) = account_end(chars, at) else {
            at += 1;
            continue;
        };
        let Some((start, value_end)) = linked_value(chars, end, parse_account) else {
            at += 1;
            continue;
        };
        let places = digit_places(chars, start, value_end);
        let keep = places.len().saturating_sub(3);
        found.push(Found {
            kind: Kind::Account,
            start,
            end: value_end,
            hide: places[..keep].to_vec(),
            near: 0,
        });
        at = value_end;
    }
}

fn licences(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        let Some(end) = licence_end(chars, at) else {
            at += 1;
            continue;
        };
        let Some((start, value_end)) = linked_value(chars, end, parse_licence) else {
            at += 1;
            continue;
        };
        found.push(Found {
            kind: Kind::DriverLicence,
            start,
            end: value_end,
            hide: digit_places(chars, start, value_end),
            near: 0,
        });
        at = value_end;
    }
}

fn members(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        let Some(end) = member_end(chars, at) else {
            at += 1;
            continue;
        };
        let Some((start, value_end)) = linked_value(chars, end, parse_member) else {
            at += 1;
            continue;
        };
        found.push(Found {
            kind: Kind::HealthInsurance,
            start,
            end: value_end,
            hide: alnum_places(chars, start, value_end),
            near: 0,
        });
        at = value_end;
    }
}

fn medicare(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        let Some(end) = medicare_at(chars, at) else {
            at += 1;
            continue;
        };
        found.push(Found {
            kind: Kind::HealthInsurance,
            start: at,
            end,
            hide: alnum_places(chars, at, end),
            near: 0,
        });
        at = end;
    }
}

fn expiry(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        let Some((start, end)) = expiry_at(chars, at) else {
            at += 1;
            continue;
        };
        found.push(Found {
            kind: Kind::CardCode,
            start,
            end,
            hide: digit_places(chars, start, end),
            near: 0,
        });
        at = end;
    }
}

fn push_run(found: &mut Vec<Found>, kind: Kind, run: &Run, hide: Vec<usize>, near: usize) {
    found.push(Found {
        kind,
        start: run.start,
        end: run.end,
        hide,
        near,
    });
}

fn ssn_shape(chars: &[Ch], at: usize) -> Option<usize> {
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

fn is_ssn(digits: &str) -> bool {
    let area = &digits[..3];
    let group = &digits[3..5];
    let serial = &digits[5..];
    area != "000" && area != "666" && group != "00" && serial != "0000" && (area.as_bytes()[0] != b'9' || group >= "50")
}

fn ein(written: &str) -> bool {
    let bytes = written.as_bytes();
    bytes.len() == 10 && bytes[2] == b'-' && bytes.iter().enumerate().all(|(at, byte)| at == 2 || byte.is_ascii_digit())
}

fn routing_ok(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .enumerate()
        .map(|(at, byte)| u32::from(byte - b'0') * ROUTE_WEIGHTS[at % 3])
        .sum();
    sum % 10 == 0
}

fn account_end(chars: &[Ch], at: usize) -> Option<usize> {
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

fn licence_end(chars: &[Ch], at: usize) -> Option<usize> {
    if letter_before(chars, at) {
        return None;
    }
    let end = driving_end(chars, at).or_else(|| driver_end(chars, at)).or_else(|| dl_end(chars, at))?;
    Some(optional_number_word(chars, end))
}

fn driving_end(chars: &[Ch], at: usize) -> Option<usize> {
    if !starts_with_ci(chars, at, "driving") {
        return None;
    }
    let next = at + "driving".len();
    let word_at = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
    licence_word(chars, word_at)
}

fn driver_end(chars: &[Ch], at: usize) -> Option<usize> {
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

fn dl_end(chars: &[Ch], at: usize) -> Option<usize> {
    if !starts_with_ci(chars, at, "dl") {
        return None;
    }
    let next = at + "dl".len();
    let look = if chars.get(next).is_some_and(|ch| ch.c == ' ') { next + 1 } else { next };
    let mark = chars.get(look).is_some_and(|ch| ch.c == '#' || ch.c == ':') || starts_with_ci(chars, look, "num") || starts_with_ci(chars, look, "no");
    mark.then_some(next)
}

fn member_end(chars: &[Ch], at: usize) -> Option<usize> {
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

fn optional_number_word(chars: &[Ch], at: usize) -> usize {
    if chars.get(at).is_some_and(|ch| ch.c == ' ') {
        number_word(chars, at + 1).unwrap_or(at)
    } else {
        number_word(chars, at).unwrap_or(at)
    }
}

fn licence_word(chars: &[Ch], at: usize) -> Option<usize> {
    ["license", "licence"]
        .into_iter()
        .find(|word| starts_with_ci(chars, at, word))
        .map(|word| at + word.len())
}

fn number_word(chars: &[Ch], at: usize) -> Option<usize> {
    if let Some(word) = NUMBER_WORDS.into_iter().find(|word| starts_with_ci(chars, at, word)) {
        return Some(at + word.len());
    }
    chars.get(at).is_some_and(|ch| ch.c == '#').then_some(at + 1)
}

fn linked_value(chars: &[Ch], at: usize, parse: impl Fn(&[Ch], usize) -> Option<(usize, usize)>) -> Option<(usize, usize)> {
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

fn parse_account(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let end = digit_span(chars, at, 6, 17)?;
    (!bad_value(chars, at, end)).then_some((at, end))
}

fn parse_licence(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    if let Some(found) = state_value(chars, at) {
        return Some(found);
    }
    let (start, end) = lettered_digits(chars, at, 3)?;
    (!bad_value(chars, start, end)).then_some((start, end))
}

fn parse_member(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let (start, end) = member_value(chars, at)?;
    (!bad_value(chars, start, end)).then_some((start, end))
}

fn state_value(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
    let state = chars.get(at)?.c.is_ascii_alphabetic() && chars.get(at + 1)?.c.is_ascii_alphabetic() && chars.get(at + 2)?.c == ' ';
    if !state {
        return None;
    }
    let (start, end) = lettered_digits(chars, at + 3, 3)?;
    (!bad_value(chars, start, end)).then_some((start, end))
}

fn lettered_digits(chars: &[Ch], at: usize, letters: usize) -> Option<(usize, usize)> {
    let mut cursor = at;
    let mut taken = 0;
    while taken < letters && chars.get(cursor).is_some_and(|ch| ch.c.is_ascii_alphabetic()) {
        cursor += 1;
        taken += 1;
    }
    let end = digit_span(chars, cursor, 6, 15)?;
    chars.get(end).is_none_or(|ch| !ch.c.is_ascii_alphanumeric()).then_some((at, end))
}

fn member_value(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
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

fn expiry_at(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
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

fn expiry_body(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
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

fn particle_date(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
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

fn month_year(chars: &[Ch], at: usize) -> Option<(usize, usize)> {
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

fn medicare_at(chars: &[Ch], at: usize) -> Option<usize> {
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

fn card_before(chars: &[Ch], at: usize) -> bool {
    let window: String = chars[at.saturating_sub(80)..at].iter().map(|ch| ch.c).collect();
    let lower = window.to_ascii_lowercase();
    lower.contains("card") || window.contains("카드") || digit_run(&window)
}

fn digit_run(window: &str) -> bool {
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

fn bad_value(chars: &[Ch], start: usize, end: usize) -> bool {
    let value: String = chars[start..end].iter().map(|ch| ch.c).collect();
    value.chars().filter(|c| c.is_ascii_digit()).count() < 6 || day_or_phone(&value) || phone_kr(&value) || stays::dates_or_phone(&chars[start..end])
}

fn day_or_phone(value: &str) -> bool {
    iso_date(value) || us_date(value) || us_phone(value)
}

fn iso_date(value: &str) -> bool {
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

fn us_date(value: &str) -> bool {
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

fn us_phone(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 12
        && bytes[..3].iter().all(u8::is_ascii_digit)
        && matches!(bytes[3], b' ' | b'-')
        && bytes[4..7].iter().all(u8::is_ascii_digit)
        && matches!(bytes[7], b' ' | b'-')
        && bytes[8..].iter().all(u8::is_ascii_digit)
}

fn phone_kr(value: &str) -> bool {
    let bytes = value.as_bytes();
    mobile_kr(bytes) || land_kr(bytes)
}

fn mobile_kr(bytes: &[u8]) -> bool {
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

fn land_kr(bytes: &[u8]) -> bool {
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

fn land_head(bytes: &[u8]) -> Option<usize> {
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

fn iso_month(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0', b'1'..=b'9', ..] | [b'1', b'0'..=b'2', ..])
}

fn iso_day(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0', b'1'..=b'9', ..] | [b'1'..=b'2', b'0'..=b'9', ..] | [b'3', b'0'..=b'1', ..])
}

fn us_month(bytes: &[u8]) -> bool {
    match bytes {
        [b'0', b'1'..=b'9'] | [b'1', b'0'..=b'2'] | [b'1'..=b'9'] => true,
        _ => false,
    }
}

fn us_day(bytes: &[u8]) -> bool {
    match bytes {
        [b'0', b'1'..=b'9'] | [b'1'..=b'2', b'0'..=b'9'] | [b'3', b'0'..=b'1'] | [b'1'..=b'9'] => true,
        _ => false,
    }
}

fn ssn_near(chars: &[Ch], at: usize) -> usize {
    let lead = words::lead(chars, at);
    SSN_PHRASES
        .into_iter()
        .filter_map(|phrase| phrase_distance(&lead, phrase))
        .chain(SSN_WORDS.into_iter().filter_map(|word| bounded_distance(&lead, word)))
        .min()
        .unwrap_or(usize::MAX)
}

fn bounded_near(chars: &[Ch], at: usize, words: &[&str]) -> usize {
    let lead = words::lead(chars, at);
    words.iter().filter_map(|word| bounded_distance(&lead, word)).min().unwrap_or(usize::MAX)
}

fn phrase_distance(lead: &str, phrase: &str) -> Option<usize> {
    let at = lead.rfind(phrase)?;
    let distance = lead[at + phrase.len()..].chars().count();
    (distance <= CONTEXT).then_some(distance)
}

fn bounded_distance(lead: &str, word: &str) -> Option<usize> {
    let mut from = 0;
    let mut best = None;
    while let Some(at) = lead[from..].find(word) {
        let start = from + at;
        let end = start + word.len();
        let before = start == 0 || !lead.as_bytes()[start - 1].is_ascii_alphabetic();
        let after = end == lead.len() || !lead.as_bytes()[end].is_ascii_alphabetic();
        if before && after {
            let distance = lead[end..].chars().count();
            if distance <= CONTEXT {
                best = Some(best.map_or(distance, |so_far: usize| so_far.min(distance)));
            }
        }
        from = start + 1;
    }
    best
}

fn digit_span(chars: &[Ch], start: usize, least: usize, most: usize) -> Option<usize> {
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

fn digit_places(chars: &[Ch], start: usize, end: usize) -> Vec<usize> {
    (start..end).filter(|&at| chars[at].c.is_ascii_digit()).collect()
}

fn alnum_places(chars: &[Ch], start: usize, end: usize) -> Vec<usize> {
    (start..end).filter(|&at| chars[at].c.is_ascii_alphanumeric()).collect()
}

fn take_digits(chars: &[Ch], at: usize) -> usize {
    chars[at..].iter().take_while(|ch| ch.c.is_ascii_digit()).count()
}

fn two_number(chars: &[Ch], at: usize) -> Option<u32> {
    let tens = chars.get(at)?.c.to_digit(10)?;
    let ones = chars.get(at + 1)?.c.to_digit(10)?;
    Some(tens * 10 + ones)
}

fn skip_spaces(chars: &[Ch], mut at: usize, most: usize) -> usize {
    let mut taken = 0;
    while taken < most && chars.get(at).is_some_and(|ch| ch.c == ' ') {
        at += 1;
        taken += 1;
    }
    at
}

fn take_if(chars: &[Ch], at: usize, pred: impl Fn(char) -> bool) -> Option<usize> {
    chars.get(at).is_some_and(|ch| pred(ch.c)).then_some(at + 1)
}

fn blocked_before(chars: &[Ch], at: usize) -> bool {
    let digit = |place: usize| chars.get(place).is_some_and(|ch| ch.c.is_ascii_digit());
    digit(at.wrapping_sub(1)) || at >= 2 && chars[at - 1].c == '-' && digit(at - 2)
}

fn tail_blocked(chars: &[Ch], end: usize) -> bool {
    let digit = |at: usize| chars.get(at).is_some_and(|ch| ch.c.is_ascii_digit());
    digit(end) || chars.get(end).is_some_and(|ch| ch.c == '-') && digit(end + 1)
}

fn letter_before(chars: &[Ch], at: usize) -> bool {
    at > 0 && chars[at - 1].c.is_ascii_alphabetic()
}

fn apostrophe(chars: &[Ch], at: usize) -> bool {
    chars.get(at).is_some_and(|ch| ch.c == '\'' || ch.c == '\u{2019}')
}

fn starts_with_ci(chars: &[Ch], at: usize, word: &str) -> bool {
    let bytes = word.as_bytes();
    chars.get(at..at + bytes.len()).is_some_and(|slice| {
        slice
            .iter()
            .zip(bytes)
            .all(|(ch, byte)| ch.c.to_ascii_lowercase() as u8 == byte.to_ascii_lowercase())
    })
}

fn starts_with_exact(chars: &[Ch], at: usize, word: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    chars
        .get(at..at + word.len())
        .is_some_and(|slice| slice.iter().zip(&word).all(|(ch, c)| ch.c == *c))
}

fn link_char(c: char) -> bool {
    matches!(c, ' ' | '\n' | ':' | '#' | '.' | '=' | '-')
}

fn is_phrase(chars: &[Ch], at: usize) -> bool {
    starts_with_ci(chars, at, "is") && chars.get(at + 2).is_some_and(|ch| ch.c == ' ')
}

fn medicare_letter(c: char) -> bool {
    matches!(c, 'A' | 'C'..='H' | 'J' | 'K' | 'M' | 'N' | 'P'..='R' | 'T'..='Y')
}

fn medicare_char(c: char) -> bool {
    c.is_ascii_digit() || medicare_letter(c)
}
