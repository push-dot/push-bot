use super::fold::Ch;
use super::loose::{self, Run};
use super::numbers::{Found, CONTEXT};
use super::words;
use super::Kind;

mod shapes;
mod signs;

use shapes::{
    account_end, ein, expiry_at, is_ssn, licence_end, linked_value, medicare_at, member_end, parse_account, parse_licence, parse_member,
    routing_ok, ssn_shape,
};
use signs::{alnum_places, blocked_before, digit_places};

const SSN_PHRASES: [&str; 6] = ["social security", "socialsecurity", "taxpayer id", "taxpayerid", "사회보장", "사회 보장"];
const SSN_WORDS: [&str; 2] = ["ssn", "itin"];
const ROUTE_WORDS: [&str; 3] = ["routing", "aba", "rtn"];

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
