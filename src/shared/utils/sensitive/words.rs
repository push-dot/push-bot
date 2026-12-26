use super::fold::Ch;
use super::numbers::Found;
use super::Kind;
use crate::shared::utils::time::Zone;

const NEAR: usize = 12;
const FAR: usize = 60;
const LEAD: usize = 20;
const PASSPORT_LETTERS: [char; 5] = ['M', 'S', 'R', 'O', 'D'];
const PASSPORT_WORDS: [&str; 2] = ["여권", "passport"];
const CODE_WORDS: [&str; 3] = ["cvc", "cvc2", "cvv"];
const EXPIRY_WORDS: [&str; 6] = ["유효기간", "유효 기간", "valid thru", "validthru", "good thru", "expiry"];
const BETWEEN_WORD_AND_CODE: &str = " :=|번호는은이가\n";
const MRZ_LENGTH: usize = 28;

pub fn lead(chars: &[Ch], start: usize) -> String {
    let kept: Vec<char> = chars[start.saturating_sub(FAR)..start]
        .iter()
        .map(|ch| ch.c.to_ascii_lowercase())
        .filter(|c| !matches!(c, '\n' | '|'))
        .collect();
    kept[kept.len().saturating_sub(LEAD)..].iter().collect()
}

pub fn nearest(lead: &str, words: &[&str]) -> usize {
    words
        .iter()
        .filter_map(|word| lead.rfind(word).map(|at| lead[at + word.len()..].chars().count()))
        .filter(|&distance| distance <= NEAR)
        .min()
        .unwrap_or(usize::MAX)
}

fn take_digits(chars: &[Ch], from: usize, limit: usize) -> usize {
    chars[from..].iter().take(limit).take_while(|ch| ch.c.is_ascii_digit()).count()
}

fn skip(chars: &[Ch], mut at: usize, over: &str) -> usize {
    while chars.get(at).is_some_and(|ch| over.contains(ch.c)) {
        at += 1;
    }
    at
}

fn after_word(chars: &[Ch], word: &str) -> Vec<usize> {
    let word: Vec<char> = word.chars().collect();
    chars
        .windows(word.len())
        .enumerate()
        .filter(|(_, window)| window.iter().zip(&word).all(|(ch, c)| ch.c.to_ascii_lowercase() == *c))
        .map(|(at, _)| at + word.len())
        .collect()
}

fn code(kind: Kind, chars: &[Ch], start: usize, end: usize, near: usize) -> Found {
    let hide = (start..end).filter(|&at| chars[at].c.is_ascii_digit()).collect();
    Found { kind, start, end, hide, near }
}

fn goes_on(chars: &[Ch], end: usize) -> bool {
    let digit = |at: usize| chars.get(at).is_some_and(|ch| ch.c.is_ascii_digit());
    digit(end) || chars.get(end).is_some_and(|ch| ch.c == '-') && digit(end + 1)
}

pub fn codes(chars: &[Ch], found: &mut Vec<Found>) {
    for word in CODE_WORDS {
        for end in after_word(chars, word) {
            let at = skip(chars, end, BETWEEN_WORD_AND_CODE);
            let size = take_digits(chars, at, 5);
            if (3..=4).contains(&size) && !goes_on(chars, at + size) {
                found.push(code(Kind::CardCode, chars, at, at + size, 0));
            }
        }
    }
    for word in EXPIRY_WORDS {
        for end in after_word(chars, word) {
            expiry(chars, skip(chars, end, BETWEEN_WORD_AND_CODE), found);
        }
    }
}

fn expiry(chars: &[Ch], at: usize, found: &mut Vec<Found>) {
    let first = take_digits(chars, at, 5);
    if first != 2 && first != 4 {
        return;
    }
    let month = chars[at].c.to_digit(10).unwrap_or_default() * 10 + chars[at + 1].c.to_digit(10).unwrap_or_default();
    let (second, size) = match first {
        4 => (at + 4, 0),
        _ => {
            let second = skip(chars, at + 2, " -");
            (second, take_digits(chars, second, 5))
        }
    };
    let this_century = chars.get(second).is_some_and(|ch| ch.c == '2') && chars.get(second + 1).is_some_and(|ch| ch.c == '0');
    let whole = first == 4 || (second > at + 2 && (size == 2 || size == 4 && this_century));
    if (1..=12).contains(&month) && whole && !goes_on(chars, second + size) {
        found.push(code(Kind::CardCode, chars, at, second + size, 0));
    }
}

fn date(digits: &[char]) -> bool {
    let text: String = digits.iter().collect();
    let part = |from: usize, to: usize| text[from..to].parse::<u32>().unwrap_or_default();
    if !(text.starts_with("19") || text.starts_with("20")) {
        return false;
    }
    let day = Zone::new(0).date(i64::from(part(0, 4)), part(4, 6), part(6, 8));
    day.month == part(4, 6) && day.day == part(6, 8)
}

pub fn written_as_date(written: &[Ch]) -> bool {
    let text: String = written.iter().map(|ch| ch.c).collect();
    let parts: Vec<&str> = text.splitn(3, '-').collect();
    let [year, month, rest] = parts[..] else { return false };
    let day: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let number = |part: &str, to: u32| part.len() <= 2 && part.parse().is_ok_and(|value| (1..=to).contains(&value));
    year.len() == 4 && (year.starts_with("19") || year.starts_with("20")) && number(month, 12) && number(&day, 31)
}

pub fn passports(chars: &[Ch], found: &mut Vec<Found>) {
    let mut at = 0;
    while at < chars.len() {
        let joined = at > 0 && chars[at - 1].c.is_ascii_alphanumeric();
        if joined || !chars[at].c.is_ascii_alphanumeric() {
            at += 1;
            continue;
        }
        if let Some(end) = machine_line(chars, at) {
            found.push(Found {
                kind: Kind::Passport,
                start: at,
                end,
                hide: (at + 1..end).collect(),
                near: 0,
            });
            at = end;
            continue;
        }
        let near = nearest(&lead(chars, at), &PASSPORT_WORDS);
        if let Some(positions) = passport_at(chars, at, near <= NEAR) {
            let end = positions[positions.len() - 1] + 1;
            found.push(Found {
                kind: Kind::Passport,
                start: at,
                end,
                hide: positions[1..].to_vec(),
                near,
            });
            at = end;
            continue;
        }
        at += 1;
    }
}

fn machine_line(chars: &[Ch], at: usize) -> Option<usize> {
    let line: String = chars[at..]
        .iter()
        .map(|ch| ch.c)
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '<')
        .collect();
    let number = line.split('<').next().unwrap_or_default();
    let passport = number.len() == 9 && number.starts_with(PASSPORT_LETTERS) && number[1..].bytes().all(|b| b.is_ascii_digit());
    (passport && line.len() >= MRZ_LENGTH && line.contains("<<")).then(|| at + line.len())
}

fn passport_at(chars: &[Ch], at: usize, named: bool) -> Option<Vec<usize>> {
    let mut positions = Vec::new();
    let mut shape = String::new();
    let mut cursor = at;
    while let Some(ch) = chars.get(cursor) {
        if ch.c.is_ascii_alphanumeric() {
            positions.push(cursor);
            shape.push(ch.c.to_ascii_uppercase());
        } else {
            let between = chars[cursor - 1].c.is_ascii_digit();
            let parts = ch.c == ' ' || named && between && matches!(ch.c, '-' | '\n');
            if !parts || positions.len() > 9 || !chars.get(cursor + 1).is_some_and(|next| next.c.is_ascii_digit()) {
                break;
            }
        }
        cursor += 1;
    }
    let letters = shape.chars().take_while(char::is_ascii_alphabetic).count();
    let digits: Vec<char> = shape.chars().skip(letters).collect();
    let numeric = digits.iter().all(char::is_ascii_digit);
    let bare = letters == 1 && chars[at].c.is_ascii_uppercase() && shape.starts_with(PASSPORT_LETTERS);
    let plain = bare && numeric && digits.len() == 8 && !date(&digits);
    let mixed = bare && digits.len() == 8 && digits[3].is_ascii_uppercase() && digits.iter().enumerate().all(|(i, c)| i == 3 || c.is_ascii_digit());
    let lettered = (1..=2).contains(&letters) && (7..=8).contains(&digits.len());
    let tail = at >= 2 && matches!(chars[at - 1].c, ' ' | '-' | '\n') && chars[at - 2].c.is_ascii_digit();
    let digits_only = letters == 0 && digits.len() == 9 && !tail && !written_as_date(&chars[at..cursor]);
    let spoken = named && numeric && (lettered || digits_only);
    (plain || mixed || spoken).then_some(positions)
}
