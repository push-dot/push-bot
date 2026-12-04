use exact_runner::{Overlaid, Value, Write};

use crate::contract::BotColor;
use crate::domain::bots::palette_of;
use crate::shapes::{self, ContractValue};

enum Edit {
    Patch { id: String, muted: Option<bool>, color: Option<BotColor> },
    Read { id: String },
    Delete { id: String },
}

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn refused(write: &Write<'_>) -> bool {
    write.reply.is_some_and(|reply| match reply {
        Value::Record(fields) => fields.first().and_then(Value::as_bool) == Some(false),
        _ => false,
    })
}

fn edit_of(write: &Write<'_>) -> Option<Edit> {
    let id = text(write.args, 0);
    match write.source {
        "patchBot" => Some(Edit::Patch {
            id,
            muted: match text(write.args, 2).as_str() {
                "" => None,
                muted => Some(muted == "true"),
            },
            color: BotColor::of(&text(write.args, 3)),
        }),
        "markBotRead" => Some(Edit::Read { id }),
        "deleteBot" => Some(Edit::Delete { id }),
        _ => None,
    }
}

fn edit_row(row: &shapes::BotRowView, edit: &Edit) -> shapes::BotRowView {
    match edit {
        Edit::Patch { id, muted, color } if *id == row.id => {
            let mut next = shapes::BotRowView {
                muted: muted.unwrap_or(row.muted),
                ..row.clone()
            };
            if let Some(color) = color.filter(|_| !row.push) {
                let p = palette_of(Some(color));
                next.body = p.body.into();
                next.fold_dark = p.fold_dark.into();
                next.fold_light = p.fold_light.into();
            }
            next
        }
        Edit::Read { id } if *id == row.id && row.unread_dot => shapes::BotRowView {
            unread_dot: false,
            mascot: row.read_mascot.clone(),
            a11y: row.read_a11y.clone(),
            ..row.clone()
        },
        _ => row.clone(),
    }
}

fn edit_home(mut home: shapes::BotsData, edits: &[Edit]) -> shapes::BotsData {
    for edit in edits {
        home.push = edit_row(&home.push, edit);
        if let Edit::Delete { id } = edit {
            home.companies.retain(|r| r.id != *id);
            home.company_names = home.companies.iter().fold(vec![], |mut names, row| {
                if !names.contains(&row.name) {
                    names.push(row.name.clone());
                }
                names
            });
            home.existing.retain(|e| e.bot_id != *id);
        } else {
            home.companies = home.companies.iter().map(|r| edit_row(r, edit)).collect();
        }
    }
    home
}

fn edit_profile(mut profile: shapes::ProfileData, edits: &[Edit], revoked: &[String]) -> shapes::ProfileData {
    for edit in edits {
        if let Edit::Patch { id, muted, color } = edit {
            if *id != profile.id {
                continue;
            }
            profile.muted = muted.unwrap_or(profile.muted);
            if let Some(color) = color.filter(|_| !profile.push) {
                let p = palette_of(Some(color));
                profile.color_name = color.as_str().into();
                profile.body = p.body.into();
                profile.fold_dark = p.fold_dark.into();
                profile.fold_light = p.fold_light.into();
            }
        }
    }
    profile.sites.retain(|s| !revoked.contains(&s.host));
    profile
}

pub fn overlay(source: &str, args: &[Value], answer: &Value, writes: &[Write<'_>]) -> Option<Overlaid> {
    let live: Vec<&Write<'_>> = writes.iter().filter(|w| !refused(w)).collect();
    let edits: Vec<Edit> = live.iter().filter_map(|w| edit_of(w)).collect();
    let value = match source {
        "bots" => edit_home(shapes::BotsData::from_value(answer)?, &edits).to_value(),
        "botProfile" => {
            let shown = shapes::ProfileData::from_value(answer)?;
            let revoked: Vec<String> = live
                .iter()
                .filter(|w| w.source == "revokeSite" && text(w.args, 0) == shown.id)
                .map(|w| text(w.args, 1))
                .collect();
            edit_profile(shown, &edits, &revoked).to_value()
        }
        "botSchedules" => {
            let id = text(args, 0);
            let mut shown = shapes::SchedulesData::from_value(answer)?;
            for w in live.iter().filter(|w| text(w.args, 0) == id) {
                let schedule = text(w.args, 1);
                match w.source {
                    "setScheduleEnabled" => {
                        let enabled = w.args.get(2).and_then(Value::as_bool).unwrap_or_default();
                        shown.rows.iter_mut().filter(|r| r.id == schedule).for_each(|r| r.enabled = enabled);
                    }
                    "deleteSchedule" => shown.rows.retain(|r| r.id != schedule),
                    _ => {}
                }
            }
            shown.to_value()
        }
        _ => return None,
    };
    Some(Overlaid { value, keep: vec![] })
}
