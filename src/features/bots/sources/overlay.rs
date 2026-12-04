use exact_runner::{Overlaid, Value, Write};

use crate::shared::api::contract::BotColor;
use crate::features::bots::palette_of;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str) -> shapes::BotRowView {
        shapes::BotRowView {
            id: id.into(),
            name: if id == "p" { "Push Bot".into() } else { format!("Bot {id}") },
            push: id == "p",
            mascot: "idle".into(),
            read_mascot: "idle".into(),
            time: "방금".into(),
            a11y: format!("Bot {id}, 대기"),
            revision: 1.0,
            body: "#8B6FE8".into(),
            fold_dark: "#564590".into(),
            fold_light: "#C5B7F4".into(),
            ..Default::default()
        }
    }

    fn home() -> Value {
        shapes::BotsData {
            loaded: true,
            has_push: true,
            push: shapes::BotRowView {
                unread_dot: true,
                mascot: "done".into(),
                a11y: "Push Bot, 완료 안 읽음".into(),
                read_a11y: "Push Bot, 대기".into(),
                ..row("p")
            },
            companies: vec![
                shapes::BotRowView {
                    unread_dot: true,
                    mascot: "done".into(),
                    a11y: "Bot b1, 완료, 안 읽음, 방금".into(),
                    read_mascot: "work".into(),
                    read_a11y: "Bot b1, 작업 중, 방금".into(),
                    ..row("b1")
                },
                row("b2"),
            ],
            company_names: vec!["Bot b1".into(), "Bot b2".into()],
            existing: vec![
                shapes::ExistingBot {
                    posting_id: "p1".into(),
                    bot_id: "b1".into(),
                },
                shapes::ExistingBot {
                    posting_id: "p2".into(),
                    bot_id: "b2".into(),
                },
            ],
            ..Default::default()
        }
        .to_value()
    }

    fn profile() -> Value {
        shapes::ProfileData {
            id: "b1".into(),
            color_name: "violet".into(),
            body: "#8B6FE8".into(),
            fold_dark: "#564590".into(),
            fold_light: "#C5B7F4".into(),
            sites: vec![
                shapes::SiteView {
                    id: "s1".into(),
                    host: "toss.im".into(),
                    line: String::new(),
                },
                shapes::SiteView {
                    id: "s2".into(),
                    host: "a.com".into(),
                    line: String::new(),
                },
            ],
            ..Default::default()
        }
        .to_value()
    }

    fn reply(ok: bool) -> Value {
        Value::Record(vec![Value::Bool(ok)].into())
    }

    fn args(items: &[&str]) -> Vec<Value> {
        items.iter().map(|a| Value::str(a)).collect()
    }

    fn write<'a>(source: &'a str, args: &'a [Value], reply: Option<&'a Value>) -> Write<'a> {
        Write {
            id: 1,
            mutation: "m",
            source,
            args,
            reply,
            answered: false,
        }
    }

    fn home_after(writes: &[Write<'_>]) -> shapes::BotsData {
        shapes::BotsData::from_value(&overlay("bots", &[], &home(), writes).unwrap().value).unwrap()
    }

    #[test]
    fn mute_and_color_change_the_row_and_the_push_bot_ignores_a_color() {
        let (b1, p) = (args(&["b1", "1", "true", "sky"]), args(&["p", "1", "", "sky"]));
        let (b1, p) = (
            [b1[0].clone(), Value::Number(1.0), b1[2].clone(), b1[3].clone()],
            [p[0].clone(), Value::Number(1.0), p[2].clone(), p[3].clone()],
        );
        let shown = home_after(&[write("patchBot", &b1, None), write("patchBot", &p, None)]);
        assert!(shown.companies[0].muted);
        assert_eq!(shown.companies[0].body, palette_of(Some(BotColor::Sky)).body);
        assert_eq!(shown.push.body, "#8B6FE8");
        let color_only = [Value::str("b1"), Value::Number(1.0), Value::str(""), Value::str("sky")];
        assert!(!home_after(&[write("patchBot", &color_only, None)]).companies[0].muted);
    }

    #[test]
    fn delete_drops_the_row_its_name_and_its_posting_and_read_clears_the_dot() {
        let b1 = args(&["b1"]);
        let deleted = home_after(&[write("deleteBot", &b1, None)]);
        assert_eq!(
            (deleted.companies.len(), deleted.company_names.clone(), deleted.existing.len()),
            (1, vec!["Bot b2".to_string()], 1)
        );
        let read = home_after(&[write("markBotRead", &b1, None)]);
        assert_eq!(
            (read.companies[0].unread_dot, read.companies[0].mascot.as_str(), read.companies[0].a11y.as_str()),
            (false, "work", "Bot b1, 작업 중, 방금")
        );
    }

    #[test]
    fn a_refused_reply_stops_showing_and_an_ok_one_keeps_showing() {
        let b1 = args(&["b1"]);
        let (no, yes) = (reply(false), reply(true));
        assert_eq!(home_after(&[write("deleteBot", &b1, Some(&no))]).companies.len(), 2);
        assert_eq!(home_after(&[write("deleteBot", &b1, Some(&yes))]).companies.len(), 1);
    }

    #[test]
    fn the_profile_shows_its_own_patches_and_revoked_hosts() {
        let mine = [Value::str("b1"), Value::Number(1.0), Value::str("true"), Value::str("teal")];
        let other = [Value::str("b2"), Value::Number(1.0), Value::str("false"), Value::str("")];
        let revoke = args(&["b1", "toss.im"]);
        let refused_revoke = args(&["b1", "a.com"]);
        let no = reply(false);
        let shown = overlay(
            "botProfile",
            &[Value::str("b1")],
            &profile(),
            &[
                write("patchBot", &mine, None),
                write("patchBot", &other, None),
                write("revokeSite", &revoke, None),
                write("revokeSite", &refused_revoke, Some(&no)),
            ],
        )
        .unwrap();
        let shown = shapes::ProfileData::from_value(&shown.value).unwrap();
        assert_eq!((shown.muted, shown.color_name.as_str()), (true, "teal"));
        assert_eq!(shown.sites.iter().map(|s| s.host.as_str()).collect::<Vec<_>>(), ["a.com"]);
    }

    #[test]
    fn a_toggle_and_a_delete_show_on_that_bots_schedules_and_other_sources_show_their_answer() {
        let rows = shapes::SchedulesData {
            loaded: true,
            failed: false,
            rows: ["a", "b"]
                .map(|id| shapes::ScheduleView {
                    id: id.into(),
                    enabled: true,
                    ..Default::default()
                })
                .to_vec(),
        }
        .to_value();
        let toggle = [Value::str("b1"), Value::str("a"), Value::Bool(false)];
        let delete = args(&["b1", "b"]);
        let elsewhere = args(&["b2", "a"]);
        let shown = overlay(
            "botSchedules",
            &[Value::str("b1")],
            &rows,
            &[
                write("setScheduleEnabled", &toggle, None),
                write("deleteSchedule", &delete, None),
                write("deleteSchedule", &elsewhere, None),
            ],
        )
        .unwrap();
        let shown = shapes::SchedulesData::from_value(&shown.value).unwrap();
        assert_eq!(shown.rows.iter().map(|r| (r.id.as_str(), r.enabled)).collect::<Vec<_>>(), [("a", false)]);
        assert!(overlay("botNotifications", &[], &rows, &[]).is_none());
    }
}
