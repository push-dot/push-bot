use super::american;
use super::fold::{self, Ch};
use super::loose;
use super::stays;
use super::words;
use super::Kind;
use crate::shared::utils::time::Zone;

pub const CONTEXT: usize = 12;
const GAP_CHARS: usize = 5;
const CLOCK_REACH_MS: f64 = 400.0 * 86_400_000.0;
const COMPANY_KINDS: [&str; 8] = ["11", "12", "13", "14", "15", "21", "22", "31"];
const REGIONS: [&str; 17] = [
    "서울", "부산", "대구", "인천", "광주", "대전", "울산", "경기", "강원", "충북", "충남", "전북", "전남", "경북", "경남", "제주", "세종",
];
const SHORT_BANKS: [&str; 21] = [
    "국민",
    "신한",
    "하나",
    "우리",
    "기업",
    "농협",
    "수협",
    "신협",
    "새마을",
    "우체국",
    "씨티",
    "케이",
    "토스",
    "카카오",
    "부산",
    "대구",
    "광주",
    "전북",
    "경남",
    "제주",
    "산업",
];
pub const RESIDENT: [&str; 5] = ["주민", "외국인", "resident", "rrn", "jumin"];
const LICENCE: [&str; 3] = ["면허", "license", "licence"];
const CARD: [&str; 2] = ["카드", "card"];
const ACCOUNT: [&str; 6] = ["계좌", "통장", "account", "은행", "뱅크", "bank"];
pub const HEALTH: [&str; 4] = ["건강보험", "건강 보험", "insurance", "insured"];
pub const PASSPORT: [&str; 2] = ["여권", "passport"];
pub const MOBILE: [&str; 6] = ["010", "011", "016", "017", "018", "019"];
const ACCOUNT_GROUPS: usize = 8;
pub const RESIDENT_DIGITS: usize = 13;

pub struct Found {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    pub hide: Vec<usize>,
    pub near: usize,
}

#[derive(Clone, Copy)]
struct Group {
    start: usize,
    end: usize,
}

struct Text<'a> {
    chars: &'a [Ch],
    groups: Vec<Group>,
    now_ms: f64,
}

struct Span<'a> {
    text: &'a Text<'a>,
    from: usize,
    to: usize,
}

impl Text<'_> {
    fn gap(&self, after: usize) -> String {
        self.chars[self.groups[after].end..self.groups[after + 1].start].iter().map(|ch| ch.c).collect()
    }

    fn dashed_before(&self, group: usize) -> bool {
        group > 0 && self.gap(group - 1) == "-"
    }

    fn dashed_after(&self, group: usize) -> bool {
        group + 1 < self.groups.len() && self.gap(group) == "-"
    }

    fn runs(&self, joins: impl Fn(usize, &str) -> bool, accept: impl Fn(&Span) -> Option<Found>, out: &mut Vec<Found>) {
        let mut from = 0;
        while from < self.groups.len() {
            let mut to = from;
            while to + 1 < self.groups.len() && joins(from, &self.gap(to)) {
                to += 1;
            }
            out.extend((!self.dashed_before(from)).then(|| accept(&Span { text: self, from, to })).flatten());
            from = to + 1;
        }
    }

    fn scan(&self, limit: usize, joins: impl Fn(&str) -> bool, accept: impl Fn(&Span) -> Option<Found>, out: &mut Vec<Found>) {
        let mut from = 0;
        while from < self.groups.len() {
            let mut last = from;
            let mut size = self.groups[from].end - self.groups[from].start;
            while last + 1 < self.groups.len() && size < limit && joins(&self.gap(last)) {
                last += 1;
                size += self.groups[last].end - self.groups[last].start;
            }
            let found = (!self.dashed_before(from))
                .then(|| {
                    (from..=last)
                        .rev()
                        .filter(|&to| !self.dashed_after(to))
                        .find_map(|to| accept(&Span { text: self, from, to }).map(|found| (to, found)))
                })
                .flatten();
            match found {
                Some((to, found)) => {
                    out.push(found);
                    from = to + 1;
                }
                None => from += 1,
            }
        }
    }
}

impl Span<'_> {
    fn places(&self) -> Vec<usize> {
        self.text.groups[self.from..=self.to].iter().flat_map(|group| group.start..group.end).collect()
    }

    fn digits(&self) -> String {
        self.places().iter().map(|&at| self.text.chars[at].c).collect()
    }

    fn lens(&self) -> Vec<usize> {
        self.text.groups[self.from..=self.to].iter().map(|group| group.end - group.start).collect()
    }

    fn start(&self) -> usize {
        self.text.groups[self.from].start
    }

    fn end(&self) -> usize {
        self.text.groups[self.to].end
    }

    fn written(&self) -> &[Ch] {
        &self.text.chars[self.start()..self.end()]
    }

    fn gaps(&self) -> impl Iterator<Item = String> + '_ {
        (self.from..self.to).map(|after| self.text.gap(after))
    }

    fn near(&self, words: &[&str]) -> usize {
        words::nearest(&words::lead(self.text.chars, self.start()), words)
    }

    fn found(&self, kind: Kind, keep_head: usize, keep_tail: usize, near: usize) -> Option<Found> {
        let places = self.places();
        let hide = places[keep_head..places.len() - keep_tail].to_vec();
        Some(Found {
            kind,
            start: self.start(),
            end: self.end(),
            hide,
            near,
        })
    }
}

fn parted(gap: &str) -> bool {
    let blanks = |part: &str| part.chars().count() <= 4 && part.chars().all(|c| matches!(c, ' ' | '\n' | '|'));
    match gap.split_once('-') {
        Some((before, after)) => blanks(before) && blanks(after),
        None => blanks(gap),
    }
}

fn any_signs(gap: &str) -> bool {
    gap.chars().count() <= GAP_CHARS && !gap.chars().any(char::is_alphanumeric)
}

fn table(gap: &str) -> bool {
    gap.chars().count() <= GAP_CHARS && gap.chars().all(|c| matches!(c, ' ' | '-' | '|' | '\n'))
}

fn chained(gap: &str) -> bool {
    matches!(gap, "-" | "- " | "-\n" | "- \n" | " ")
}

fn resident_shape(span: &Span) -> bool {
    let lens = span.lens();
    let single = |count: usize| lens.len() >= count && lens[..count].iter().all(|&len| len == 1);
    let dated = lens.len() > 3 && lens[..3] == [2, 2, 2] && span.gaps().take(2).all(|gap| parted(&gap));
    lens[0] >= 6 || dated || single(6)
}

pub fn born(digits: &str, now_ms: f64) -> bool {
    let number = |from: usize| digits[from..from + 2].parse::<u32>().unwrap_or_default();
    let seventh = digits.as_bytes()[6];
    if !(b'1'..=b'8').contains(&seventh) {
        return false;
    }
    let century = if b"1256".contains(&seventh) { 1900 } else { 2000 };
    let year = century + i64::from(number(0));
    let day = Zone::new(0).date(year, number(2), number(4));
    day.year == year && day.month == number(2) && day.day == number(4) && day.ms <= now_ms && year >= Zone::new(0).at(now_ms).year - 100
}

pub fn company(digits: &str) -> bool {
    if !(digits >= "11" && digits < "29" && COMPANY_KINDS.contains(&&digits[4..6])) {
        return false;
    }
    let bytes = digits.as_bytes();
    let total: u32 = bytes[..12]
        .iter()
        .enumerate()
        .map(|(at, digit)| u32::from(digit - b'0') * (1 + at as u32 % 2))
        .sum();
    (total + u32::from(bytes[12] - b'0')) % 10 == 0
}

pub fn clock(digits: &str, now_ms: f64) -> bool {
    let value: f64 = digits.parse().unwrap_or_default();
    let millis = if digits.len() == 16 { value / 1000.0 } else { value };
    matches!(digits.len(), 13 | 16) && (millis - now_ms).abs() < CLOCK_REACH_MS
}

fn resident(span: &Span) -> Option<Found> {
    let digits = span.digits();
    let near = span.near(&RESIDENT);
    let named = near <= CONTEXT;
    if digits.len() != 13 || !(named || resident_shape(span)) {
        return None;
    }
    let joined = if named {
        span.gaps().all(|gap| any_signs(&gap))
    } else {
        span.gaps().all(|gap| parted(&gap))
    };
    let lens = span.lens();
    let spaced = |gap: Option<String>| gap.is_some_and(|gap| gap == " ");
    let longer = lens.starts_with(&[1, 1, 1])
        && (spaced((span.from > 0).then(|| span.text.gap(span.from - 1))) || spaced((span.to + 1 < span.text.groups.len()).then(|| span.text.gap(span.to))));
    let plain = born(&digits, span.text.now_ms) && !company(&digits) && !(lens == [13] && clock(&digits, span.text.now_ms));
    if !joined || longer || !(named || plain) {
        return None;
    }
    span.found(Kind::Resident, 7, 0, near)
}

fn back_half(span: &Span) -> Option<Found> {
    let digits = span.digits();
    let start = span.start();
    let before: String = span.text.chars[start.saturating_sub(40)..start]
        .iter()
        .map(|ch| ch.c.to_ascii_lowercase())
        .collect();
    let back = before.rfind("뒷자리").or_else(|| before.rfind("뒷 자리"))?;
    let (_, tail) = before[back..].split_once("자리")?;
    let close = tail.chars().count() <= 8 && !tail.contains(|c: char| c == '\n' || c.is_ascii_digit());
    if digits.len() != 7 || !(b'1'..=b'8').contains(&digits.as_bytes()[0]) || !close || !RESIDENT.iter().any(|word| before.contains(word)) {
        return None;
    }
    span.found(Kind::Resident, 1, 0, 0)
}

fn licence(span: &Span) -> Option<Found> {
    let lens = span.lens();
    let gaps = span.gaps().all(|gap| parted(&gap));
    let first: u32 = span.digits().get(..2).and_then(|pair| pair.parse().ok()).unwrap_or_default();
    if lens == [2, 2, 6, 2] && gaps && (11..=28).contains(&first) {
        return span.found(Kind::DriverLicence, 2, 0, span.near(&LICENCE));
    }
    if lens == [2, 6, 2] && gaps {
        let head: String = span.text.chars[..span.start()]
            .iter()
            .rev()
            .skip_while(|ch| matches!(ch.c, ' ' | '-'))
            .take(2)
            .map(|ch| ch.c)
            .collect();
        if REGIONS.contains(&head.chars().rev().collect::<String>().as_str()) {
            return span.found(Kind::DriverLicence, 0, 0, 0);
        }
    }
    let near = span.near(&LICENCE);
    if lens == [12] && near <= CONTEXT && !stays::dates_or_phone(span.written()) {
        return span.found(Kind::DriverLicence, 2, 0, near);
    }
    None
}

fn domestic_card(span: &Span) -> bool {
    span.digits().starts_with('9') && span.lens() == [4, 4, 4, 4] && span.gaps().all(|gap| matches!(gap.as_str(), " " | "-"))
}

fn card(span: &Span) -> Option<Found> {
    let lens = span.lens();
    let digits = span.digits();
    let shape = matches!(lens[..], [14..=16] | [4, 4, 4, 4] | [4, 6, 4] | [4, 6, 5]) || (lens.len() == 16 && lens.iter().all(|&len| len == 1));
    let plus = span.start() > 0 && span.text.chars[span.start() - 1].c == '+';
    if !shape || plus || !span.gaps().all(|gap| parted(&gap)) {
        return None;
    }
    let near = span.near(&CARD);
    let part = |from: usize| digits[from..from + 2].parse::<u32>().unwrap_or(99);
    let dated = digits.len() == 14
        && digits.starts_with("20")
        && (1..=12).contains(&part(4))
        && (1..=31).contains(&part(6))
        && part(8) <= 23
        && part(10) <= 59
        && part(12) <= 59;
    if near <= CONTEXT || domestic_card(span) || (luhn(&digits) && !dated && !clock(&digits, span.text.now_ms)) {
        return span.found(Kind::Card, 0, 4, near);
    }
    None
}

fn luhn(digits: &str) -> bool {
    let total: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(at, byte)| {
            let value = u32::from(byte - b'0') * (1 + at as u32 % 2);
            value / 10 + value % 10
        })
        .sum();
    total % 10 == 0
}

fn phone(written: &[Ch]) -> bool {
    let text: String = written.iter().map(|ch| ch.c).filter(|c| !matches!(c, ' ' | '\n')).collect();
    let parts: Vec<&str> = text.split('-').collect();
    let digits = parts.concat();
    let area =
        |head: &str| head == "02" || head == "070" || head == "080" || head.starts_with("050") || matches!(head.as_bytes(), [b'0', b'3'..=b'6', b'1'..=b'5']);
    let head = parts[0].len();
    let marks: Vec<usize> = parts
        .iter()
        .scan(0, |end, part| {
            *end += part.len();
            Some(*end)
        })
        .collect();
    let mobile = MOBILE.iter().any(|prefix| parts[0].starts_with(prefix))
        && (3..=4).any(|middle| digits.len() == 3 + middle + 4 && marks.iter().all(|&at| at == 3 || at == 3 + middle || at == digits.len()));
    mobile || parts.len() == 3 && head <= 4 && area(parts[0]) && (3..=4).contains(&parts[1].len()) && parts[2].len() == 4
}

fn health_phone(span: &Span) -> bool {
    let digits = span.digits();
    MOBILE.iter().any(|prefix| digits.starts_with(prefix)) || stays::dates_or_phone(span.written())
}

fn short_bank(lead: &str) -> bool {
    let trimmed = lead.trim_end_matches([' ', ':', '|', '\n']);
    lead.chars().count() - trimmed.chars().count() <= 3 && SHORT_BANKS.iter().any(|name| trimmed.ends_with(name))
}

fn account(span: &Span, hidden: &[bool]) -> Option<Found> {
    let digits = span.digits();
    let start = span.start();
    let lead = words::lead(span.text.chars, start);
    let mut near = words::nearest(&lead, &ACCOUNT);
    let plus = start > 0 && span.text.chars[start - 1].c == '+';
    let after: String = span.text.chars[span.end()..]
        .iter()
        .take(CONTEXT + 8)
        .map(|ch| ch.c.to_ascii_lowercase())
        .collect();
    let money = span.from == span.to && (after.starts_with('원') || after.starts_with(" 원"));
    if !(10..=16).contains(&digits.len()) || span.to - span.from >= ACCOUNT_GROUPS || plus || money {
        return None;
    }
    let written = span.written();
    if phone(written) || stays::dates_or_phone(written) || stays::company_number(written) {
        return None;
    }
    let raw: String = span.text.chars[start.saturating_sub(12)..start].iter().map(|ch| ch.c).collect();
    if near > CONTEXT && written.iter().any(|ch| ch.c == '-') && short_bank(&raw) {
        near = 0;
    }
    let said = [&RESIDENT[..], &PASSPORT, &LICENCE, &CARD, &HEALTH]
        .iter()
        .any(|words| words::nearest(&lead, words) <= CONTEXT);
    let other = said && span.places().iter().any(|&place| hidden[place]);
    if near > CONTEXT && !other {
        let line = after.split('\n').next().unwrap_or_default();
        if let Some(at) = ACCOUNT.iter().filter_map(|word| line.find(word).map(|at| line[..at].chars().count())).min() {
            near = at;
        }
    }
    if near > CONTEXT {
        return None;
    }
    span.found(Kind::Account, 0, 3, near)
}

fn health(span: &Span) -> Option<Found> {
    let near = span.near(&HEALTH);
    if span.digits().len() != 11 || near > CONTEXT || health_phone(span) {
        return None;
    }
    span.found(Kind::HealthInsurance, 0, 0, near)
}

fn settle(mut found: Vec<Found>, hide: &mut [bool], kinds: &mut Vec<Kind>) {
    found.sort_by_key(|find| (find.start, find.kind));
    let mut at = 0;
    while at < found.len() {
        let mut reach = found[at].end;
        let mut next = at + 1;
        while next < found.len() && found[next].start < reach {
            reach = reach.max(found[next].end);
            next += 1;
        }
        let group = &found[at..next];
        let widest = group.iter().rev().max_by_key(|find| find.hide.len());
        let named = group.iter().min_by_key(|find| (find.near, find.kind));
        if let (Some(widest), Some(named)) = (widest, named) {
            let residents = group
                .iter()
                .filter(|find| find.kind == Kind::Resident && (find.near <= CONTEXT || find.end - find.start > RESIDENT_DIGITS));
            residents.chain([widest]).flat_map(|find| &find.hide).for_each(|&place| hide[place] = true);
            kinds.push(named.kind);
        }
        at = next;
    }
}

fn finds(chars: &[Ch], now_ms: f64, found: &mut Vec<Found>) {
    let mut groups: Vec<Group> = Vec::new();
    for (at, ch) in chars.iter().enumerate() {
        if !ch.c.is_ascii_digit() {
            continue;
        }
        match groups.last_mut() {
            Some(last) if last.end == at => last.end += 1,
            _ => groups.push(Group { start: at, end: at + 1 }),
        }
    }
    let text = Text { chars, groups, now_ms };
    text.scan(13, any_signs, resident, found);
    loose::residents(chars, now_ms, found);
    loose::behind(chars, found);
    text.scan(7, parted, back_half, found);
    text.scan(12, parted, licence, found);
    text.scan(16, parted, card, found);
    text.runs(|_, gap| table(gap), health, found);
    words::passports(chars, found);
    words::codes(chars, found);
    american::numbers(chars, found);
    let mut hidden = vec![false; chars.len()];
    found.iter().flat_map(|find| &find.hide).for_each(|&place| hidden[place] = true);
    let after_account = |from: usize| words::nearest(&words::lead(chars, text.groups[from].start), &ACCOUNT) <= CONTEXT;
    text.runs(
        |from, gap| chained(gap) || after_account(from) && table(gap),
        |span| account(span, &hidden),
        found,
    );
}

pub fn scan(chars: &[Ch], now_ms: f64, hide: &mut [bool], kinds: &mut Vec<Kind>) {
    let mut found = Vec::new();
    finds(chars, now_ms, &mut found);
    if let Some(parted) = fold::parted(chars) {
        let mut beside = Vec::new();
        finds(&parted, now_ms, &mut beside);
        found.append(&mut beside);
    }
    settle(found, hide, kinds);
}
