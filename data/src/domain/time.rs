use super::constants::{DAY_MS, MINUTE_MS};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub offset_min: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Local {
    pub ms: f64,
    pub zone: Zone,
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub weekday: u32,
}

const fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

const fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, month, day)
}

impl Zone {
    pub const fn new(offset_min: i32) -> Zone {
        Zone { offset_min }
    }

    fn offset_ms(self) -> f64 {
        f64::from(self.offset_min) * MINUTE_MS
    }

    pub fn at(self, ms: f64) -> Local {
        let local = ms + self.offset_ms();
        let days = (local / DAY_MS).floor();
        let (year, month, day) = civil_from_days(days as i64);
        let in_day = (local - days * DAY_MS) as u64;
        Local {
            ms,
            zone: self,
            year,
            month,
            day,
            hour: (in_day / 3_600_000) as u32,
            minute: (in_day / 60_000 % 60) as u32,
            weekday: (days as i64 + 4).rem_euclid(7) as u32,
        }
    }

    pub fn date(self, year: i64, month: u32, day: u32) -> Local {
        let months = i64::from(month) - 1;
        let (year, month) = (year + months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
        let days = days_from_civil(year, month, 1) + i64::from(day) - 1;
        self.at(days as f64 * DAY_MS - self.offset_ms())
    }

    pub fn start_of_day(self, at: &Local) -> f64 {
        self.date(at.year, at.month, at.day).ms
    }

    pub fn days_between(self, from: &Local, to: &Local) -> i64 {
        ((self.start_of_day(to) - self.start_of_day(from)) / DAY_MS).round() as i64
    }

    pub fn parse(self, iso: &str) -> Option<Local> {
        parse_ms(iso, self).map(|ms| self.at(ms))
    }

    pub fn day_of(self, value: &str) -> Option<Local> {
        match date_only(value) {
            Some((y, m, d)) => Some(self.date(if (0..=99).contains(&y) { y + 1900 } else { y }, m, d)),
            None => self.parse(value),
        }
    }
}

fn digits(s: &str, n: usize) -> Option<u32> {
    (s.len() == n && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}

fn date_only(value: &str) -> Option<(i64, u32, u32)> {
    let mut parts = value.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some((i64::from(digits(y, 4)?), digits(m, 2)?, digits(d, 2)?))
}

fn number(s: &str) -> Option<u32> {
    (!s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn civil_ms(year: i64, month: u32, day: u32, clock: (u32, u32, u32, u32)) -> Option<f64> {
    let (hour, minute, second, ms) = clock;
    let valid = (1..=12).contains(&month) && (1..=31).contains(&day) && minute <= 59 && second <= 59;
    if !valid || hour > 24 || (hour == 24 && (minute, second, ms) != (0, 0, 0)) {
        return None;
    }
    let days = (days_from_civil(year, month, 1) + i64::from(day) - 1) as f64;
    Some(days * DAY_MS + f64::from(((hour * 60 + minute) * 60 + second) * 1000 + ms))
}

fn iso_offset(zone: &str) -> Option<Option<i32>> {
    match zone {
        "" => return Some(None),
        "Z" | "z" => return Some(Some(0)),
        _ => {}
    }
    let sign = match zone.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = &zone[1..];
    let (h, m) = match rest.split_once(':') {
        Some((h, m)) => (digits(h, 2)?, digits(m, 2)?),
        None => (digits(rest.get(..2)?, 2)?, digits(rest.get(2..)?, 2)?),
    };
    (h <= 23 && m <= 59).then_some(Some(sign * (h * 60 + m) as i32))
}

fn iso_clock(clock: &str) -> Option<(u32, u32, u32, u32)> {
    let (hms, fraction) = clock.split_once('.').map_or((clock, None), |(c, f)| (c, Some(f)));
    let mut parts = hms.split(':');
    let hour = digits(parts.next()?, 2)?;
    let minute = digits(parts.next()?, 2)?;
    let second = parts.next().map_or(Some(0), |s| digits(s, 2))?;
    let ms = match fraction {
        Some(f) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => format!("{f:0<3}")[..3].parse().ok()?,
        Some(_) => return None,
        None => 0,
    };
    parts.next().is_none().then_some((hour, minute, second, ms))
}

fn iso_ms(text: &str, zone: Zone) -> Option<f64> {
    let (date, time) = match text.find(['T', 't']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let (year, rest) = match date.as_bytes().first()? {
        sign @ (b'+' | b'-') => {
            let year = i64::from(digits(date.get(1..7)?, 6)?);
            (if *sign == b'-' { -year } else { year }, &date[7..])
        }
        _ => (i64::from(digits(date.get(..4)?, 4)?), &date[4..]),
    };
    let mut fields = rest.split('-').skip(1);
    if !rest.is_empty() && !rest.starts_with('-') {
        return None;
    }
    let month = fields.next().map_or(Some(1), |m| digits(m, 2))?;
    let day = fields.next().map_or(Some(1), |d| digits(d, 2))?;
    if fields.next().is_some() {
        return None;
    }
    let Some(time) = time else { return civil_ms(year, month, day, (0, 0, 0, 0)) };
    let split = time.find(['Z', 'z', '+', '-']).unwrap_or(time.len());
    let offset = iso_offset(&time[split..])?;
    let local = civil_ms(year, month, day, iso_clock(&time[..split])?)?;
    Some(local - f64::from(offset.unwrap_or(zone.offset_min)) * MINUTE_MS)
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

fn month_of(word: &str) -> Option<u32> {
    let lower = word.to_ascii_lowercase();
    MONTHS
        .iter()
        .position(|m| lower.len() >= 3 && m.starts_with(&lower[..3]) && lower.starts_with(m))
        .map(|i| i as u32 + 1)
}

fn legacy_offset(word: &str) -> Option<i32> {
    let upper = word.to_ascii_uppercase();
    let rest = upper.strip_prefix("GMT").or_else(|| upper.strip_prefix("UTC")).unwrap_or(&upper);
    if rest.is_empty() || rest == "Z" {
        return Some(0);
    }
    let sign = match rest.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = rest[1..].replace(':', "");
    let n = number(&digits)? as i32;
    let minutes = if digits.len() <= 2 { n * 60 } else { n / 100 * 60 + n % 100 };
    Some(sign * minutes)
}

fn legacy_ms(text: &str, zone: Zone) -> Option<f64> {
    let text = match text.find('(') {
        Some(at) if text.trim_end().ends_with(')') => &text[..at],
        _ => text,
    };
    let (mut year, mut month, mut day) = (None, None, None);
    let mut clock = (0, 0, 0, 0);
    let mut offset = None;
    for word in text.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()) {
        let lower = word.to_ascii_lowercase();
        if word.contains(':') && word.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
            let mut parts = word.split(':');
            let hour = number(parts.next()?)?;
            let minute = number(parts.next()?)?;
            let second = parts.next().map_or(Some(0), number)?;
            if parts.next().is_some() {
                return None;
            }
            clock = (hour, minute, second, 0);
        } else if word.contains(['-', '/']) && word.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
            let parts: Vec<u32> = word.split(['-', '/']).map(number).collect::<Option<_>>()?;
            match parts.as_slice() {
                [y, m, d] if word.find(['-', '/']) == Some(4) => (year, month, day) = (Some(i64::from(*y)), Some(*m), Some(*d)),
                [m, d, y] if word.contains('/') => (year, month, day) = (Some(i64::from(*y)), Some(*m), Some(*d)),
                _ => return None,
            }
        } else if let Some(m) = month_of(word) {
            month = Some(m);
        } else if WEEKDAYS.iter().any(|w| lower.starts_with(w)) && lower.chars().all(|c| c.is_ascii_alphabetic()) {
        } else if let Some(n) = number(word) {
            if n > 31 || word.len() >= 3 {
                year = Some(i64::from(n));
            } else if day.is_none() {
                day = Some(n);
            } else {
                year = Some(i64::from(n));
            }
        } else if let Some(o) =
            legacy_offset(word).filter(|_| lower.starts_with("gmt") || lower.starts_with("utc") || word.starts_with(['+', '-']) || lower == "z")
        {
            offset = Some(o);
        } else {
            return None;
        }
    }
    let local = civil_ms(year?, month?, day?, clock)?;
    Some(local - f64::from(offset.unwrap_or(zone.offset_min)) * MINUTE_MS)
}

fn parse_ms(text: &str, zone: Zone) -> Option<f64> {
    iso_ms(text, zone).or_else(|| legacy_ms(text, zone))
}

pub fn iso_string(ms: f64) -> String {
    let at = Zone::new(0).at(ms);
    let in_minute = (ms.rem_euclid(MINUTE_MS)) as u64;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        in_minute / 1000,
        in_minute % 1000
    )
}

pub fn month_day(at: &Local) -> String {
    format!("{}월 {}일", at.month, at.day)
}

pub fn clock_text(at: &Local) -> String {
    let half = if at.hour < 12 { "오전" } else { "오후" };
    let hour = if at.hour % 12 == 0 { 12 } else { at.hour % 12 };
    format!("{half} {hour}:{:02}", at.minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KST: Zone = Zone::new(540);
    const UTC: Zone = Zone::new(0);

    #[test]
    fn an_instant_reads_as_the_day_and_hour_of_its_zone() {
        let at = KST.parse("2026-11-08T15:30:00.000Z").unwrap();
        assert_eq!((at.year, at.month, at.day, at.hour, at.minute), (2026, 11, 9, 0, 30));
        assert_eq!(at.weekday, 1);
        let utc = UTC.parse("2026-11-08T15:30:00Z").unwrap();
        assert_eq!((utc.day, utc.hour, utc.weekday), (8, 15, 0));
    }

    #[test]
    fn a_date_only_value_is_utc_midnight_to_parse_and_a_local_day_to_day_of() {
        assert_eq!(KST.parse("2026-11-09").unwrap().hour, 9);
        let day = KST.day_of("2026-11-09").unwrap();
        assert_eq!((day.month, day.day, day.hour), (11, 9, 0));
    }

    #[test]
    fn a_time_without_a_zone_is_local_and_an_offset_is_its_own() {
        assert_eq!(KST.parse("2026-11-09T12:00").unwrap().hour, 12);
        assert_eq!(
            KST.parse("2026-11-09T12:00:00+09:00").unwrap().ms,
            UTC.parse("2026-11-09T03:00:00Z").unwrap().ms
        );
        assert_eq!(UTC.parse("2026-11-09T03:00:00.5Z").unwrap().ms % 1000.0, 500.0);
    }

    #[test]
    fn what_is_not_a_date_reads_as_none() {
        for bad in ["", "soon", "2026-13-01", "2026-11-09T25:00Z", "2026-11-09T12:00+9"] {
            assert_eq!(KST.parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_string_reads_as_date_parse_reads_it_in_bun_under_seoul_time() {
        let cases: [(&str, Option<f64>); 45] = [
            ("2026-11-25T21:26:38Z", Some(1795641998000.0)),
            ("2026-11-25T21:26:38.123Z", Some(1795641998123.0)),
            ("2026-11-25T21:26:38+09:00", Some(1795609598000.0)),
            ("2026-11-25T21:26:38+0900", Some(1795609598000.0)),
            ("2026-11-25T21:26:38+09", None),
            ("2026-11-25t21:26:38z", Some(1795641998000.0)),
            ("2026-11-25 21:26:38", Some(1795609598000.0)),
            ("2026-11-25T21:26", Some(1795609560000.0)),
            ("2026-11-25", Some(1795564800000.0)),
            ("2026-11", Some(1793491200000.0)),
            ("2026", Some(1767225600000.0)),
            ("2026-1-5", Some(1767538800000.0)),
            ("2026/11/25", Some(1795532400000.0)),
            ("2026/1/5 10:00", Some(1767574800000.0)),
            ("Tue, 25 Nov 2026 21:26:38 GMT", Some(1795641998000.0)),
            ("25 Nov 2026 21:26:38 GMT", Some(1795641998000.0)),
            ("Nov 25 2026", Some(1795532400000.0)),
            ("Nov 25, 2026 10:00:00", Some(1795568400000.0)),
            ("+002026-11-25T00:00:00Z", Some(1795564800000.0)),
            ("-000001-01-01T00:00:00Z", Some(-62198755200000.0)),
            ("2026-02-30T00:00:00Z", Some(1772409600000.0)),
            ("2026-02-30", Some(1772409600000.0)),
            ("2026-00-10", None),
            ("2026-13-01", None),
            ("0001-01-01", Some(-62135596800000.0)),
            ("0099-05-01", Some(-59032627200000.0)),
            ("2026-11-25T24:00:00Z", Some(1795651200000.0)),
            ("2026-11-25T25:00:00Z", None),
            ("2026-11-25T21:60:00Z", None),
            ("2026-11-25T21:26:38.1234567Z", Some(1795641998123.0)),
            ("2026-11-25T21:26:38,5Z", None),
            ("yesterday", None),
            ("now", None),
            ("", None),
            ("  2026-11-25  ", Some(1795532400000.0)),
            ("2026-11-25T21:26:38 GMT", None),
            ("2026-11-25T21:26:38 +0900", None),
            ("2026-11-25T21:26:38UTC", None),
            ("12/25/2026", Some(1798124400000.0)),
            ("Wed Dec 03 2026 12:00:00 GMT+0900 (Korean Standard Time)", Some(1796266800000.0)),
            ("2026-11-25T21:26:38.Z", None),
            ("2026-11-25T21:26:38+24:00", None),
            ("2026-11-25T21:26:38-05:30", Some(1795661798000.0)),
            ("20261125", None),
            ("2026-11-25T2126", None),
        ];
        for (text, ms) in cases {
            assert_eq!(KST.parse(text).map(|at| at.ms), ms, "{text:?}");
        }
    }

    #[test]
    fn a_date_only_value_rolls_as_the_js_date_constructor_does() {
        let day = |v: &str| KST.day_of(v).map(|d| (d.year, d.month, d.day));
        assert_eq!(day("2026-00-10"), Some((2025, 12, 10)));
        assert_eq!(day("2026-02-30"), Some((2026, 3, 2)));
        assert_eq!(day("0001-01-01"), Some((1901, 1, 1)));
        assert_eq!(day("2026-1-4"), Some((2026, 1, 4)));
    }

    #[test]
    fn days_between_counts_calendar_days_in_the_zone() {
        let from = KST.parse("2026-11-09T14:59:00Z").unwrap();
        let to = KST.parse("2026-11-09T15:00:00Z").unwrap();
        assert_eq!(KST.days_between(&from, &to), 1);
        assert_eq!(UTC.days_between(&UTC.at(from.ms), &UTC.at(to.ms)), 0);
    }

    #[test]
    fn a_date_past_the_month_rolls_over_as_a_js_date_does() {
        let end = KST.date(2026, 3, 0);
        assert_eq!((end.month, end.day), (2, 28));
        let rolled = KST.date(2026, 13, 1);
        assert_eq!((rolled.year, rolled.month), (2027, 1));
    }

    #[test]
    fn an_instant_writes_as_js_to_iso_string() {
        let ms = UTC.parse("2026-11-25T21:00:05.250Z").unwrap().ms;
        assert_eq!(iso_string(ms), "2026-11-25T21:00:05.250Z");
        assert_eq!(UTC.parse(&iso_string(ms)).unwrap().ms, ms);
    }

    #[test]
    fn times_read_as_korean_clock_text() {
        assert_eq!(clock_text(&KST.date(2026, 1, 2)), "오전 12:00");
        assert_eq!(clock_text(&KST.parse("2026-01-02T13:05").unwrap()), "오후 1:05");
        assert_eq!(month_day(&KST.date(2026, 1, 2)), "1월 2일");
    }
}
