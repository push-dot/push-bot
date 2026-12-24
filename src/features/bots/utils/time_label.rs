use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::MINUTE_MS;
use crate::shared::utils::time::Local;

const RELATIVE_HOURS_UNTIL_MIN: f64 = 180.0;

pub fn time_label(language: &str, iso: &str, now: &Local) -> String {
    let Some(t) = now.zone.parse(iso) else { return String::new() };
    let min = ((now.ms - t.ms) / MINUTE_MS).floor();
    match now.zone.days_between(&t, now) {
        0 if min < 1.0 => catalog_text(language, "bot.time.now", &[]),
        0 if min < 60.0 => {
            let min = min.to_string();
            catalog_text(language, "bot.time.minutesAgo", &[("n", &min)])
        }
        0 if min < RELATIVE_HOURS_UNTIL_MIN => {
            let hours = (min / 60.0).floor().to_string();
            catalog_text(language, "bot.time.hoursAgo", &[("n", &hours)])
        }
        0 => {
            let half = if t.hour < 12 {
                catalog_text(language, "bot.time.am", &[])
            } else {
                catalog_text(language, "bot.time.pm", &[])
            };
            let hour = if t.hour % 12 == 0 { 12 } else { t.hour % 12 };
            format!("{half} {hour}:{:02}", t.minute)
        }
        1 => catalog_text(language, "bot.time.yesterday", &[]),
        _ => {
            let month = t.month.to_string();
            let day = t.day.to_string();
            catalog_text(language, "bot.time.monthDay", &[("m", &month), ("d", &day)])
        }
    }
}
