use super::bot::BotRow;
use super::palette::{palette_of, Palette};
use crate::shared::api::contract::BotColor;

#[derive(Debug, Clone, PartialEq)]
pub enum BotEdit {
    Patch { id: String, muted: Option<bool>, color: Option<BotColor> },
    Read { id: String },
    Delete { id: String },
}

impl BotEdit {
    fn id(&self) -> &str {
        match self {
            BotEdit::Patch { id, .. } | BotEdit::Read { id } | BotEdit::Delete { id } => id,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Existing {
    pub posting_id: String,
    pub bot_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeShown {
    pub push: BotRow,
    pub companies: Vec<BotRow>,
    pub company_names: Vec<String>,
    pub existing: Vec<Existing>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub host: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileShown {
    pub id: String,
    pub push: bool,
    pub muted: bool,
    pub color_name: String,
    pub palette: Palette,
    pub sites: Vec<Site>,
}

fn edit_row(row: &BotRow, edit: &BotEdit) -> BotRow {
    if row.id != edit.id() {
        return row.clone();
    }
    match edit {
        BotEdit::Patch { muted, color, .. } => BotRow {
            muted: muted.unwrap_or(row.muted),
            palette: match color {
                Some(color) if !row.push => palette_of(Some(*color)),
                _ => row.palette,
            },
            ..row.clone()
        },
        BotEdit::Read { .. } if row.unread_dot => BotRow {
            unread_dot: false,
            mascot: row.read_mascot,
            a11y: row.read_a11y.clone(),
            ..row.clone()
        },
        _ => row.clone(),
    }
}

pub fn edit_home(home: &HomeShown, edits: &[BotEdit]) -> HomeShown {
    edits.iter().fold(home.clone(), |shown, edit| {
        let companies: Vec<BotRow> = match edit {
            BotEdit::Delete { id } => shown.companies.iter().filter(|r| r.id != *id).cloned().collect(),
            _ => shown.companies.iter().map(|r| edit_row(r, edit)).collect(),
        };
        let (company_names, existing) = match edit {
            BotEdit::Delete { id } => {
                let mut names: Vec<String> = vec![];
                for row in &companies {
                    if !names.contains(&row.name) {
                        names.push(row.name.clone());
                    }
                }
                (names, shown.existing.iter().filter(|e| e.bot_id != *id).cloned().collect())
            }
            _ => (shown.company_names.clone(), shown.existing.clone()),
        };
        HomeShown {
            push: edit_row(&shown.push, edit),
            companies,
            company_names,
            existing,
        }
    })
}

pub fn edit_profile(profile: &ProfileShown, edits: &[BotEdit]) -> ProfileShown {
    edits.iter().fold(profile.clone(), |shown, edit| match edit {
        BotEdit::Patch { id, muted, color } if *id == shown.id => {
            let mut next = ProfileShown {
                muted: muted.unwrap_or(shown.muted),
                ..shown.clone()
            };
            if let Some(color) = color.filter(|_| !shown.push) {
                next.color_name = color.as_str().into();
                next.palette = palette_of(Some(color));
            }
            next
        }
        _ => shown,
    })
}

pub fn without_site(profile: &ProfileShown, host: &str) -> ProfileShown {
    ProfileShown {
        sites: profile.sites.iter().filter(|s| s.host != host).cloned().collect(),
        ..profile.clone()
    }
}
