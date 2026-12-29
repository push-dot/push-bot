use super::fold::Ch;
use super::numbers::{born, clock, company, Found, CONTEXT, HEALTH, MOBILE, PASSPORT, RESIDENT, RESIDENT_DIGITS};
use super::stays;
use super::words;
use super::Kind;

const RUN_SIGNS: usize = 8;
const RUN_PLACES: usize = 14;
const RUN_CHARS: usize = 130;
const PASSPORT_DIGITS: usize = 9;
const HEALTH_DIGITS: usize = 11;

pub(super) struct Run {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) places: Vec<usize>,
}

pub(super) fn loose(chars: &[Ch], least: usize) -> Vec<Run> {
    let digit = |at: usize| chars[at].c.is_ascii_digit();
    let sign = |c: char| matches!(c, ' ' | '\n' | '|' | '-' | '.' | '_' | '~' | '/');
    let mut runs = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if !digit(at) {
            at += 1;
            continue;
        }
        let start = at;
        let mut end = at + 1;
        let mut next = end;
        while next < chars.len() && next - end <= RUN_SIGNS {
            if digit(next) {
                end = next + 1;
            } else if !sign(chars[next].c) {
                break;
            }
            next += 1;
        }
        let places: Vec<usize> = (start..end.min(start + RUN_CHARS)).filter(|&place| digit(place)).take(RUN_PLACES).collect();
        if places.len() >= least {
            runs.push(Run { start, end, places });
        }
        at = end;
    }
    runs
}

struct DigitGroup {
    start: usize,
    end: usize,
}

fn digit_groups(chars: &[Ch]) -> Vec<DigitGroup> {
    let mut groups: Vec<DigitGroup> = Vec::new();
    for (at, ch) in chars.iter().enumerate() {
        if !ch.c.is_ascii_digit() {
            continue;
        }
        match groups.last_mut() {
            Some(last) if last.end == at => last.end += 1,
            _ => groups.push(DigitGroup { start: at, end: at + 1 }),
        }
    }
    groups
}

fn gap(chars: &[Ch], groups: &[DigitGroup], after: usize) -> String {
    chars[groups[after].end..groups[after + 1].start].iter().map(|ch| ch.c).collect()
}

fn blank_ends(chars: &[char], from: usize) -> Vec<usize> {
    let mut ends = vec![from];
    let mut at = from;
    while ends.len() <= 4 && at < chars.len() && matches!(chars[at], ' ' | '\n' | '\r' | '|') {
        at += 1;
        ends.push(at);
    }
    ends
}

fn short_dash(gap: &str) -> bool {
    let chars: Vec<char> = gap.chars().collect();
    for at in blank_ends(&chars, 0) {
        if chars.get(at) != Some(&'-') {
            continue;
        }
        let after = at + 1;
        if blank_ends(&chars, after).into_iter().any(|end| end == chars.len()) {
            return true;
        }
        for mid in blank_ends(&chars, after) {
            if chars.get(mid) != Some(&'-') {
                continue;
            }
            if blank_ends(&chars, mid + 1).into_iter().any(|end| end == chars.len()) {
                return true;
            }
        }
    }
    false
}

fn stops(chars: &[Ch], end: usize) -> bool {
    let digit = |at: usize| chars.get(at).is_some_and(|ch| ch.c.is_ascii_digit());
    !digit(end) && !(chars.get(end).is_some_and(|ch| ch.c == '-') && digit(end + 1))
}

fn prefixed(chars: &[Ch], now_ms: f64, found: &mut Vec<Found>) -> Vec<(usize, usize)> {
    let groups = digit_groups(chars);
    let mut ranges = Vec::new();
    let mut at = 0;
    while at + 2 < groups.len() {
        let head = groups[at].end - groups[at].start;
        let body = groups[at + 1].end - groups[at + 1].start;
        let tail = groups[at + 2].end - groups[at + 2].start;
        let start = groups[at + 1].start;
        let end = groups[at + 2].end;
        let open = groups[at].start == 0 || !chars[groups[at].start - 1].c.is_ascii_digit();
        let shaped = (1..=5).contains(&head)
            && body == 6
            && tail == 7
            && open
            && short_dash(&gap(chars, &groups, at))
            && short_dash(&gap(chars, &groups, at + 1))
            && stops(chars, end);
        if shaped {
            let digits: String = chars[start..end].iter().filter(|ch| ch.c.is_ascii_digit()).map(|ch| ch.c).collect();
            let plain = digits.len() == 13 && born(&digits, now_ms) && !company(&digits) && !(end - start == 13 && clock(&digits, now_ms));
            if plain {
                let places: Vec<usize> = (start..end).filter(|&place| chars[place].c.is_ascii_digit()).collect();
                found.push(Found {
                    kind: Kind::Resident,
                    start,
                    end,
                    hide: places[places.len() - 6..].to_vec(),
                    near: words::nearest(&words::lead(chars, start), &RESIDENT),
                });
                ranges.push((start, end));
                at += 3;
                continue;
            }
        }
        at += 1;
    }
    ranges
}

pub fn residents(chars: &[Ch], now_ms: f64, found: &mut Vec<Found>) {
    let prefixed = prefixed(chars, now_ms, found);
    for run in loose(chars, RESIDENT_DIGITS) {
        let loose_end = run.places[RESIDENT_DIGITS - 1] + 1;
        if prefixed.iter().any(|&(start, end)| run.start < end && start < loose_end) {
            continue;
        }
        let digits: String = run.places[..RESIDENT_DIGITS].iter().map(|&at| chars[at].c).collect();
        let near = words::nearest(&words::lead(chars, run.start), &RESIDENT);
        let plain = run.places.len() == RESIDENT_DIGITS && born(&digits, now_ms) && !company(&digits) && !clock(&digits, now_ms);
        if near <= CONTEXT || plain {
            found.push(Found {
                kind: Kind::Resident,
                start: run.start,
                end: run.places[RESIDENT_DIGITS - 1] + 1,
                hide: run.places[7..RESIDENT_DIGITS].to_vec(),
                near,
            });
        }
    }
}

pub fn behind(chars: &[Ch], found: &mut Vec<Found>) {
    let forms = [
        (Kind::Passport, &PASSPORT[..], PASSPORT_DIGITS, 1),
        (Kind::HealthInsurance, &HEALTH[..], HEALTH_DIGITS, 0),
    ];
    for (kind, said, count, keep) in forms {
        for run in loose(chars, count) {
            let near = words::nearest(&words::lead(chars, run.start), said);
            let written: Vec<Ch> = chars[run.start..run.end]
                .iter()
                .map(|&ch| Ch {
                    c: if matches!(ch.c, '.' | '_' | '~' | '/') { '-' } else { ch.c },
                    ..ch
                })
                .collect();
            let other = match kind {
                Kind::Passport => words::written_as_date(&written),
                _ => phone_digits(chars, &run.places) || stays::dates_or_phone(&written),
            };
            if run.places.len() == count && near <= CONTEXT && !other {
                found.push(Found {
                    kind,
                    start: run.start,
                    end: run.end,
                    hide: run.places[keep..].to_vec(),
                    near,
                });
            }
        }
    }
}

fn phone_digits(chars: &[Ch], places: &[usize]) -> bool {
    let digits: String = places.iter().map(|&at| chars[at].c).collect();
    let area = matches!(digits.as_bytes(), [b'0', b'2', ..] | [b'0', b'3'..=b'6', b'1'..=b'5', ..]);
    let known = area || ["070", "080", "050"].iter().chain(&MOBILE).any(|prefix| digits.starts_with(prefix));
    known && (10..=12).contains(&digits.len())
}
