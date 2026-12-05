use super::bot::{to_bot, Bot};
use crate::features::bots::constants::{
    ALLOWED_ROW, ALLOWED_TAIL, ALWAYS, COLOR_ROW, COMPANIES_ROW, COUNT, DAY, DEADLINE_TAIL, DELETE_ROW, FIT_LABEL, MATERIALS_LABEL, MONTH, NOTIFY_LABEL,
    POSTING_LABEL, SCHEDULES_ROW, SITE_COMPANY, SITE_POSTING,
};
use crate::shared::api::contract::{BotDetail, BotKind};
use crate::shared::utils::time::{Local, Zone};

#[derive(Debug, Clone, PartialEq)]
pub struct AllowedSiteRow {
    pub id: String,
    pub host: String,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfilePosting {
    pub id: String,
    pub title: String,
    pub deadline: Option<Local>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub bot: Bot,
    pub posting: Option<ProfilePosting>,
    pub fit_score: Option<f64>,
    pub material_count: Option<f64>,
    pub allowed_sites: Option<Vec<AllowedSiteRow>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileRowId {
    Posting,
    Fit,
    Materials,
    Allowed,
    Companies,
    Schedules,
    Color,
    Notify,
    Delete,
}

impl ProfileRowId {
    pub const fn as_str(self) -> &'static str {
        match self {
            ProfileRowId::Posting => "posting",
            ProfileRowId::Fit => "fit",
            ProfileRowId::Materials => "materials",
            ProfileRowId::Allowed => "allowed",
            ProfileRowId::Companies => "companies",
            ProfileRowId::Schedules => "schedules",
            ProfileRowId::Color => "color",
            ProfileRowId::Notify => "notify",
            ProfileRowId::Delete => "delete",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileRow {
    pub id: ProfileRowId,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileGroupsInput {
    pub kind: BotKind,
    pub has_posting: bool,
    pub deadline: Option<Local>,
    pub fit_score: Option<f64>,
    pub material_count: Option<f64>,
    pub company_count: f64,
    pub allowed_count: f64,
    pub schedule_count: Option<f64>,
}

pub fn allowed_line(at: &Local, kind: &str) -> String {
    let day = format!("{}{MONTH}{}{DAY}{ALLOWED_TAIL}", at.month, at.day);
    match kind {
        "posting" => format!("{day} · {SITE_POSTING}"),
        "company" => format!("{day} · {SITE_COMPANY}"),
        _ => day,
    }
}

pub fn to_profile(dto: &BotDetail, zone: Zone) -> Option<Profile> {
    let bot = to_bot(&dto.bot, zone)?;
    Some(Profile {
        bot,
        posting: dto.posting.as_ref().map(|p| ProfilePosting {
            id: p.id.clone(),
            title: p.title.clone(),
            deadline: p.deadline.as_deref().and_then(|d| zone.day_of(d)),
        }),
        fit_score: dto.fit.map(|f| f.score),
        material_count: dto.material_count,
        allowed_sites: dto.allowed_sites.as_ref().map(|sites| {
            sites
                .iter()
                .filter_map(|s| {
                    let at = zone.parse(&s.allowed_at)?;
                    Some(AllowedSiteRow {
                        id: s.id.clone(),
                        host: s.host.clone(),
                        line: allowed_line(&at, &s.kind),
                    })
                })
                .collect()
        }),
    })
}

pub fn deadline_value(deadline: Option<&Local>) -> String {
    match deadline {
        Some(d) => format!("{}{MONTH}{}{DAY}{DEADLINE_TAIL}", d.month, d.day),
        None => ALWAYS.into(),
    }
}

fn count_value(count: f64) -> String {
    format!("{count}{COUNT}")
}

pub fn profile_groups(i: &ProfileGroupsInput) -> Vec<Vec<ProfileRow>> {
    let row = |id, label: &str, value: String| ProfileRow {
        id,
        label: label.into(),
        value,
    };
    let mut facts = vec![];
    if i.has_posting {
        facts.push(row(ProfileRowId::Posting, POSTING_LABEL, deadline_value(i.deadline.as_ref())));
    }
    if let Some(score) = i.fit_score {
        facts.push(row(ProfileRowId::Fit, FIT_LABEL, score.to_string()));
    }
    let mut docs = vec![];
    if let Some(count) = i.material_count {
        docs.push(row(ProfileRowId::Materials, MATERIALS_LABEL, count_value(count)));
    }
    if i.allowed_count != 0.0 {
        docs.push(row(ProfileRowId::Allowed, ALLOWED_ROW, count_value(i.allowed_count)));
    }
    if i.kind == BotKind::Push && i.company_count != 0.0 {
        docs.push(row(ProfileRowId::Companies, COMPANIES_ROW, count_value(i.company_count)));
    }
    let mut prefs = vec![];
    if let Some(count) = i.schedule_count {
        prefs.push(row(ProfileRowId::Schedules, SCHEDULES_ROW, count_value(count)));
    }
    if i.kind == BotKind::Company {
        prefs.push(row(ProfileRowId::Color, COLOR_ROW, String::new()));
    }
    prefs.push(row(ProfileRowId::Notify, NOTIFY_LABEL, String::new()));
    let mut groups: Vec<Vec<ProfileRow>> = [facts, docs, prefs].into_iter().filter(|g| !g.is_empty()).collect();
    if i.kind == BotKind::Company {
        groups.push(vec![row(ProfileRowId::Delete, DELETE_ROW, String::new())]);
    }
    groups
}

pub fn company_names(bots: &[Bot]) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for bot in bots.iter().filter(|b| b.kind == BotKind::Company) {
        if !names.contains(&bot.name) {
            names.push(bot.name.clone());
        }
    }
    names
}
