use super::fold::Ch;
use super::stays;
use super::words::Before;
use super::Kind;
use crate::shared::utils::time::Zone;

const GAP_CHARS: usize = 5;
const REGIONS: [&str; 17] = [
    "서울", "부산", "대구", "인천", "광주", "대전", "울산", "경기", "강원", "충북", "충남", "전북", "전남", "경북", "경남", "제주", "세종",
];
const COMPANY_KINDS: [&str; 8] = ["11", "12", "13", "14", "15", "21", "22", "31"];

struct Group {
    start: usize,
    end: usize,
}

struct Slice<'a> {
    chars: &'a [Ch],
    groups: &'a [Group],
}

struct Hit {
    kind: Kind,
    keep_head: usize,
    keep_tail: usize,
}

impl Slice<'_> {
    fn digits(&self) -> Vec<usize> {
        self.groups.iter().flat_map(|g| g.start..g.end).collect()
    }

    fn text(&self) -> String {
        self.digits().iter().map(|&at| self.chars[at].c).collect()
    }

    fn lens(&self) -> Vec<usize> {
        self.groups.iter().map(|g| g.end - g.start).collect()
    }

    fn hyphenated(&self) -> bool {
        self.groups.len() > 1 && self.groups.windows(2).all(|pair| gap(self.chars, &pair[0], &pair[1]) == "-")
    }
}

fn gap(chars: &[Ch], a: &Group, b: &Group) -> String {
    chars[a.end..b.start].iter().map(|ch| ch.c).collect()
}

fn joins(chars: &[Ch], a: &Group, b: &Group) -> bool {
    b.start - a.end <= GAP_CHARS && chars[a.end..b.start].iter().all(|ch| matches!(ch.c, ' ' | '-' | '|' | '\n'))
}

fn groups(chars: &[Ch]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for (at, ch) in chars.iter().enumerate() {
        if !ch.c.is_ascii_digit() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.end == at => last.end += 1,
            _ => out.push(Group { start: at, end: at + 1 }),
        }
    }
    out
}

fn tied(chars: &[Ch], all: &[Group], from: usize, to: usize) -> bool {
    let before = from > 0 && gap(chars, &all[from - 1], &all[from]) == "-";
    let after = to + 1 < all.len() && gap(chars, &all[to], &all[to + 1]) == "-";
    before || after
}

pub fn scan(chars: &[Ch], now_ms: f64, hide: &mut [bool], found: &mut Vec<Kind>) {
    let all = groups(chars);
    let mut from = 0;
    while from < all.len() {
        let mut last = from;
        let mut size = all[from].end - all[from].start;
        while last + 1 < all.len() && joins(chars, &all[last], &all[last + 1]) && size < 16 {
            last += 1;
            size += all[last].end - all[last].start;
        }
        let stays = (from..=last)
            .rev()
            .find(|&to| !tied(chars, &all, from, to) && stays::dates_or_phone(&chars[all[from].start..all[to].end]));
        if let Some(to) = stays {
            from = to + 1;
            continue;
        }
        let hit = (from..=last).rev().find_map(|to| {
            let slice = Slice {
                chars,
                groups: &all[from..=to],
            };
            let hit = (!tied(chars, &all, from, to)).then(|| kind_of(&slice, now_ms))??;
            Some((to, slice.digits(), hit))
        });
        let Some((to, digits, hit)) = hit else {
            from += 1;
            continue;
        };
        for &at in &digits[hit.keep_head..digits.len() - hit.keep_tail] {
            hide[at] = true;
        }
        found.push(hit.kind);
        from = to + 1;
    }
}

fn kind_of(slice: &Slice, now_ms: f64) -> Option<Hit> {
    let digits = slice.text();
    let len = digits.len();
    let start = slice.groups[0].start;
    let end = slice.groups[slice.groups.len() - 1].end;
    let before = Before::of(slice.chars, start);
    let hit = |kind, keep_head, keep_tail| Some(Hit { kind, keep_head, keep_tail });

    if len == 7 && slice.groups.len() == 1 && before.has(&["뒷자리"]) && before.within(30, &["주민", "외국인"]) {
        return hit(Kind::Resident, 1, 0);
    }
    let resident = len == 13 && resident_shape(&slice.lens());
    if resident && before.has(&["주민", "외국인", "resident", "rrn"]) {
        return hit(Kind::Resident, 7, 0);
    }
    let plus = start > 0 && slice.chars[start - 1].c == '+';
    if (10..=16).contains(&len)
        && !plus
        && !stays::company_number(&slice.chars[start..end])
        && account_words(slice.chars, start, end, &before, slice.hyphenated())
        && !phone(&digits)
        && !amount(slice.chars, end)
    {
        return hit(Kind::Account, 0, 3);
    }
    if (10..=11).contains(&len) && before.has(&["건강보험"]) {
        return hit(Kind::HealthInsurance, 0, 0);
    }
    if len == 12 && slice.lens() == [2, 2, 6, 2] {
        return hit(Kind::DriverLicence, 2, 0);
    }
    if len == 10 && slice.lens() == [2, 6, 2] && region_before(slice.chars, start) {
        return hit(Kind::DriverLicence, 0, 0);
    }
    if len == 12 && before.has(&["운전면허", "면허증", "driver"]) {
        return hit(Kind::DriverLicence, 2, 0);
    }
    if (14..=16).contains(&len) && card_shape(&slice.lens()) {
        let named = before.has(&["카드", "card"]);
        let issued = !digits.starts_with(['0', '1', '7', '8']);
        if named || (issued && luhn(&digits)) || domestic_card(&digits, slice) {
            return hit(Kind::Card, 0, 4);
        }
    }
    (resident && born(&digits, now_ms) && !company(&digits)).then_some(Hit {
        kind: Kind::Resident,
        keep_head: 7,
        keep_tail: 0,
    })
}

fn resident_shape(lens: &[usize]) -> bool {
    if lens == [13] || lens.iter().all(|&len| len == 1) {
        return true;
    }
    let back = match lens {
        [6, rest @ ..] | [2, 2, 2, rest @ ..] => rest,
        _ => return false,
    };
    (1..=2).contains(&back.len()) && back.iter().sum::<usize>() == 7
}

fn card_shape(lens: &[usize]) -> bool {
    lens.len() == 1 || lens.iter().all(|&len| len == 1) || matches!(lens, [4, 4, 4, 4] | [4, 6, 5] | [4, 6, 4])
}

fn domestic_card(digits: &str, slice: &Slice) -> bool {
    let blank_or_hyphen = |ch: &Ch| matches!(ch.raw, ' ' | '-' | '\u{00A0}' | '\u{3000}' | '\u{FF0D}');
    let parted = |pair: &[Group]| matches!(&slice.chars[pair[0].end..pair[1].start], [only] if blank_or_hyphen(only));
    digits.starts_with('9') && slice.lens() == [4, 4, 4, 4] && slice.groups.windows(2).all(parted)
}

fn born(digits: &str, now_ms: f64) -> bool {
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

fn company(digits: &str) -> bool {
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

fn phone(digits: &str) -> bool {
    digits.starts_with('0') && digits.len() <= 11
}

fn amount(chars: &[Ch], end: usize) -> bool {
    chars.get(end).is_some_and(|ch| ch.c == '원')
}

fn account_words(chars: &[Ch], start: usize, end: usize, before: &Before, hyphenated: bool) -> bool {
    const WORDS: [&str; 4] = ["계좌", "account", "은행", "뱅크"];
    const SHORT: [&str; 7] = ["국민", "신한", "농협", "하나", "우리", "기업", "우체국"];
    if before.has(&WORDS) || (hyphenated && SHORT.iter().any(|name| before.ends_with(name))) {
        return true;
    }
    let after: String = chars[end..]
        .iter()
        .take_while(|ch| ch.c != '\n' && !ch.c.is_ascii_digit())
        .take(12)
        .map(|ch| ch.c)
        .collect();
    !start.eq(&end) && WORDS.iter().any(|word| after.to_lowercase().contains(word))
}

fn region_before(chars: &[Ch], start: usize) -> bool {
    let head: String = chars[..start]
        .iter()
        .rev()
        .skip_while(|ch| matches!(ch.c, ' ' | '-'))
        .take(2)
        .map(|ch| ch.c)
        .collect();
    let name: String = head.chars().rev().collect();
    REGIONS.contains(&name.as_str())
}
