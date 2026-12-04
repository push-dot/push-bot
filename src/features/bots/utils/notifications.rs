use crate::features::auth::{path_of, target_destination, Destination};
use crate::features::bots::constants::{AM, COUNT, DAY, DEADLINE_TITLE, GROUPS, HOURS_AGO, MINUTES_AGO, NOW, PM, UNREAD_PREFIX, YESTERDAY};
use crate::shared::api::contract::AppNotification;
use crate::shared::utils::constants::MINUTE_MS;
use crate::shared::utils::text::keep_hangul_words;
use crate::shared::utils::time::Local;

const WEEK_DAYS: i64 = 7;
const RELATIVE_HOURS_UNTIL_MIN: f64 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    Posting,
    Route,
    None,
}

impl TargetKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            TargetKind::Posting => "posting",
            TargetKind::Route => "route",
            TargetKind::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationRow {
    pub id: String,
    pub group: String,
    pub group_start: bool,
    pub title: String,
    pub body: String,
    pub time: String,
    pub unread: bool,
    pub a11y: String,
    pub target_kind: TargetKind,
    pub target_id: String,
    pub path: String,
}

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

fn group_of(iso: &str, now: &Local) -> &'static str {
    match now.zone.parse(iso).map(|t| now.zone.days_between(&t, now)) {
        Some(0) => GROUPS[0],
        Some(days) if days < WEEK_DAYS => GROUPS[1],
        _ => GROUPS[2],
    }
}

pub fn notification_rows(items: &[AppNotification], now: &Local) -> Vec<NotificationRow> {
    GROUPS
        .iter()
        .flat_map(|group| {
            items.iter().filter(|n| group_of(&n.created_at, now) == *group).enumerate().map(move |(i, n)| {
                let title = if n.notification_type == "DEADLINE" {
                    DEADLINE_TITLE
                } else {
                    n.title.as_str()
                };
                let time = time_label(&n.created_at, now);
                let unread = n.read_at.as_deref().is_none_or(str::is_empty);
                let dest = target_destination(&n.target.kind, &n.target.id);
                NotificationRow {
                    id: n.id.clone(),
                    group: group.to_string(),
                    group_start: i == 0,
                    title: keep_hangul_words(title),
                    body: keep_hangul_words(&n.body),
                    a11y: format!("{}{title}, {}, {time}", if unread { UNREAD_PREFIX } else { "" }, n.body),
                    time,
                    unread,
                    target_kind: match dest {
                        Destination::Posting { .. } => TargetKind::Posting,
                        Destination::None => TargetKind::None,
                        _ => TargetKind::Route,
                    },
                    target_id: match &dest {
                        Destination::Posting { id } => id.clone(),
                        _ => String::new(),
                    },
                    path: path_of(&dest),
                }
            })
        })
        .collect()
}

pub fn unread_count(items: &[AppNotification]) -> usize {
    items.iter().filter(|n| n.read_at.as_deref().is_none_or(str::is_empty)).count()
}

pub fn bell_label(unread: usize) -> String {
    if unread == 0 {
        "알림".into()
    } else {
        format!("알림 {unread}{COUNT}")
    }
}
