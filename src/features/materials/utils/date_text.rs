use crate::features::materials::constants::SOON_DAYS;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::{clock_text_in, month_day_in, Local};

pub(super) fn deadline_label(language: &str, deadline: Option<Local>, now: &Local) -> String {
    let Some(deadline) = deadline else {
        return catalog_text(language, "bot.posting.always", &[]);
    };
    let left = now.zone.days_between(now, &deadline);
    let date = month_day_in(language, &deadline);
    if (0..=SOON_DAYS).contains(&left) {
        let left_text = left.to_string();
        match left {
            1 => catalog_text(language, "materials.deadline.soonOne", &[("date", &date), ("left", &left_text)]),
            0 => catalog_text(language, "materials.deadline.soonToday", &[("date", &date)]),
            _ => catalog_text(language, "materials.deadline.soon", &[("date", &date), ("left", &left_text)]),
        }
    } else {
        catalog_text(language, "materials.deadline.date", &[("date", &date)])
    }
}

pub(super) fn month_day_of(language: &str, iso: &str, now: &Local) -> Option<String> {
    now.zone.parse(iso).map(|d| month_day_in(language, &d))
}

pub(super) fn day_text(language: &str, iso: &str, now: &Local) -> String {
    month_day_of(language, iso, now).unwrap_or_default()
}

pub(super) fn edited(language: &str, iso: &str, now: &Local) -> Option<String> {
    now.zone
        .parse(iso)
        .map(|d| format!("{} {}", month_day_in(language, &d), clock_text_in(language, &d)))
}

pub(super) fn deadline_fact(language: &str, deadline: &Option<String>, closed: bool, now: &Local) -> String {
    let Some(deadline) = deadline.as_deref().and_then(|d| now.zone.day_of(d)) else {
        return catalog_text(language, "bot.posting.always", &[]);
    };
    let left = now.zone.days_between(now, &deadline);
    let date = month_day_in(language, &deadline);
    if closed || left < 0 {
        catalog_text(language, "materials.deadline.closedFact", &[("date", &date)])
    } else {
        let left_text = left.to_string();
        match left {
            1 => catalog_text(language, "materials.deadline.factOne", &[("date", &date), ("left", &left_text)]),
            0 => catalog_text(language, "materials.deadline.factToday", &[("date", &date)]),
            _ => catalog_text(language, "materials.deadline.fact", &[("date", &date), ("left", &left_text)]),
        }
    }
}
