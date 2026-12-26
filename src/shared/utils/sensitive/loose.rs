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

struct Run {
    start: usize,
    end: usize,
    places: Vec<usize>,
}

fn loose(chars: &[Ch], least: usize) -> Vec<Run> {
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

pub fn residents(chars: &[Ch], now_ms: f64, found: &mut Vec<Found>) {
    for run in loose(chars, RESIDENT_DIGITS) {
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
