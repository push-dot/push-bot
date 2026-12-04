use super::palette::{color_of, palette_of, Palette};
use crate::shared::api::contract::{self as c, BotColor, BotKind};
use crate::shared::utils::text::keep_hangul_words;
use crate::shared::utils::time::{Local, Zone};
use crate::features::bots::constants::{
    BOT_SUFFIX, DAY, FAILED_LINE, HOURS_AGO, LIVE_POLL_MS, MINUTES_AGO, MONTH, NOW, ROW_TIME_DAY_MS, ROW_TIME_HOUR_MS, ROW_TIME_MINUTE_MS, YESTERDAY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MascotState {
    Help,
    Done,
    Work,
    Think,
    Idle,
}

impl MascotState {
    pub fn as_str(self) -> &'static str {
        match self {
            MascotState::Help => "help",
            MascotState::Done => "done",
            MascotState::Work => "work",
            MascotState::Think => "think",
            MascotState::Idle => "idle",
        }
    }

    fn label(self) -> &'static str {
        match self {
            MascotState::Help => "확인 필요",
            MascotState::Done => "완료 안 읽음",
            MascotState::Work => "작업 중",
            MascotState::Think => "생각 중",
            MascotState::Idle => "대기",
        }
    }

    fn spoken(self) -> &'static str {
        match self {
            MascotState::Done => "완료, 안 읽음",
            other => other.label(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Activity {
    Idle,
    Queued { ahead: f64 },
    Thinking { label: Option<String> },
    Working { label: String },
    Waiting { card_title: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bot {
    pub id: String,
    pub kind: BotKind,
    pub name: String,
    pub color: Option<BotColor>,
    pub posting_id: Option<String>,
    pub muted: bool,
    pub revision: f64,
    pub last_activity_at: Local,
    pub last_preview: String,
    pub unread: bool,
    pub activity: Activity,
    pub failed: bool,
}

fn activity_of(a: Option<&c::BotActivity>, zone: Zone) -> Option<Activity> {
    let Some(a) = a else { return Some(Activity::Idle) };
    let since = match a {
        c::BotActivity::Queued { since, .. }
        | c::BotActivity::Thinking { since, .. }
        | c::BotActivity::Working { since, .. }
        | c::BotActivity::Waiting { since, .. } => since,
    };
    zone.parse(since)?;
    Some(match a {
        c::BotActivity::Queued { ahead, .. } => Activity::Queued { ahead: *ahead },
        c::BotActivity::Thinking { label, .. } => Activity::Thinking { label: label.clone() },
        c::BotActivity::Working { label, .. } => Activity::Working { label: label.clone() },
        c::BotActivity::Waiting { card_title, .. } => Activity::Waiting {
            card_title: card_title.clone(),
        },
    })
}

pub fn to_bot(dto: &c::Bot, zone: Zone) -> Option<Bot> {
    let last_activity_at = zone.parse(&dto.last_activity_at)?;
    let activity = activity_of(dto.activity.as_ref(), zone)?;
    Some(Bot {
        id: dto.id.clone(),
        kind: dto.kind,
        name: dto.display_name.clone(),
        color: match dto.kind {
            BotKind::Push => None,
            BotKind::Company => Some(color_of(dto.color)),
        },
        posting_id: dto.posting_id.clone(),
        muted: dto.notifications_muted,
        revision: dto.revision,
        last_activity_at,
        last_preview: dto.last_message.as_ref().map(|m| m.preview.clone()).unwrap_or_default(),
        unread: dto.unread,
        activity,
        failed: dto.outcome.as_ref().is_some_and(|o| o.kind == "failed"),
    })
}

pub fn to_bots(dtos: &[c::Bot], zone: Zone) -> Vec<Bot> {
    dtos.iter().filter_map(|dto| to_bot(dto, zone)).collect()
}

pub fn mascot_of(activity: &Activity, failed: bool, unread: bool) -> MascotState {
    match activity {
        Activity::Waiting { .. } => MascotState::Help,
        _ if failed => MascotState::Help,
        _ if unread => MascotState::Done,
        Activity::Working { .. } => MascotState::Work,
        Activity::Thinking { .. } | Activity::Queued { .. } => MascotState::Think,
        Activity::Idle => MascotState::Idle,
    }
}

fn line_of(bot: &Bot) -> String {
    match &bot.activity {
        Activity::Waiting { card_title } => card_title.clone(),
        Activity::Working { label } => label.clone(),
        Activity::Thinking { label: Some(label) } if !label.is_empty() => label.clone(),
        Activity::Idle if bot.failed => FAILED_LINE.into(),
        _ => bot.last_preview.clone(),
    }
}

pub fn row_time(at: &Local, now: &Local) -> String {
    let diff = (now.ms - at.ms).max(0.0);
    if diff < ROW_TIME_MINUTE_MS {
        return NOW.into();
    }
    if diff < ROW_TIME_HOUR_MS {
        return format!("{}{MINUTES_AGO}", (diff / ROW_TIME_MINUTE_MS).floor());
    }
    if diff < ROW_TIME_DAY_MS {
        return format!("{}{HOURS_AGO}", (diff / ROW_TIME_HOUR_MS).floor());
    }
    if diff < 2.0 * ROW_TIME_DAY_MS {
        return YESTERDAY.into();
    }
    if at.year == now.year {
        format!("{}{MONTH}{}{DAY}", at.month, at.day)
    } else {
        format!("{}. {}. {}.", at.year, at.month, at.day)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotRow {
    pub id: String,
    pub name: String,
    pub push: bool,
    pub mascot: MascotState,
    pub unread_dot: bool,
    pub read_mascot: MascotState,
    pub read_a11y: String,
    pub line: String,
    pub time: String,
    pub a11y: String,
    pub muted: bool,
    pub revision: f64,
    pub palette: Palette,
}

fn a11y_of(bot: &Bot, mascot: MascotState, line: &str, time: &str) -> String {
    if bot.kind == BotKind::Push {
        return format!("{}, {}", bot.name, mascot.label());
    }
    let name = format!("{}{BOT_SUFFIX}", bot.name);
    [name.as_str(), mascot.spoken(), line, time]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn bot_row(bot: &Bot, now: &Local) -> BotRow {
    let mascot = mascot_of(&bot.activity, bot.failed, bot.unread);
    let read_mascot = mascot_of(&bot.activity, bot.failed, false);
    let line = line_of(bot);
    let time = row_time(&bot.last_activity_at, now);
    BotRow {
        id: bot.id.clone(),
        name: bot.name.clone(),
        push: bot.kind == BotKind::Push,
        mascot,
        unread_dot: mascot == MascotState::Done,
        read_mascot,
        read_a11y: a11y_of(bot, read_mascot, &line, &time),
        a11y: a11y_of(bot, mascot, &line, &time),
        line: keep_hangul_words(&line),
        time,
        muted: bot.muted,
        revision: bot.revision,
        palette: palette_of(bot.color),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    pub push: Option<BotRow>,
    pub companies: Vec<BotRow>,
}

pub fn home_view(bots: &[Bot], now: &Local) -> HomeView {
    HomeView {
        push: bots.iter().find(|b| b.kind == BotKind::Push).map(|b| bot_row(b, now)),
        companies: bots.iter().filter(|b| b.kind != BotKind::Push).map(|b| bot_row(b, now)).collect(),
    }
}

pub fn poll_ms_of(bots: &[Bot]) -> Option<f64> {
    let running = |a: &Activity| matches!(a, Activity::Queued { .. } | Activity::Thinking { .. } | Activity::Working { .. });
    bots.iter().any(|b| running(&b.activity)).then_some(LIVE_POLL_MS)
}
