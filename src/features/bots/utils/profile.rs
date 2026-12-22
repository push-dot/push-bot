use super::bot::{to_bot, Bot};
use crate::shared::api::contract::{BotDetail, BotKind};
use crate::shared::utils::catalog::catalog_text;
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
}

pub fn allowed_line(language: &str, at: &Local, kind: &str) -> String {
    let month = at.month.to_string();
    let day = at.day.to_string();
    let day = catalog_text(language, "bot.allowed.date", &[("m", &month), ("d", &day)]);
    match kind {
        "posting" => format!("{day} · {}", catalog_text(language, "bot.site.posting", &[])),
        "company" => format!("{day} · {}", catalog_text(language, "bot.site.company", &[])),
        _ => day,
    }
}

pub fn to_profile(language: &str, dto: &BotDetail, zone: Zone) -> Option<Profile> {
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
                        line: allowed_line(language, &at, &s.kind),
                    })
                })
                .collect()
        }),
    })
}

pub fn deadline_value(language: &str, deadline: Option<&Local>) -> String {
    match deadline {
        Some(d) => {
            let month = d.month.to_string();
            let day = d.day.to_string();
            catalog_text(language, "bot.deadline.date", &[("m", &month), ("d", &day)])
        }
        None => catalog_text(language, "bot.posting.always", &[]),
    }
}

fn count_value(language: &str, count: f64) -> String {
    let count = count.to_string();
    catalog_text(language, "bot.count", &[("n", &count)])
}

pub fn profile_groups(language: &str, i: &ProfileGroupsInput) -> Vec<Vec<ProfileRow>> {
    let row = |id, label: String, value: String| ProfileRow { id, label, value };
    let mut facts = vec![];
    if i.has_posting {
        facts.push(row(
            ProfileRowId::Posting,
            catalog_text(language, "bot.profile.posting", &[]),
            deadline_value(language, i.deadline.as_ref()),
        ));
    }
    if let Some(score) = i.fit_score {
        facts.push(row(ProfileRowId::Fit, catalog_text(language, "bot.profile.fit", &[]), score.to_string()));
    }
    let mut docs = vec![];
    if let Some(count) = i.material_count {
        docs.push(row(
            ProfileRowId::Materials,
            catalog_text(language, "bot.profile.materials", &[]),
            count_value(language, count),
        ));
    }
    if i.allowed_count != 0.0 {
        let count = i.allowed_count.to_string();
        docs.push(row(
            ProfileRowId::Allowed,
            catalog_text(language, "bot.allowed.title", &[]),
            catalog_text(language, "bot.profile.allowedCount", &[("n", &count)]),
        ));
    }
    if i.kind == BotKind::Push && i.company_count != 0.0 {
        docs.push(row(
            ProfileRowId::Companies,
            catalog_text(language, "bot.profile.companies", &[]),
            count_value(language, i.company_count),
        ));
    }
    let mut prefs = vec![];
    if i.kind == BotKind::Company {
        prefs.push(row(ProfileRowId::Color, catalog_text(language, "bot.profile.color", &[]), String::new()));
    }
    prefs.push(row(ProfileRowId::Notify, catalog_text(language, "bot.profile.notify", &[]), String::new()));
    let mut groups: Vec<Vec<ProfileRow>> = [facts, docs, prefs].into_iter().filter(|g| !g.is_empty()).collect();
    if i.kind == BotKind::Company {
        groups.push(vec![row(
            ProfileRowId::Delete,
            catalog_text(language, "bot.profile.deleteRow", &[]),
            String::new(),
        )]);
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
