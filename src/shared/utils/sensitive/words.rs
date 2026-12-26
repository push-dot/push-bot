use super::fold::Ch;
use super::Kind;
use crate::shared::utils::time::Zone;

const NEAR: usize = 12;
const FAR: usize = 40;
const PASSPORT_LETTERS: [char; 5] = ['M', 'S', 'R', 'O', 'D'];
const MRZ_LENGTH: usize = 28;

pub struct Before {
    text: Vec<char>,
}

impl Before {
    pub fn of(chars: &[Ch], start: usize) -> Before {
        Before {
            text: chars[start.saturating_sub(FAR)..start].iter().map(|ch| ch.c.to_ascii_lowercase()).collect(),
        }
    }

    pub fn within(&self, reach: usize, words: &[&str]) -> bool {
        words.iter().any(|word| {
            let word: Vec<char> = word.chars().collect();
            let size = word.len();
            let found = self.text.windows(size).rposition(|window| window == word);
            found.is_some_and(|at| self.text.len() - (at + size) <= reach)
        })
    }

    pub fn has(&self, words: &[&str]) -> bool {
        self.within(NEAR, words)
    }

    pub fn ends_with(&self, word: &str) -> bool {
        let end = self.text.len() - usize::from(self.text.last() == Some(&' '));
        let text: String = self.text[..end].iter().collect();
        text.ends_with(word)
    }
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

pub fn codes(chars: &[Ch], hide: &mut [bool], found: &mut Vec<Kind>) {
    for word in ["cvc", "cvc2", "cvv"] {
        for end in after_word(chars, word) {
            let at = skip(chars, end, " :=번호는은\n");
            let size = take_digits(chars, at, 5);
            if (3..=4).contains(&size) {
                hide[at..at + size].fill(true);
                found.push(Kind::CardCode);
            }
        }
    }
    for word in ["유효기간", "valid thru"] {
        for end in after_word(chars, word) {
            expiry(chars, skip(chars, end, " :=\n"), hide, found);
        }
    }
}

fn expiry(chars: &[Ch], at: usize, hide: &mut [bool], found: &mut Vec<Kind>) {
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
    let whole = first == 4 || (second > at + 2 && (size == 2 || size == 4));
    let next = chars.get(second + size).map(|ch| ch.c);
    if !(1..=12).contains(&month) || !whole || next == Some('-') {
        return;
    }
    hide[at..at + first].fill(true);
    hide[second..second + size].fill(true);
    found.push(Kind::CardCode);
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

pub fn passports(chars: &[Ch], hide: &mut [bool], found: &mut Vec<Kind>) {
    let mut at = 0;
    while at < chars.len() {
        let joined = at > 0 && chars[at - 1].c.is_ascii_alphanumeric();
        if joined || !chars[at].c.is_ascii_alphabetic() && !chars[at].c.is_ascii_digit() {
            at += 1;
            continue;
        }
        if let Some(line) = machine_line(chars, at) {
            hide[at + 1..line].fill(true);
            found.push(Kind::Passport);
            at = line;
            continue;
        }
        if let Some(positions) = passport_at(chars, at) {
            for &position in &positions[1..] {
                hide[position] = true;
            }
            found.push(Kind::Passport);
            at = positions[positions.len() - 1] + 1;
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

fn passport_at(chars: &[Ch], at: usize) -> Option<Vec<usize>> {
    let named = Before::of(chars, at).has(&["여권", "passport"]);
    let mut positions = Vec::new();
    let mut shape = String::new();
    let mut cursor = at;
    while let Some(ch) = chars.get(cursor) {
        if ch.c.is_ascii_alphanumeric() {
            positions.push(cursor);
            shape.push(ch.c.to_ascii_uppercase());
        } else if ch.c != ' ' || positions.len() > 9 || !chars.get(cursor + 1).is_some_and(|next| next.c.is_ascii_digit()) {
            break;
        }
        cursor += 1;
    }
    let letters = shape.chars().take_while(char::is_ascii_alphabetic).count();
    let digits: Vec<char> = shape.chars().skip(letters).collect();
    let numeric = digits.iter().all(char::is_ascii_digit);
    let bare = letters == 1 && shape.starts_with(PASSPORT_LETTERS);
    let plain = bare && numeric && digits.len() == 8 && !date(&digits);
    let mixed = bare && digits.len() == 8 && digits[3].is_ascii_uppercase() && digits.iter().enumerate().all(|(i, c)| i == 3 || c.is_ascii_digit());
    let spoken = named && numeric && ((1..=2).contains(&letters) && (7..=8).contains(&digits.len()) || letters == 0 && digits.len() == 9);
    (plain || mixed || spoken).then_some(positions)
}
