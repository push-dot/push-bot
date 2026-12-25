use serde_json::{json, Value as Json};

use super::careers::{parse_ym, to_career, to_career_draft, CareerDraft};
use super::usage::{skills_fit, skills_from_text};
use crate::features::my::api::careers;
use crate::features::my::constants::CAREERS_MAX;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Pick {
    Server(usize),
    Mine(usize),
}

fn merge<T: PartialEq>(base: &[T], mine: &[(Option<usize>, T)], server: &[Option<T>]) -> Vec<Pick> {
    let mut claimed = vec![false; server.len()];
    let mut at: Vec<Option<usize>> = vec![None; base.len()];
    let mut taken = vec![false; server.len()];
    for (b, was) in base.iter().enumerate() {
        if let Some(s) = (0..server.len()).find(|&s| !taken[s] && server[s].as_ref() == Some(was)) {
            at[b] = Some(s);
            taken[s] = true;
        }
    }
    let mut out = vec![];
    for (m, (from, value)) in mine.iter().enumerate() {
        let before = from.and_then(|b| at[b]);
        if let Some(s) = before {
            claimed[s] = true;
        }
        if from.is_some_and(|b| base[b] == *value) {
            out.extend(before.map(Pick::Server));
            continue;
        }
        match (0..server.len()).find(|&s| !claimed[s] && !taken[s] && server[s].as_ref() == Some(value)) {
            Some(s) => {
                claimed[s] = true;
                out.push(Pick::Server(s));
            }
            None => out.push(Pick::Mine(m)),
        }
    }
    for (b, s) in at.iter().enumerate() {
        if let Some(s) = s.filter(|_| !mine.iter().any(|(from, _)| *from == Some(b))) {
            claimed[s] = true;
        }
    }
    for s in 0..server.len() {
        if claimed[s] {
            continue;
        }
        let place = if s == 0 {
            0
        } else {
            out.iter().position(|p| *p == Pick::Server(s - 1)).map_or(out.len(), |i| i + 1)
        };
        out.insert(place, Pick::Server(s));
    }
    out
}

fn raw_list<'a>(read: &'a Json, key: &str) -> &'a [Json] {
    read.get(key).and_then(Json::as_array).map_or(&[], Vec::as_slice)
}

pub fn skills_changed(base: &str, mine: &str) -> bool {
    skills_from_text(base) != skills_from_text(mine)
}

pub fn skills_write(read: &Json, base: &str, mine: &str) -> Result<Json, &'static str> {
    let base = skills_from_text(base);
    let mine = skills_from_text(mine);
    let server = raw_list(read, "skills");
    let names: Vec<Option<String>> = server.iter().map(|s| s.as_str().map(|s| s.trim().to_string())).collect();
    let from: Vec<(Option<usize>, String)> = mine.iter().map(|m| (base.iter().position(|b| b == m), m.clone())).collect();
    let skills: Vec<String> = merge(&base, &from, &names)
        .into_iter()
        .filter_map(|pick| match pick {
            Pick::Server(s) => server[s].as_str().map(str::to_string),
            Pick::Mine(m) => Some(mine[m].clone()),
        })
        .collect();
    if !skills_fit(&skills) {
        return Err("SKILLS_INVALID");
    }
    Ok(json!({ "skills": skills }))
}

type Entry = (String, String, String, String, String);

fn month(typed: &str) -> String {
    let parsed = parse_ym(typed);
    if parsed.is_empty() {
        typed.trim().into()
    } else {
        parsed
    }
}

fn entry(d: &CareerDraft) -> Entry {
    let end = if d.current { "now".into() } else { month(&d.end) };
    (d.company.trim().into(), d.role.trim().into(), month(&d.start), end, d.description.trim().into())
}

pub fn careers_changed(base: &[CareerDraft], mine: &[CareerDraft]) -> bool {
    base.iter().map(entry).ne(mine.iter().map(entry))
}

pub fn careers_write(read: &Json, base: &[CareerDraft], mine: &[CareerDraft]) -> Result<Json, &'static str> {
    let server = raw_list(read, "careers");
    let shown: Vec<Option<Entry>> = server
        .iter()
        .map(|raw| careers(&json!({ "careers": [raw] })).first().map(|c| entry(&to_career_draft(c, 0))))
        .collect();
    let was: Vec<Entry> = base.iter().map(entry).collect();
    let from: Vec<(Option<usize>, Entry)> = mine.iter().map(|m| (base.iter().position(|b| b.key == m.key), entry(m))).collect();
    let mut out = vec![];
    for pick in merge(&was, &from, &shown) {
        out.push(match pick {
            Pick::Server(s) => server[s].clone(),
            Pick::Mine(m) => {
                let c = to_career(&mine[m]).ok_or("CAREER_INVALID")?;
                json!({ "company": c.company, "role": c.role, "startedOn": c.started_on, "endedOn": c.ended_on, "description": c.description })
            }
        });
    }
    if out.len() > CAREERS_MAX {
        return Err("CAREER_INVALID");
    }
    Ok(json!({ "careers": out }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(company: &str, start: &str, description: &str) -> Json {
        json!({ "company": company, "role": "개발자", "startedOn": start, "endedOn": null, "description": description })
    }

    fn opened(entries: &[Json]) -> Vec<CareerDraft> {
        careers(&json!({ "careers": entries }))
            .iter()
            .enumerate()
            .map(|(i, c)| to_career_draft(c, i))
            .collect()
    }

    fn written(now: &[Json], base: &[CareerDraft], mine: &[CareerDraft]) -> Vec<Json> {
        careers_write(&json!({ "careers": now }), base, mine).expect("a patch")["careers"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn named(company: &str) -> Json {
        server(company, "2020-03-17", "  서버  ")
    }

    #[test]
    fn a_career_added_elsewhere_stays_and_untouched_ones_go_back_as_the_server_sent_them() {
        let base = opened(&[named("가"), named("나")]);
        let mut mine = base.clone();
        mine[1].role = "팀장".into();
        let out = written(&[named("가"), named("다"), named("나")], &base, &mine);
        assert_eq!(out[0], named("가"));
        assert_eq!(out[1], named("다"));
        assert_eq!(out[2]["role"], "팀장");
        assert_eq!(out[2]["startedOn"], "2020-03-17");
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn a_career_the_person_removed_goes_and_one_they_added_is_added() {
        let base = opened(&[named("가"), named("나")]);
        let mut mine = vec![base[1].clone()];
        mine.push(CareerDraft {
            key: "new-0".into(),
            company: "라".into(),
            role: "개발자".into(),
            start: "2024.01".into(),
            end: String::new(),
            current: true,
            description: String::new(),
        });
        let out = written(&[named("가"), named("나"), named("다")], &base, &mine);
        let companies: Vec<&str> = out.iter().map(|c| c["company"].as_str().unwrap()).collect();
        assert_eq!(companies, ["나", "다", "라"]);
    }

    #[test]
    fn a_career_removed_or_changed_elsewhere_is_not_brought_back_unless_the_person_edited_it() {
        let base = opened(&[named("가"), named("나")]);
        assert_eq!(written(&[named("나")], &base, &base), [named("나")]);
        let mut mine = base.clone();
        mine[0].description = "내가 고침".into();
        let theirs = server("가", "2020-03-17", "웹에서 고침");
        let out = written(&[theirs.clone(), named("나")], &base, &mine);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], theirs);
        assert_eq!(out[1]["description"], "내가 고침");
        assert_eq!(written(&[named("나")], &base, &mine).len(), 2);
    }

    #[test]
    fn two_equal_careers_are_matched_one_to_one() {
        let base = opened(&[named("가"), named("가")]);
        assert_eq!(written(&[named("가"), named("가")], &base, &base[..1]), [named("가")]);
    }

    #[test]
    fn a_broken_entry_only_the_server_has_is_kept_and_the_count_of_thirty_is_checked_after_the_merge() {
        let broken = json!({ "company": "" });
        let base = opened(&[named("가")]);
        assert_eq!(written(&[named("가"), broken.clone()], &base, &[]), [broken]);
        let many: Vec<Json> = (0..CAREERS_MAX).map(|i| named(&i.to_string())).collect();
        let mut mine = base.clone();
        mine[0].key = "new-0".into();
        assert_eq!(careers_write(&json!({ "careers": many }), &[], &mine), Err("CAREER_INVALID"));
    }

    #[test]
    fn skills_keep_what_changed_elsewhere_and_apply_what_the_person_changed() {
        let now = json!({ "skills": ["Go", "Kotlin", "TS"] });
        assert_eq!(
            skills_write(&now, "Go, Rust, TS", "Rust, TS, Zig"),
            Ok(json!({ "skills": ["TS", "Zig", "Kotlin"] }))
        );
        assert!(!skills_changed("Go, Rust", "Go,Rust, Go"));
        let full: Vec<String> = (0..50).map(|i| i.to_string()).collect();
        assert_eq!(skills_write(&json!({ "skills": full }), "", "Go"), Err("SKILLS_INVALID"));
    }
}
