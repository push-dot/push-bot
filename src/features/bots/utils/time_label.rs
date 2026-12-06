use crate::features::bots::constants::{AM, DAY, HOURS_AGO, MINUTES_AGO, NOW, PM, YESTERDAY};
use crate::shared::utils::constants::MINUTE_MS;
use crate::shared::utils::time::Local;

const RELATIVE_HOURS_UNTIL_MIN: f64 = 180.0;

pub fn time_label(iso: &str, now: &Local) -> String {
    let Some(t) = now.zone.parse(iso) else { return String::new() };
    let min = ((now.ms - t.ms) / MINUTE_MS).floor();
    match now.zone.days_between(&t, now) {
        0 if min < 1.0 => NOW.into(),
        0 if min < 60.0 => format!("{min}{MINUTES_AGO}"),
        0 if min < RELATIVE_HOURS_UNTIL_MIN => format!("{}{HOURS_AGO}", (min / 60.0).floor()),
        0 => {
            let half = if t.hour < 12 { AM } else { PM };
            let hour = if t.hour % 12 == 0 { 12 } else { t.hour % 12 };
            format!("{half} {hour}:{:02}", t.minute)
        }
        1 => YESTERDAY.into(),
        _ => format!("{}월 {}{DAY}", t.month, t.day),
    }
}
