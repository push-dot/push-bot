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

const fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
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
        let (year, month) = (year + i64::from(month.saturating_sub(1) / 12), (month.max(1) - 1) % 12 + 1);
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
            Some((y, m, d)) => Some(self.date(y, m, d)),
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

fn offset_of(zone: &str) -> Option<Option<i32>> {
    if zone.is_empty() {
        return Some(None);
    }
    if zone == "Z" {
        return Some(Some(0));
    }
    let sign = match zone.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (h, m) = zone[1..].split_once(':')?;
    let (h, m) = (digits(h, 2)?, digits(m, 2)?);
    (h <= 23 && m <= 59).then_some(Some(sign * (h * 60 + m) as i32))
}

fn parse_ms(iso: &str, zone: Zone) -> Option<f64> {
    let (date, time) = match iso.find(['T', ' ']) {
        Some(at) => (&iso[..at], Some(&iso[at + 1..])),
        None => (iso, None),
    };
    let mut fields = date.split('-');
    let year = i64::from(digits(fields.next()?, 4)?);
    let month = fields.next().map_or(Some(1), |m| digits(m, 2))?;
    let day = fields.next().map_or(Some(1), |d| digits(d, 2))?;
    if fields.next().is_some() || !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    let days = days_from_civil(year, month, day) as f64 * DAY_MS;
    let Some(time) = time else { return Some(days) };
    let split = time.find(['Z', '+', '-']).unwrap_or(time.len());
    let offset = offset_of(&time[split..])?;
    let (clock, fraction) = time[..split].split_once('.').map_or((&time[..split], None), |(c, f)| (c, Some(f)));
    let mut hms = clock.split(':');
    let hour = digits(hms.next()?, 2)?;
    let minute = digits(hms.next()?, 2)?;
    let second = hms.next().map_or(Some(0), |s| digits(s, 2))?;
    let ms = match fraction {
        Some(f) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => format!("{f:0<3}")[..3].parse::<u32>().ok()?,
        Some(_) => return None,
        None => 0,
    };
    if hms.next().is_some() || hour > 24 || minute > 59 || second > 59 || (hour == 24 && (minute, second, ms) != (0, 0, 0)) {
        return None;
    }
    let in_day = f64::from(((hour * 60 + minute) * 60 + second) * 1000 + ms);
    let offset_min = offset.unwrap_or(zone.offset_min);
    Some(days + in_day - f64::from(offset_min) * MINUTE_MS)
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
        for bad in ["", "soon", "2026-13-01", "2026-02-30", "2026-11-09T25:00Z", "2026-11-09T12:00+9"] {
            assert_eq!(KST.parse(bad), None, "{bad}");
        }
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
