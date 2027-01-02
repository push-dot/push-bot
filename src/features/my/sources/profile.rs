use super::profile_write::ProfileWrite;
use super::{flow, invalid, now_value, ok, reply_value_in, text, write};
use crate::app::diagnostics::{note_dropped, DropLog, StepKind, Tracked, ValuePark};
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::runtime::Start;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::auth::remember_now;
use crate::features::materials::avatar_src;
use crate::features::my::api::{
    careers, get_profile, has_avatar, patch_profile, profile_applications, profile_documents, profile_list_gather, read_all, skills_counted, tenure, user_id,
};
use crate::features::my::{
    career_period_in, careers_changed, careers_from_drafts, careers_write, current_role, parse_tenure, skills_changed, skills_write, tenure_text_in,
    to_career_draft_in, CareerDraft, Tenure,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{opt_text, text as json_text};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::initial_of;
use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

fn profile_value(app: &mut App, got: Fetched) -> Result<Value, ApiFailure> {
    let p = got?.unwrap_or_default();
    let id = user_id(&p);
    if !id.is_empty() {
        app.user_id = id;
    }
    let name = json_text(&p, "displayName");
    let careers = careers(&p);
    let (skills, dropped) = skills_counted(&p);
    if dropped > 0 {
        note_dropped(app, "my", dropped);
    }
    let tenure = tenure(&p);
    Ok(shapes::MyProfile {
        loaded: true,
        initial: initial_of(&name),
        name,
        avatar: avatar_src(opt_text(&p, "avatarUrl").as_deref(), &format!("{}/", app.auth.base)),
        photo: has_avatar(&p),
        headline: json_text(&p, "headline"),
        tenure: tenure_text_in(&app.language, tenure),
        tenure_years: tenure.map(|t| crate::shared::utils::number::json_number(t).to_string()).unwrap_or_default(),
        intro: json_text(&p, "intro"),
        skills_text: skills.join(", "),
        skills,
        careers: careers
            .iter()
            .map(|c| shapes::MyCareer {
                role: c.role.clone(),
                company: c.company.clone(),
                period: career_period_in(&app.language, c.started_on.as_deref(), c.ended_on.as_deref()),
            })
            .collect(),
        career_drafts: careers
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let d = to_career_draft_in(&app.language, c, i);
                shapes::MyCareerDraft {
                    key: d.key,
                    company: d.company,
                    role: d.role,
                    start: d.start,
                    end: d.end,
                    current: d.current,
                    description: d.description,
                }
            })
            .collect(),
    }
    .to_value())
}

struct NameSession {
    read: Steps,
    sign_in: u64,
}

impl Flow for NameSession {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) {
            self.sign_in = app.auth.sessions.sign_in();
        }
        let id = match &got {
            Got::Api(result) => data_of(Got::Api(result.clone())).ok().flatten().map(|p| user_id(&p)),
            _ => None,
        };
        let next = self.read.step(app, store, now, got);
        if let Some(id) = id.filter(|_| self.sign_in == app.auth.sessions.sign_in()) {
            if Sessions::name_user(store, &id) {
                remember_now(app, store);
            }
        }
        next
    }
}

fn base_card(language: &str, profile: &Json) -> Option<shapes::MyProfileCard> {
    let name = json_text(profile, "displayName");
    if name.is_empty() {
        return None;
    }
    let jobs = careers(profile);
    Some(shapes::MyProfileCard {
        id: "base".into(),
        initial: initial_of(&name),
        name,
        role: current_role(&json_text(profile, "headline"), &jobs),
        detail: tenure(profile).map(|y| tenure_text_in(language, Some(y))).unwrap_or_default(),
        kind: "base".into(),
    })
}

fn document_items(materials: &Json) -> Vec<&Json> {
    materials
        .get("sections")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|section| section.get("items").and_then(Json::as_array))
        .flatten()
        .filter(|item| item.get("kind").and_then(Json::as_str) == Some("document"))
        .collect()
}

fn application_ids(v: &Json) -> Vec<String> {
    let mut ids = Vec::new();
    let push = |ids: &mut Vec<String>, id: &str| {
        let id = id.trim();
        if !id.is_empty() && !ids.iter().any(|have| have == id) {
            ids.push(id.to_string());
        }
    };
    if let Some(id) = v.get("applicationId").and_then(Json::as_str) {
        push(&mut ids, id);
    }
    if let Some(list) = v.get("applicationIds").and_then(Json::as_array) {
        for id in list.iter().filter_map(Json::as_str) {
            push(&mut ids, id);
        }
    }
    ids
}

fn target_label(application: &Json) -> Option<String> {
    let company = json_text(application, "company");
    let title = json_text(application, "title");
    let company = company.trim();
    let title = title.trim();
    match (company.is_empty(), title.is_empty()) {
        (true, true) => None,
        (false, true) => Some(company.to_string()),
        (true, false) => Some(title.to_string()),
        (false, false) => Some(format!("{company} · {title}")),
    }
}

fn target_line(language: &str, item: &Json, head: Option<&Json>, applications: &[Json]) -> String {
    let mut ids = application_ids(item);
    if let Some(head) = head {
        for id in application_ids(head) {
            if !ids.iter().any(|have| have == &id) {
                ids.push(id);
            }
        }
    }
    let mut labels = Vec::new();
    for id in ids {
        let Some(application) = applications.iter().find(|row| json_text(row, "id") == id) else {
            continue;
        };
        let Some(label) = target_label(application) else { continue };
        if !labels.iter().any(|have| have == &label) {
            labels.push(label);
        }
    }
    match labels.as_slice() {
        [] => catalog_text(language, "applications.noTarget", &[]),
        [one] => one.clone(),
        [first, rest @ ..] => {
            let count = rest.len().to_string();
            catalog_text(language, "applications.otherPlaces", &[("first", first), ("count", &count)])
        }
    }
}

fn shown_documents(materials: &Json) -> Vec<&Json> {
    document_items(materials)
        .into_iter()
        .filter(|item| !json_text(item, "id").is_empty() && !json_text(item, "title").is_empty())
        .collect()
}

fn document_cards(language: &str, materials: &Json, heads: &[Fetched], applications: &[Json]) -> Vec<shapes::MyProfileCard> {
    shown_documents(materials)
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let id = json_text(item, "id");
            let name = json_text(item, "title");
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let head = heads.get(i).and_then(|row| row.as_ref().ok()).and_then(|body| body.as_ref());
            Some(shapes::MyProfileCard {
                id,
                initial: initial_of(&name),
                name,
                role: target_line(language, item, head, applications),
                detail: String::new(),
                kind: "document".into(),
            })
        })
        .collect()
}

fn unavailable() -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Server,
        status: 503,
        code: "UNAVAILABLE".into(),
        message: "down".into(),
        user_message: None,
        details: None,
    }
}

pub(super) fn profiles_value(
    language: &str,
    profile: Fetched,
    materials: Option<&Json>,
    heads: &[Fetched],
    applications: &[Json],
) -> Result<Value, ApiFailure> {
    let profile = match profile {
        Ok(Some(profile)) => profile,
        Ok(None) => return Err(unavailable()),
        Err(failure) => return Err(failure),
    };
    let mut items = Vec::new();
    if let Some(card) = base_card(language, &profile) {
        items.push(card);
    }
    if let Some(materials) = materials {
        items.extend(document_cards(language, materials, heads, applications));
    }
    Ok(shapes::MyProfileList { items }.to_value())
}

fn applications_of(fetched: &Fetched) -> Vec<Json> {
    fetched
        .as_ref()
        .ok()
        .and_then(|body| body.as_ref())
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
}

fn missing_application_ids(items: &[&Json], heads: &[Fetched], applications: &[Json]) -> Vec<String> {
    let mut ids = Vec::new();
    for (i, item) in items.iter().enumerate() {
        for id in application_ids(item) {
            if !ids.iter().any(|have| have == &id) {
                ids.push(id);
            }
        }
        let Some(head) = heads.get(i).and_then(|row| row.as_ref().ok()).and_then(|body| body.as_ref()) else {
            continue;
        };
        for id in application_ids(head) {
            if !ids.iter().any(|have| have == &id) {
                ids.push(id);
            }
        }
    }
    ids.retain(|id| !applications.iter().any(|row| json_text(row, "id") == *id));
    ids
}

enum ProfilePhase {
    Open,
    Listed,
    Heads {
        profile: Fetched,
        materials: Json,
        applications: Vec<Json>,
        asked: Vec<String>,
    },
    Extra {
        profile: Fetched,
        materials: Json,
        heads: Vec<Fetched>,
        applications: Vec<Json>,
    },
}

pub(super) struct ProfileList {
    phase: ProfilePhase,
}

impl ProfileList {
    pub(super) fn new() -> ProfileList {
        ProfileList { phase: ProfilePhase::Open }
    }
}

impl Flow for ProfileList {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.phase, ProfilePhase::Open) {
            ProfilePhase::Open => {
                self.phase = ProfilePhase::Listed;
                profile_list_gather()
            }
            ProfilePhase::Listed => {
                let mut rows = read_all(got);
                let applications = rows.get(2).map(applications_of).unwrap_or_default();
                let materials = rows.get_mut(1).and_then(|row| row.as_mut().ok()).and_then(Option::take);
                let profile = rows.into_iter().next().unwrap_or(Err(unavailable()));
                if profile.is_err() {
                    return Next::Done(Reply::Answer(profiles_value(&app.language, profile, None, &[], &[])));
                }
                let Some(materials) = materials else {
                    return Next::Done(Reply::Answer(profiles_value(&app.language, profile, None, &[], &applications)));
                };
                let ids: Vec<String> = shown_documents(&materials).iter().map(|item| json_text(item, "id")).collect();
                if ids.is_empty() {
                    return Next::Done(Reply::Answer(profiles_value(&app.language, profile, Some(&materials), &[], &applications)));
                }
                let asked = missing_application_ids(&shown_documents(&materials), &[], &applications);
                let next = profile_documents(&ids, &asked);
                self.phase = ProfilePhase::Heads {
                    profile,
                    materials,
                    applications,
                    asked,
                };
                next
            }
            ProfilePhase::Heads {
                profile,
                materials,
                mut applications,
                asked,
            } => {
                let mut heads = read_all(got);
                let named = heads.split_off(shown_documents(&materials).len().min(heads.len()));
                applications.extend(named.into_iter().flatten().flatten());
                let mut missing = missing_application_ids(&shown_documents(&materials), &heads, &applications);
                missing.retain(|id| !asked.contains(id));
                if missing.is_empty() {
                    return Next::Done(Reply::Answer(profiles_value(&app.language, profile, Some(&materials), &heads, &applications)));
                }
                self.phase = ProfilePhase::Extra {
                    profile,
                    materials,
                    heads,
                    applications,
                };
                profile_applications(&missing)
            }
            ProfilePhase::Extra {
                profile,
                materials,
                heads,
                mut applications,
            } => {
                for row in read_all(got).into_iter().flatten().flatten() {
                    applications.push(row);
                }
                Next::Done(Reply::Answer(profiles_value(&app.language, profile, Some(&materials), &heads, &applications)))
            }
        }
    }
}

fn draft_of(value: &Value) -> Option<CareerDraft> {
    let d = shapes::MyCareerDraft::from_value(value)?;
    Some(CareerDraft {
        key: d.key,
        company: d.company,
        role: d.role,
        start: d.start,
        end: d.end,
        current: d.current,
        description: d.description,
    })
}

pub(super) fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meProfile" => flow(DropLog::new(Tracked::<_, ValuePark>::new(
            NameSession {
                read: Steps::new(vec![get_profile()], |app, _, _, mut got| profile_value(app, got.remove(0))),
                sign_in: 0,
            },
            StepKind::Me,
        ))),
        "meProfileRead" => flow(Steps::new(vec![get_profile()], |app, _, _, mut got| profile_value(app, got.remove(0)))),
        "meProfiles" => flow(ProfileList::new()),
        "meSaveProfile" => match text(args, 0).as_str() {
            "basic" => {
                let tenure = parse_tenure(&text(args, 3));
                let mut body = serde_json::Map::new();
                for (key, now, was) in [("displayName", 1, 6), ("headline", 2, 7)] {
                    if text(args, now).trim() != text(args, was).trim() {
                        body.insert(key.into(), json!(text(args, now)));
                    }
                }
                if tenure != parse_tenure(&text(args, 8)) {
                    let years = match tenure {
                        Tenure::Invalid => return now_value(reply_value_in(app, Some(&invalid("TENURE_INVALID")), "my.reply.later", "my.reply.later")),
                        Tenure::Years(y) => json!(y),
                        Tenure::Clear => Json::Null,
                    };
                    body.insert("tenureYears".into(), years);
                }
                if body.is_empty() {
                    return now_value(ok());
                }
                flow(write(app.language.clone(), patch_profile(Json::Object(body)), None))
            }
            "intro" if text(args, 4) == text(args, 9) => now_value(ok()),
            "intro" => flow(write(app.language.clone(), patch_profile(json!({ "intro": text(args, 4) })), None)),
            _ => {
                let (mine, base) = (text(args, 5), text(args, 10));
                if !skills_changed(&base, &mine) {
                    return now_value(ok());
                }
                flow(ProfileWrite::new(move |read| skills_write(read, &base, &mine)))
            }
        },
        "meSaveCareers" => {
            let drafts = |i: usize| -> Vec<CareerDraft> {
                match args.get(i) {
                    Some(Value::List(items)) => items.iter().filter_map(draft_of).collect(),
                    _ => vec![],
                }
            };
            let (mine, base) = (drafts(0), drafts(1));
            if !careers_changed(&base, &mine) {
                return now_value(ok());
            }
            if careers_from_drafts(&mine).is_none() {
                return now_value(reply_value_in(app, Some(&invalid("CAREER_INVALID")), "my.reply.later", "my.reply.later"));
            }
            flow(ProfileWrite::new(move |read| careers_write(read, &base, &mine)))
        }
        _ => None,
    }
}
