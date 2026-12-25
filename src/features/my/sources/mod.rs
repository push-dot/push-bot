use exact_data::crypto::random_uuid;
use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

mod consent;
mod drive;
mod feedback;
mod google;
mod notion;
mod overlay;
mod profile_write;

pub use drive::{DriveConnect, CALLBACK as DRIVE_CALLBACK};
pub use google::GoogleReconnect;
pub use notion::{NotionConnect, CALLBACK as NOTION_CALLBACK};
pub use overlay::overlay;

use self::profile_write::ProfileWrite;
use super::api::{
    careers, delete_conversation_memories, delete_drive, delete_drive_file, delete_google, delete_me, delete_memories, delete_memory, delete_memory_topic,
    delete_notion, delete_notion_page, get_bot_access, get_consents, get_contact, get_drive_integration, get_google_integration, get_invites, get_me,
    get_memories, get_memory_topics, get_notion_integration, get_notion_search, get_phone, get_profile, get_settings, google_integration, has_avatar, on,
    patch_memory, patch_profile, patch_settings, post_drive_import, post_invite, post_notion_import, post_phone_send, post_phone_verify, profile_applications,
    profile_documents, profile_list_gather, put_ai_transfer_agree, put_ai_transfer_off, put_consents, put_terms_consent, read_all, skills_counted, sync_google,
    tenure, usage_csv_next, usage_csv_written, usage_summary, usage_summary_next, usage_summary_response, user_id,
};
use crate::app::diagnostics::{failure_code, note_dropped, note_sign_in, DropLog, SignInLog, StepKind, Tracked, ValuePark};
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::runtime::Start;
use crate::app::seq::Then;
use crate::app::steps::{Fetch, Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::auth::{apple_authorization_code, apple_request, AppleCode};
use crate::features::auth::{status_of, BotAccessStatus, SHARE_DIR};
use crate::features::auth::{AccountDeleted, SignOut};
use crate::features::billing::{billing as billing_of, get_billing};
use crate::features::materials::avatar_src;
use crate::features::my::{
    aggregate_models, ago_text_in, career_period_in, careers_changed, careers_from_drafts, careers_write, consent_version_is_current, count_text_in,
    credits_text_in, current_role, google_connection_state, google_synced_text_in, has_usage, invites_left_text_in, parse_tenure, reduce_in, reply_for_in,
    skills_changed, skills_write, tenure_text, tenure_text_in, to_career_draft, to_e164, usage_bucket_label, usage_line_text_in, usage_percent, usage_range,
    usage_tokens_text, CareerDraft, GoogleLinkState, MemoryEditEvent, MemoryEditState, ServerMemory, Tenure, UsagePeriod, ACCESS_MODES,
    AI_TRANSFER_OFF_TIMEOUT_MS, DEFAULT_ACCESS_MODE, INVITE_LIMIT, TONES,
};
use crate::features::my::{
    business_lines, failed_text_in, marketing_opt_in_notice_in, marketing_result_in, paid_lines, phone_text, support_body_in, support_mail_in, SupportContext,
    LANGS, READ_FILES_KEY, THEMES,
};
use crate::features::terms::operator;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{list, opt_text, text as json_text};
use crate::shared::api::errors::{malformed_failure, ApiFailure, ErrorKind};
use crate::shared::api::session::session_of;
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::initial_of;
use crate::shared::utils::time::Zone;

pub const SOURCES: [&str; 53] = [
    "meHome",
    "meSetTalk",
    "meMemories",
    "meMemoryTopics",
    "meRemoveMemoryTopic",
    "meEditMemory",
    "meRemoveMemory",
    "meClearMemories",
    "meClearConversationMemories",
    "meProfile",
    "meProfiles",
    "meSaveProfile",
    "meSaveCareers",
    "meInvites",
    "meCreateInvite",
    "meSettings",
    "meSetConversationMemory",
    "meAiTransfer",
    "meSetAiTransfer",
    "meAgreeAiTransfer",
    "meSetMarketing",
    "meSetProductUpdates",
    "meSetNotify",
    "meLogout",
    "meSendCode",
    "meDeleteAccount",
    "mePhone",
    "meDesk",
    "meGoogleIntegration",
    "meGoogleReconnect",
    "meGoogleSync",
    "meGoogleDisconnect",
    "connectionConsent",
    "connectionConsentGrant",
    "setConnectionConsentGrant",
    "consumeConnectionConsent",
    "clearConnectionConsent",
    "notionIntegration",
    "notionConnect",
    "notionDisconnect",
    "notionSearch",
    "notionSavePages",
    "notionImportPage",
    "notionDeletePage",
    "driveIntegration",
    "driveConnect",
    "driveImport",
    "driveRemoveFile",
    "driveDisconnect",
    "feedbackScreenshot",
    "feedbackScreenshotClear",
    "meUsage",
    "meUsageCsv",
];

pub const GOOGLE_STATUS_FAILED: &str = "my.google.statusFailed";

const NOTIFY_ROWS: [(&str, &str, &str); 5] = [
    ("notifyDeadline", "my.notify.deadline.label", "my.notify.deadline.sub"),
    ("notifyOffer", "my.notify.offer", ""),
    ("notifyComment", "my.notify.comment", ""),
    ("notifyAiDone", "my.notify.aiDone", "my.notify.aiDoneSub"),
    ("notifyApplicationStage", "my.notify.applicationStage", ""),
];

fn localized_options(app: &App, rows: &[&str], key_for: impl Fn(&str) -> String) -> Vec<shapes::MyOption> {
    rows.iter()
        .map(|key| shapes::MyOption {
            key: (*key).into(),
            label: app_text(app, &key_for(key), &[]),
        })
        .collect()
}

pub(super) fn tone_option_key(key: &str) -> String {
    match key {
        "as_is" => "settings.tone.asIs".into(),
        other => format!("settings.tone.{other}"),
    }
}

fn access_option_key(key: &str) -> String {
    match key {
        "ALWAYS_ASK" => "settings.access.alwaysAsk".into(),
        "AUTO" => "settings.access.auto".into(),
        _ => "settings.access.bypass".into(),
    }
}

fn theme_option_key(key: &str) -> String {
    format!("my.theme.{key}")
}

pub(super) fn language_option_key(key: &str) -> String {
    format!("language.{key}")
}

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
}

fn consent_marketing(consent: Option<&Json>) -> bool {
    consent
        .and_then(|c| c.get("marketing").and_then(Json::as_bool))
        .or_else(|| consent.and_then(|c| c.get("terms")).and_then(|t| t.get("marketing")).and_then(Json::as_bool))
        .unwrap_or_default()
}

fn consent_marketing_at(consent: Option<&Json>) -> Option<&str> {
    consent
        .and_then(|c| c.get("marketingAt").and_then(Json::as_str))
        .or_else(|| consent.and_then(|c| c.get("terms")).and_then(|t| t.get("marketingAt")).and_then(Json::as_str))
}

fn memory_source(language: &str, m: &Json) -> String {
    match m.get("sourceConversationId") {
        Some(Json::String(_)) => catalog_text(language, "my.memory.source.conversation", &[]),
        Some(Json::Null) => catalog_text(language, "my.memory.source.deleted", &[]),
        _ => String::new(),
    }
}

pub(super) fn ok() -> Value {
    shapes::ReplyShapes {
        ok: true,
        error: String::new(),
    }
    .to_value()
}

pub(super) fn refused(error: String) -> Value {
    shapes::ReplyShapes { ok: false, error }.to_value()
}

fn invalid(code: &str) -> ApiFailure {
    ApiFailure {
        kind: ErrorKind::Invalid,
        status: 422,
        code: code.into(),
        message: code.into(),
        user_message: None,
        details: None,
    }
}

fn options(rows: &[(&str, &str)]) -> Vec<shapes::MyOption> {
    rows.iter()
        .map(|(key, label)| shapes::MyOption {
            key: (*key).into(),
            label: (*label).into(),
        })
        .collect()
}

fn reply_value_in(app: &App, failure: Option<&ApiFailure>, other_key: &str, invalid_key: &str) -> Value {
    refused(reply_for_in(&app.language, failure, other_key, invalid_key).error)
}

fn write(language: String, fetch: Fetch, failure: Option<String>) -> Steps {
    Steps::new(vec![fetch], move |_, _, _, got| {
        Ok(match &got[0] {
            Ok(_) => ok(),
            Err(f) => match &failure {
                Some(text) => refused(text.clone()),
                None => refused(reply_for_in(&language, Some(f), "my.reply.later", "my.reply.later").error),
            },
        })
    })
}

fn memory_conflict(failure: &ApiFailure) -> Option<ServerMemory> {
    if failure.status != 409 {
        return None;
    }
    let current = failure.details.as_ref()?.get("current")?.as_object()?;
    Some(ServerMemory {
        text: current.get("text")?.as_str()?.to_string(),
        updated_at: current.get("updatedAt")?.as_str()?.to_string(),
    })
}

fn memory_edit_reply(state: &MemoryEditState) -> Value {
    let ok = !state.saving && state.editing.is_empty() && state.error.is_empty();
    shapes::MemoryEditReply {
        ok,
        error: state.error.clone(),
        updated_at: if ok { state.original_updated_at.clone() } else { String::new() },
        conflict: state.conflict.is_some(),
        server_text: state.conflict.as_ref().map(|c| c.text.clone()).unwrap_or_default(),
        server_updated_at: state.conflict.as_ref().map(|c| c.updated_at.clone()).unwrap_or_default(),
    }
    .to_value()
}

fn flow(f: impl Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(f))))
}

fn now_value(value: Value) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Now(value)))
}

fn object_at(got: &[Fetched], at: usize) -> Result<Option<Json>, ApiFailure> {
    match got.get(at) {
        Some(Ok(Some(value))) if value.is_object() => Ok(Some(value.clone())),
        Some(Ok(Some(_))) | Some(Ok(None)) => Err(malformed_failure(200)),
        _ => Ok(None),
    }
}

fn array_at(got: &[Fetched], at: usize) -> Result<Option<Json>, ApiFailure> {
    match got.get(at) {
        Some(Ok(Some(value))) if value.is_array() => Ok(Some(value.clone())),
        Some(Ok(Some(_))) | Some(Ok(None)) => Err(malformed_failure(200)),
        _ => Ok(None),
    }
}

fn home(app: &App, store: &Store, got: Vec<Fetched>) -> Result<Value, ApiFailure> {
    let (profile, billing, settings, memories) = (object_at(&got, 0)?, object_at(&got, 1)?, object_at(&got, 2)?, array_at(&got, 3)?);
    if profile.is_none() && billing.is_none() && settings.is_none() {
        return Err(ApiFailure {
            message: "account unavailable".into(),
            ..invalid("ACCOUNT_UNAVAILABLE")
        });
    }
    let _ = app.time_zone(store);
    let name = profile.as_ref().map(|p| json_text(p, "displayName")).unwrap_or_default();
    let billing = billing.map(|b| billing_of(&b));
    let percent = billing
        .as_ref()
        .map_or(-1.0, |b| usage_percent(b.billing.spent_micro_credits, b.billing.monthly_micro_credits));
    let role = profile
        .as_ref()
        .map(|p| current_role(&json_text(p, "headline"), &careers(p)))
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| app_text(app, "my.desiredRole", &[]));
    Ok(shapes::MyHomeData {
        initial: initial_of(&name),
        name,
        role,
        tenure: tenure_text_in(&app.language, profile.as_ref().and_then(tenure)),
        plan: billing
            .as_ref()
            .map(|b| b.billing.plan.map_or("", |p| p.as_str()).to_string())
            .unwrap_or_default(),
        usage: if percent < 0.0 {
            String::new()
        } else {
            usage_line_text_in(&app.language, percent)
        },
        tone_key: settings.as_ref().and_then(|s| opt_text(s, "defaultTone")).unwrap_or_else(|| "as_is".into()),
        access_key: settings
            .as_ref()
            .and_then(|s| opt_text(s, "aiAccessMode"))
            .unwrap_or_else(|| DEFAULT_ACCESS_MODE.into()),
        tone_options: localized_options(app, &TONES, tone_option_key),
        access_options: localized_options(app, &ACCESS_MODES, access_option_key),
        memories: count_text_in(&app.language, memories.as_ref().and_then(Json::as_array).map(|m| m.len() as f64)),
    }
    .to_value())
}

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
                let d = to_career_draft(c, i);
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

fn profiles_value(language: &str, profile: Fetched, materials: Option<&Json>, heads: &[Fetched], applications: &[Json]) -> Result<Value, ApiFailure> {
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
    },
    Extra {
        profile: Fetched,
        materials: Json,
        heads: Vec<Fetched>,
        applications: Vec<Json>,
    },
}

struct ProfileList {
    phase: ProfilePhase,
}

impl ProfileList {
    fn new() -> ProfileList {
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
                self.phase = ProfilePhase::Heads {
                    profile,
                    materials,
                    applications,
                };
                profile_documents(&ids)
            }
            ProfilePhase::Heads {
                profile,
                materials,
                applications,
            } => {
                let heads = read_all(got);
                let missing = missing_application_ids(&shown_documents(&materials), &heads, &applications);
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

fn settings_value(app: &mut App, got: Vec<Fetched>, diagnostics: &str) -> Result<Value, ApiFailure> {
    let mut got = got.into_iter();
    let s = match got.next().unwrap_or(Ok(None)) {
        Ok(Some(value)) if value.is_object() => value,
        Ok(_) => return Err(malformed_failure(200)),
        Err(failure) => return Err(failure),
    };
    let consent = match got.next() {
        Some(Ok(Some(value))) if value.is_object() => Some(value),
        Some(Ok(_)) => return Err(malformed_failure(200)),
        _ => None,
    };
    let tone = TONES
        .iter()
        .copied()
        .find(|t| Some(*t) == s.get("defaultTone").and_then(Json::as_str))
        .unwrap_or(TONES[0]);
    let locale = LANGS
        .iter()
        .copied()
        .find(|l| Some(*l) == s.get("locale").and_then(Json::as_str))
        .unwrap_or(LANGS[0]);
    let tone_label = app_text(app, &tone_option_key(tone), &[]);
    let screen = app_text(app, "tab.my", &[]);
    let memory = consent.as_ref().and_then(|c| c.get("conversationMemory"));
    Ok(shapes::MySettings {
        loaded: true,
        initial: String::new(),
        name: String::new(),
        profile_public: on(&s, "profilePublic"),
        notifications: NOTIFY_ROWS
            .iter()
            .map(|(key, label, sub)| shapes::MyNotify {
                key: (*key).into(),
                label: app_text(app, label, &[]),
                sub: if sub.is_empty() { String::new() } else { app_text(app, sub, &[]) },
                on: on(&s, key),
            })
            .collect(),
        marketing: consent_marketing(consent.as_ref()),
        conversation_memory: memory.is_some_and(|m| on(m, "enabled")),
        memory_covers_saved: memory.and_then(|m| m.get("coversSavedMemories")).and_then(Json::as_bool).unwrap_or_default(),
        memory_consent_version: memory.map(|m| json_text(m, "consentVersion")).unwrap_or_default(),
        read_files: on(&s, READ_FILES_KEY),
        locale_key: locale.into(),
        locale_label: app_text(app, &language_option_key(locale), &[]),
        locale_options: localized_options(app, &LANGS, language_option_key),
        theme_options: localized_options(app, &THEMES, theme_option_key),
        tone_key: tone.into(),
        tone_label: app_text(app, "my.support.tone", &[("label", &tone_label)]),
        tone_options: localized_options(app, &TONES, tone_option_key),
        support_url: {
            let os = crate::shared::infra::platform::os_label();
            let context = SupportContext {
                version: &app.version,
                build: &app.build,
                screen: &screen,
                os: &os,
                diagnostics,
            };
            support_mail_in(&app.language, operator(), &context)
        },
        support_body: {
            let os = crate::shared::infra::platform::os_label();
            let context = SupportContext {
                version: &app.version,
                build: &app.build,
                screen: &screen,
                os: &os,
                diagnostics,
            };
            support_body_in(&app.language, &context)
        },
        business: business_lines(&app.language, operator()),
    }
    .to_value())
}

fn ai_transfer_date(language: &str, zone: crate::shared::utils::time::Zone, at: &str) -> String {
    if at.is_empty() {
        return String::new();
    }
    let Some(day) = zone.parse(at) else {
        return String::new();
    };
    catalog_text(
        language,
        "my.date.ymd",
        &[
            ("year", &day.year.to_string()),
            ("month", &day.month.to_string()),
            ("day", &day.day.to_string()),
        ],
    )
}

fn ai_transfer_state(app: &mut App, store: &Store, now: f64, mut got: Vec<Fetched>) -> Result<Value, ApiFailure> {
    let pending = app.ai_transfer_off_at > 0.0 && now < app.ai_transfer_off_at + AI_TRANSFER_OFF_TIMEOUT_MS;
    let consents = match got.pop() {
        Some(Ok(Some(value))) if value.is_object() => Some(value),
        _ => None,
    };
    let Some(consents) = consents else {
        return Ok(shapes::AiTransferState {
            loaded: false,
            pending,
            ..Default::default()
        }
        .to_value());
    };
    let transfer = consents.get("aiTransfer");
    let version = transfer.and_then(|t| t.get("version")).and_then(Json::as_str).unwrap_or_default().to_string();
    let at = transfer.and_then(|t| t.get("at")).and_then(Json::as_str).unwrap_or_default().to_string();
    let valid = transfer.and_then(|t| t.get("aiTransferValid")).and_then(Json::as_bool).unwrap_or_default();
    let on = !version.is_empty();
    let zone = app.time_zone(store);
    let date = if on { ai_transfer_date(&app.language, zone, &at) } else { String::new() };
    Ok(shapes::AiTransferState {
        loaded: true,
        on,
        version,
        at,
        date,
        valid,
        pending,
    }
    .to_value())
}

enum SettingsStep {
    SignIns(String),
    Read,
    Run(Steps),
}

pub struct Settings {
    step: SettingsStep,
}

impl Settings {
    fn new() -> Settings {
        Settings { step: SettingsStep::Read }
    }
}

fn stored_json(value: &Json) -> Option<Json> {
    let bytes = exact_runner::agent::unbase64(value.get("base64")?.as_str()?)?;
    serde_json::from_slice(&bytes).ok()
}

impl Flow for Settings {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match &mut self.step {
            SettingsStep::Read => {
                let startup = match got {
                    Got::Start => return Next::Need(Need::Storage("fs.readFile", json!({ "path": crate::app::diagnostics::FILE }))),
                    Got::Storage(Ok(value)) => stored_json(&value)
                        .map(|value| crate::app::diagnostics::startup_diagnostics(&value))
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                self.step = SettingsStep::SignIns(startup);
                Next::Need(Need::Storage("fs.readFile", json!({ "path": crate::app::diagnostics::SIGN_IN_FILE })))
            }
            SettingsStep::SignIns(startup) => {
                let sign_ins = match got {
                    Got::Storage(Ok(value)) => stored_json(&value)
                        .map(|value| crate::app::diagnostics::sign_in_diagnostics(&value))
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                let diagnostics = [std::mem::take(startup), sign_ins]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                let steps = Steps::new(vec![get_settings().or_stop(), get_consents()], move |app, _, _, got| {
                    settings_value(app, got, &diagnostics)
                })
                .parallel();
                self.step = SettingsStep::Run(steps);
                self.step(app, store, now, Got::Start)
            }
            SettingsStep::Run(steps) => steps.step(app, store, now, got),
        }
    }

    fn cancel(&mut self, app: &mut App) {
        if let SettingsStep::Run(steps) = &mut self.step {
            steps.cancel(app);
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

struct Phone {
    then: Box<dyn FnMut(String) -> Next + Send>,
    asked: u8,
    failed: Box<dyn Fn(&ApiFailure) -> Next + Send>,
}

impl Flow for Phone {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        self.asked += 1;
        if self.asked == 1 {
            return get_contact();
        }
        if self.asked > 2 {
            return match data_of(got) {
                Ok(_) => Next::Done(Reply::Answer(Ok(ok()))),
                Err(f) => (self.failed)(&f),
            };
        }
        match data_of(got) {
            Ok(contact) => {
                let e164 = to_e164(&contact.as_ref().map(|c| json_text(c, "phone")).unwrap_or_default());
                if e164.is_empty() {
                    return (self.failed)(&invalid("PHONE_MISSING"));
                }
                (self.then)(e164)
            }
            Err(f) => (self.failed)(&f),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Delete {
    Contact,
    Verify,
    Provider,
    Apple,
    Remove,
    Forget,
}

struct DeleteAccount {
    code: String,
    step: Delete,
    forget: AccountDeleted,
    apple: bool,
}

impl DeleteAccount {
    fn error(message: &str) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::ReplyShapes {
            ok: false,
            error: message.into(),
        }
        .to_value())))
    }
}

impl Flow for DeleteAccount {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let answer = |v: Value| Next::Done(Reply::Answer(Ok(v)));
        match self.step {
            Delete::Contact if got == Got::Start => get_contact(),
            Delete::Contact => match data_of(got) {
                Ok(contact) => {
                    let phone = to_e164(&contact.as_ref().map(|c| json_text(c, "phone")).unwrap_or_default());
                    if phone.is_empty() {
                        return answer(reply_value_in(
                            app,
                            Some(&invalid("PHONE_MISSING")),
                            "my.reply.deleteFailed",
                            "auth.otp.invalid",
                        ));
                    }
                    self.step = Delete::Verify;
                    post_phone_verify(&phone, &self.code)
                }
                Err(f) => answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "auth.otp.invalid")),
            },
            Delete::Verify => match data_of(got).and_then(|v| session_of(&v.unwrap_or_default(), now)) {
                Ok(session) => {
                    let _ = app.auth.sessions.renew(store, session);
                    self.step = Delete::Provider;
                    get_me()
                }
                Err(f) => answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "auth.otp.invalid")),
            },
            Delete::Provider => match data_of(got) {
                Ok(me) => {
                    let provider = me.as_ref().map(|v| json_text(v, "provider")).unwrap_or_default();
                    if provider != "apple" {
                        self.step = Delete::Remove;
                        return delete_me(None);
                    }
                    let nonce = app.auth.key(store);
                    match apple_request(&nonce) {
                        Some(request) => {
                            self.step = Delete::Apple;
                            Next::Need(Need::Native(request))
                        }
                        None => {
                            note_sign_in(app, "request", "", None);
                            Self::error(&app_text(app, "my.delete.appleFailed", &[]))
                        }
                    }
                }
                Err(f) => answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "my.reply.later")),
            },
            Delete::Apple => match got {
                Got::Native(outcome) => match apple_authorization_code(app, &outcome) {
                    AppleCode::Code(code) => {
                        self.step = Delete::Remove;
                        self.apple = true;
                        delete_me(Some(&code))
                    }
                    AppleCode::Cancelled => Self::error(&app_text(app, "my.delete.appleCancelled", &[])),
                    AppleCode::Failed => Self::error(&app_text(app, "my.delete.appleFailed", &[])),
                },
                _ => {
                    note_sign_in(app, "request", "", None);
                    Self::error(&app_text(app, "my.delete.appleFailed", &[]))
                }
            },
            Delete::Remove => match data_of(got) {
                Ok(_) => {
                    self.step = Delete::Forget;
                    match self.forget.step(app, store, now, Got::Start) {
                        Next::Done(_) => answer(ok()),
                        need => need,
                    }
                }
                Err(f) => {
                    if self.apple {
                        note_sign_in(app, "server", &failure_code(&f), None);
                    }
                    answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "my.reply.later"))
                }
            },
            Delete::Forget => match self.forget.step(app, store, now, got) {
                Next::Done(_) => answer(ok()),
                need => need,
            },
        }
    }
}

fn google_integration_value(app: &App, got: Fetched, now: f64, zone: Zone) -> Value {
    let value = match got {
        Ok(Some(body)) => {
            let wire = google_integration(&body);
            let state = google_connection_state(&wire);
            let consent_current = wire.consent_required && consent_version_is_current(&wire.consent_version);
            shapes::GoogleConnection {
                enabled: wire.enabled,
                connected: wire.connected,
                state: state.as_str().into(),
                status: state.text_in(&app.language),
                synced: google_synced_text_in(&app.language, wire.last_synced_at.as_deref(), now, zone),
                gmail_disabled: wire.gmail_status == "DISABLED",
                error: String::new(),
                consent_required: wire.consent_required,
                consent_version: wire.consent_version,
                consent_current,
            }
        }
        Ok(None) => shapes::GoogleConnection {
            enabled: false,
            connected: false,
            state: GoogleLinkState::Disconnected.as_str().into(),
            status: app_text(app, "common.notConnected", &[]),
            synced: String::new(),
            gmail_disabled: false,
            error: String::new(),
            consent_required: false,
            consent_version: String::new(),
            consent_current: false,
        },
        Err(_) => shapes::GoogleConnection {
            enabled: false,
            connected: false,
            state: GoogleLinkState::Disconnected.as_str().into(),
            status: app_text(app, "common.notConnected", &[]),
            synced: String::new(),
            gmail_disabled: false,
            error: app_text(app, GOOGLE_STATUS_FAILED, &[]),
            consent_required: false,
            consent_version: String::new(),
            consent_current: false,
        },
    };
    value.to_value()
}

const USAGE_CSV_PATH: &str = "app:/cache/share/usage.csv";
const USAGE_CSV_NAME: &str = "usage.csv";

struct UsageSummaryFlow {
    period: String,
    tz: String,
    asked: bool,
}

impl Flow for UsageSummaryFlow {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if !self.asked {
            self.asked = true;
            let (from, to) = usage_range(&self.period, now, app.time_zone(store));
            return usage_summary_next(&self.period, &from, &to, &self.tz);
        }
        let answer = match usage_summary_response(got) {
            Ok((status, Some(body))) => match usage_summary(&body) {
                Some(summary) => {
                    if summary.dropped > 0 {
                        note_dropped(app, "my", summary.dropped);
                    }
                    let models = aggregate_models(&summary.buckets);
                    Ok(shapes::MyUsageSummary {
                        has_usage: has_usage(&summary.buckets),
                        buckets: summary
                            .buckets
                            .iter()
                            .map(|b| shapes::MyUsageBucket {
                                label: usage_bucket_label(&b.start, &self.period, app.time_zone(store)),
                                total_text: credits_text_in(&app.language, b.total_micro_credits),
                            })
                            .collect(),
                        models: models
                            .iter()
                            .map(|m| {
                                let browser = m.model == "browser";
                                shapes::MyUsageModel {
                                    model: if browser {
                                        catalog_text(&app.language, "usage.browser", &[])
                                    } else {
                                        m.model.clone()
                                    },
                                    credits_text: credits_text_in(&app.language, m.settled_micro_credits),
                                    input_tokens: if browser { String::new() } else { usage_tokens_text(m.input_tokens) },
                                    output_tokens: if browser { String::new() } else { usage_tokens_text(m.output_tokens) },
                                }
                            })
                            .collect(),
                    }
                    .to_value())
                }
                None => Err(malformed_failure(status)),
            },
            Ok((status, None)) => Err(malformed_failure(status)),
            Err(failure) => Err(failure),
        };
        Next::Done(Reply::Answer(answer))
    }
}

struct UsageCsvFlow {
    period: String,
    tz: String,
    step: u8,
}

impl Flow for UsageCsvFlow {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.step {
            0 => {
                self.step = 1;
                Next::Need(Need::Storage("fs.mkdir", json!({ "path": SHARE_DIR })))
            }
            1 => {
                self.step = 2;
                let (from, to) = usage_range(&self.period, now, app.time_zone(store));
                usage_csv_next(&self.period, &from, &to, &self.tz, USAGE_CSV_PATH)
            }
            _ => {
                let saved = if usage_csv_written(got) {
                    shapes::SavedFile {
                        ok: true,
                        path: USAGE_CSV_PATH.into(),
                        name: USAGE_CSV_NAME.into(),
                        error_title: String::new(),
                        error_body: String::new(),
                    }
                } else {
                    shapes::SavedFile {
                        ok: false,
                        path: String::new(),
                        name: USAGE_CSV_NAME.into(),
                        error_title: String::new(),
                        error_body: String::new(),
                    }
                };
                Next::Done(Reply::Answer(Ok(saved.to_value())))
            }
        }
    }
}

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    if let Some(flow) = feedback::start(source, args) {
        return Some(Ok(Start::Flow(flow)));
    }
    match source {
        "meHome" => flow(
            Steps::new(vec![get_profile(), get_billing(), get_settings(), get_memories()], |app, store, _, got| {
                home(app, store, got)
            })
            .parallel(),
        ),
        "meSetTalk" => flow(write(app.language.clone(), patch_settings(json!({ text(args, 0): text(args, 1) })), None)),
        "meMemories" => flow(Steps::new(vec![get_memories()], |app, store, now, mut got| {
            let zone = app.time_zone(store);
            let rows = got.remove(0)?;
            Ok(shapes::MyMemories {
                loaded: true,
                items: list(rows.as_ref(), |m| {
                    Some(shapes::MyMemory {
                        id: json_text(m, "id"),
                        text: json_text(m, "text"),
                        ago: ago_text_in(&app.language, &json_text(m, "updatedAt"), now, zone),
                        updated_at: json_text(m, "updatedAt"),
                        source: memory_source(&app.language, m),
                    })
                }),
            }
            .to_value())
        })),
        "meMemoryTopics" => flow(Steps::new(vec![get_memory_topics()], |_, _, _, mut got| {
            let rows = got.remove(0)?;
            Ok(shapes::MyMemoryTopics {
                loaded: true,
                items: list(rows.as_ref(), |m| {
                    Some(shapes::MyMemoryTopic {
                        id: json_text(m, "id"),
                        title: json_text(m, "title"),
                        body: json_text(m, "body"),
                        bot_id: opt_text(m, "botId"),
                        created_at: json_text(m, "createdAt"),
                        updated_at: json_text(m, "updatedAt"),
                    })
                }),
            }
            .to_value())
        })),
        "meRemoveMemoryTopic" => {
            let language = app.language.clone();
            let id = text(args, 0);
            flow(Steps::new(vec![delete_memory_topic(&id)], move |_, _, _, got| {
                Ok(match &got[0] {
                    Ok(_) => ok(),
                    Err(failure) if failure.status == 404 && failure.code == "NOT_FOUND" => ok(),
                    Err(_) => refused(failed_text_in(&language, "my.failed.memoryRemove")),
                })
            }))
        }
        "meEditMemory" => {
            let id = text(args, 0);
            let draft = text(args, 1);
            let expected = text(args, 2);
            flow(Steps::new(vec![patch_memory(&id, &draft, &expected)], move |app, _, _, got| {
                let state = MemoryEditState {
                    editing: id.clone(),
                    draft: draft.clone(),
                    original_updated_at: expected.clone(),
                    saving: true,
                    ..Default::default()
                };
                let state = match &got[0] {
                    Ok(Some(memory)) => reduce_in(
                        &app.language,
                        &state,
                        &MemoryEditEvent::Saved {
                            updated_at: json_text(memory, "updatedAt"),
                        },
                    ),
                    Ok(None) => reduce_in(
                        &app.language,
                        &state,
                        &MemoryEditEvent::SaveFailed {
                            error: failed_text_in(&app.language, "my.failed.memoryUpdate"),
                        },
                    ),
                    Err(failure) => match memory_conflict(failure) {
                        Some(server) => reduce_in(&app.language, &state, &MemoryEditEvent::Conflicted(server)),
                        None => reduce_in(
                            &app.language,
                            &state,
                            &MemoryEditEvent::SaveFailed {
                                error: failed_text_in(&app.language, "my.failed.memoryUpdate"),
                            },
                        ),
                    },
                };
                Ok(memory_edit_reply(&state))
            }))
        }
        "meRemoveMemory" => flow(write(
            app.language.clone(),
            delete_memory(&text(args, 0)),
            Some(failed_text_in(&app.language, "my.failed.memoryRemove")),
        )),
        "meClearMemories" => flow(write(
            app.language.clone(),
            delete_memories(),
            Some(failed_text_in(&app.language, "my.failed.memoryRemove")),
        )),
        "meClearConversationMemories" => flow(write(
            app.language.clone(),
            delete_conversation_memories(),
            Some(failed_text_in(&app.language, "my.failed.conversationMemoryRemove")),
        )),
        "meProfile" => flow(DropLog::new(Tracked::<_, ValuePark>::new(
            Steps::new(vec![get_profile()], |app, _, _, mut got| profile_value(app, got.remove(0))),
            StepKind::Me,
        ))),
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
        "meInvites" => flow(Invites {
            step: 0,
            admitted: false,
            left: 0.0,
        }),
        "meCreateInvite" => flow(Steps::new(vec![post_invite()], |app, _, _, got| {
            Ok(match &got[0] {
                Ok(invite) => shapes::MyInviteReply {
                    ok: true,
                    error: String::new(),
                    url: invite.as_ref().map(|i| json_text(i, "url")).unwrap_or_default(),
                },
                Err(f) => shapes::MyInviteReply {
                    ok: false,
                    error: reply_for_in(&app.language, Some(f), "my.reply.later", "my.reply.later").error,
                    url: String::new(),
                },
            }
            .to_value())
        })),
        "meSettings" => flow(Settings::new()),
        "meSetConversationMemory" => {
            let on = flag(args, 0);
            let version = text(args, 1);
            let mut body = json!({ "conversationMemory": on });
            if on && !version.is_empty() {
                body["conversationMemoryVersion"] = json!(version);
            }
            flow(write(app.language.clone(), put_consents(body), Some(app_text(app, "my.failed.memory", &[]))))
        }
        "meAiTransfer" => flow(Steps::new(vec![get_consents()], |app, store, now, got| ai_transfer_state(app, store, now, got))),
        "meSetAiTransfer" => {
            let now = crate::app::runtime::now(store);
            if app.ai_transfer_off_at > 0.0 && now < app.ai_transfer_off_at + AI_TRANSFER_OFF_TIMEOUT_MS {
                return now_value(
                    shapes::AiTransferReply {
                        ok: false,
                        error: String::new(),
                        pending: true,
                    }
                    .to_value(),
                );
            }
            app.ai_transfer_off_at = now;
            flow(Steps::new(vec![put_ai_transfer_off()], |app, _, _, got| {
                app.ai_transfer_off_at = 0.0;
                let ok = matches!(&got[0], Ok(_));
                Ok(shapes::AiTransferReply {
                    ok,
                    error: if ok { String::new() } else { app_text(app, "my.failed.aiTransfer", &[]) },
                    pending: false,
                }
                .to_value())
            }))
        }
        "meAgreeAiTransfer" => flow(Steps::new(vec![put_ai_transfer_agree()], |app, _, _, got| {
            let ok = matches!(&got[0], Ok(_));
            if ok {
                app.gate.clear_consent();
            }
            Ok(shapes::ReplyShapes {
                ok,
                error: if ok { String::new() } else { app_text(app, "my.failed.aiTransfer", &[]) },
            }
            .to_value())
        })),
        "meSetMarketing" => {
            let on = flag(args, 0);
            flow(Steps::new(vec![put_terms_consent(json!({ "marketing": on }))], move |app, store, now, got| {
                let zone = app.time_zone(store);
                Ok(match &got[0] {
                    Ok(consent) => {
                        let terms = consent.as_ref().and_then(|c| c.get("terms")).cloned().unwrap_or_default();
                        let marketing = terms.get("marketing").and_then(Json::as_bool).unwrap_or(on);
                        shapes::MarketingReply {
                            ok: true,
                            error: String::new(),
                            message: marketing_result_in(&app.language, marketing, terms.get("marketingAt").and_then(Json::as_str), &zone.at(now)),
                        }
                    }
                    Err(_) => shapes::MarketingReply {
                        ok: false,
                        error: app_text(app, "my.failed.marketing", &[]),
                        message: String::new(),
                    },
                }
                .to_value())
            }))
        }
        "meSetProductUpdates" => {
            let on = flag(args, 0);
            flow(Steps::new(vec![put_consents(json!({ "marketing": on }))], move |app, store, now, got| {
                let zone = app.time_zone(store);
                Ok(match &got[0] {
                    Ok(consent) => shapes::MarketingReply {
                        ok: true,
                        error: String::new(),
                        message: if on {
                            marketing_opt_in_notice_in(&app.language, consent_marketing_at(consent.as_ref()), &zone.at(now))
                        } else {
                            String::new()
                        },
                    },
                    Err(_) => shapes::MarketingReply {
                        ok: false,
                        error: app_text(app, "my.failed.marketing", &[]),
                        message: String::new(),
                    },
                }
                .to_value())
            }))
        }
        "meSetNotify" => flow(write(app.language.clone(), patch_settings(json!({ text(args, 0): flag(args, 1) })), None)),
        "meLogout" => flow(Then::new(SignOut::default(), Steps::new(vec![], |_, _, _, _| Ok(ok())))),
        "meSendCode" => {
            let language = app.language.clone();
            flow(Phone {
                asked: 0,
                then: Box::new(|phone| post_phone_send(&phone)),
                failed: Box::new(move |f| {
                    Next::Done(Reply::Answer(Ok(refused(
                        reply_for_in(&language, Some(f), "my.reply.later", "my.reply.later").error,
                    ))))
                }),
            })
        }
        "meDeleteAccount" => flow(SignInLog::new(DeleteAccount {
            code: text(args, 0),
            step: Delete::Contact,
            forget: AccountDeleted::default(),
            apple: false,
        })),
        "mePhone" => flow(Steps::new(vec![get_phone()], |_, _, _, got| {
            let raw = match got.first() {
                Some(Ok(Some(contact))) => json_text(contact, "phone"),
                _ => String::new(),
            };
            Ok(shapes::MyPhone { phone: phone_text(&raw) }.to_value())
        })),
        "meDesk" => now_value(
            shapes::MyDesk {
                business: business_lines(&app.language, operator()),
                paid: paid_lines(),
            }
            .to_value(),
        ),
        "meGoogleIntegration" => flow(Steps::new(vec![get_google_integration()], |app, store, now, mut got| {
            let zone = app.time_zone(store);
            Ok(google_integration_value(app, got.remove(0), now, zone))
        })),
        "meGoogleReconnect" => flow(GoogleReconnect::new()),
        "meGoogleSync" => flow(Steps::new(vec![sync_google()], |_, _, _, mut got| Ok(google::sync_value(got.remove(0))))),
        "meGoogleDisconnect" => flow(Steps::new(vec![delete_google()], |app, _, _, mut got| {
            Ok(google::disconnect_value(&app.language, got.remove(0)))
        })),
        "connectionConsent" => flow(consent::ConnectionConsent::new(text(args, 0))),
        "connectionConsentGrant" => now_value(consent::grant_value(app)),
        "setConnectionConsentGrant" => now_value(consent::set_grant(app, &text(args, 0), &text(args, 1))),
        "consumeConnectionConsent" => now_value(consent::use_grant(app, &text(args, 0), &text(args, 1))),
        "clearConnectionConsent" => now_value(consent::clear_grant(app)),
        "notionIntegration" => flow(Steps::new(vec![get_notion_integration()], |_, _, _, mut got| {
            notion::integration_value(got.remove(0))
        })),
        "notionConnect" => flow(NotionConnect::new()),
        "notionDisconnect" => flow(Steps::new(vec![delete_notion()], |app, _, _, mut got| {
            Ok(notion::disconnect_value(&app.language, got.remove(0)))
        })),
        "notionSearch" => {
            let query: String = text(args, 0).chars().take(200).collect();
            let cursor = text(args, 1);
            let append = flag(args, 2);
            app.notion_search_seq = app.notion_search_seq.wrapping_add(1);
            let seq = app.notion_search_seq;
            flow(Steps::new(vec![get_notion_search(&query, &cursor)], move |app, store, now, mut got| {
                let zone = app.time_zone(store);
                let stale = seq < app.notion_search_seq;
                Ok(notion::search_value(app, zone, now, seq, append, stale, got.remove(0)))
            }))
        }
        "notionSavePages" => {
            let pages = args.first().and_then(Vec::<String>::from_value).unwrap_or_default();
            let removed = args.get(1).and_then(Vec::<String>::from_value).unwrap_or_default();
            flow(notion::NotionSavePages::new(pages, removed))
        }
        "notionImportPage" => {
            let page_id = text(args, 0);
            let mut key = text(args, 1);
            let now = store.clock_ms();
            app.notion_importing.retain(|(_, at)| now - *at < notion::IMPORT_GUARD_MS);
            if app.notion_importing.iter().any(|(id, _)| id == &page_id) {
                return now_value(
                    shapes::NotionImportRow {
                        page_id,
                        ok: false,
                        error: String::new(),
                        reconnect: false,
                        to_connections: false,
                        skipped: true,
                        source_id: String::new(),
                        title: String::new(),
                        text: String::new(),
                        key,
                    }
                    .to_value(),
                );
            }
            if key.is_empty() {
                match random_uuid(store) {
                    Ok(uuid) => key = uuid,
                    Err(_) => {
                        return now_value(
                            shapes::NotionImportRow {
                                page_id: page_id.clone(),
                                ok: false,
                                error: app_text(app, notion::IMPORT_FAILED, &[]),
                                reconnect: false,
                                to_connections: false,
                                skipped: false,
                                source_id: String::new(),
                                title: String::new(),
                                text: String::new(),
                                key: String::new(),
                            }
                            .to_value(),
                        );
                    }
                }
            }
            app.notion_importing.push((page_id.clone(), now));
            let fetch = post_notion_import(&page_id).header("Idempotency-Key", &key);
            let steps = Steps::new(vec![fetch], move |app, _, _, mut got| {
                Ok(notion::import_row(&app.language, &page_id, &key, got.remove(0)))
            });
            flow(notion::NotionImportPage::new(text(args, 0), steps))
        }
        "notionDeletePage" => flow(Steps::new(vec![delete_notion_page(&text(args, 0))], |app, _, _, mut got| {
            Ok(notion::delete_page_value(&app.language, got.remove(0)))
        })),
        "driveIntegration" => flow(Steps::new(vec![get_drive_integration()], |_, _, _, mut got| {
            drive::integration_value(got.remove(0))
        })),
        "driveConnect" => flow(DriveConnect::new()),
        "driveImport" => {
            let file_id = text(args, 0);
            flow(Steps::new(vec![post_drive_import(&file_id)], |app, _, _, mut got| {
                Ok(drive::import_value(&app.language, got.remove(0)))
            }))
        }
        "driveRemoveFile" => {
            let file_id = text(args, 0);
            flow(Steps::new(vec![delete_drive_file(&file_id)], |app, _, _, mut got| {
                Ok(drive::remove_value(&app.language, got.remove(0)))
            }))
        }
        "driveDisconnect" => flow(Steps::new(vec![delete_drive()], |app, _, _, mut got| {
            Ok(drive::disconnect_value(&app.language, got.remove(0)))
        })),
        "meUsage" => {
            let period = text(args, 0);
            let period = if UsagePeriod::of(&period).is_some() {
                period
            } else {
                UsagePeriod::Month.as_str().into()
            };
            flow(UsageSummaryFlow {
                period,
                tz: text(args, 1),
                asked: false,
            })
        }
        "meUsageCsv" => {
            let period = text(args, 0);
            let period = if UsagePeriod::of(&period).is_some() {
                period
            } else {
                UsagePeriod::Month.as_str().into()
            };
            flow(UsageCsvFlow {
                period,
                tz: text(args, 1),
                step: 0,
            })
        }
        _ => None,
    }
}

struct Invites {
    step: u8,
    admitted: bool,
    left: f64,
}

impl Flow for Invites {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let done = |admitted: bool, left: f64, links: Vec<shapes::MyInviteLink>| {
            Next::Done(Reply::Answer(Ok(shapes::MyInvites {
                loaded: true,
                admitted,
                left,
                left_text: invites_left_text_in(&app.language, left),
                links,
            }
            .to_value())))
        };
        match self.step {
            0 => {
                self.step = 1;
                get_bot_access()
            }
            1 => match data_of(got) {
                Ok(access) => {
                    let access = access.unwrap_or_default();
                    self.admitted = status_of(&access) == BotAccessStatus::Admitted;
                    self.left = access
                        .get("invitesLeft")
                        .and_then(Json::as_f64)
                        .unwrap_or_default()
                        .min(INVITE_LIMIT as f64)
                        .max(0.0);
                    if !self.admitted {
                        return done(false, self.left, vec![]);
                    }
                    self.step = 2;
                    get_invites()
                }
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            },
            _ => match data_of(got) {
                Ok(links) => done(
                    true,
                    self.left,
                    list(links.as_ref(), |l| {
                        Some(shapes::MyInviteLink {
                            code: json_text(l, "code"),
                            url: json_text(l, "url"),
                            used: l.get("usedAt").is_some_and(|u| !u.is_null()),
                        })
                    }),
                ),
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            },
        }
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a me answer")),
    }
}

#[cfg(test)]
mod profile_list_tests {
    use super::{profiles_value, ProfileList};
    use crate::app::flow::Reply;
    use crate::app::kit::{json as reply, world};
    use crate::shapes::ContractValue;
    use serde_json::json;

    fn ok(body: serde_json::Value) -> super::Fetched {
        Ok(Some(body))
    }

    fn profile() -> serde_json::Value {
        json!({
            "displayName": "김푸시",
            "headline": "백엔드 개발자",
            "tenureYears": 3,
            "careers": [{"company": "푸시", "role": "개발자", "startedOn": "2020-03-01", "endedOn": null}]
        })
    }

    fn materials() -> serde_json::Value {
        json!({
            "sections": [{
                "section": "doc",
                "items": [
                    {"kind": "document", "id": "doc-resume", "title": "이력서 v3"},
                    {"kind": "file", "id": "file-1", "title": "포트폴리오.pdf"},
                    {"kind": "document", "id": "doc-intro", "title": "경력 소개"},
                    {"kind": "document", "id": "doc-plain", "title": "기본 이력서"}
                ]
            }]
        })
    }

    fn applications() -> Vec<serde_json::Value> {
        vec![
            json!({ "id": "app-toss", "company": "토스", "title": "서버 개발자" }),
            json!({ "id": "app-carrot", "company": "당근", "title": "백엔드 엔지니어" }),
            json!({ "id": "app-musinsa", "company": "무신사", "title": "플랫폼 개발자" }),
        ]
    }

    fn heads() -> Vec<super::Fetched> {
        vec![
            ok(json!({ "id": "doc-resume", "applicationId": "app-toss" })),
            ok(json!({ "id": "doc-intro", "applicationId": "app-carrot", "applicationIds": ["app-musinsa"] })),
            ok(json!({ "id": "doc-plain", "applicationId": null })),
        ]
    }

    fn cards(value: exact_runner::Value) -> crate::shapes::MyProfileList {
        crate::shapes::MyProfileList::from_value(&value).expect("list")
    }

    #[test]
    fn a_document_card_names_the_application_it_was_made_for() {
        let value = profiles_value("ko", ok(profile()), Some(&materials()), &heads(), &applications()).expect("cards");
        let list = cards(value);
        let roles: Vec<&str> = list.items.iter().map(|card| card.role.as_str()).collect();
        assert_eq!(roles, ["개발자", "토스 · 서버 개발자", "당근 · 백엔드 엔지니어 외 1곳", "지원한 곳이 없어요"]);
        assert_eq!(list.items[0].detail, "3년차");
        let mut unsaved = profile();
        unsaved.as_object_mut().expect("profile").remove("tenureYears");
        let bare = cards(profiles_value("ko", ok(unsaved), Some(&materials()), &heads(), &applications()).expect("cards"));
        assert_eq!(bare.items[0].detail, "");
        assert_eq!(
            list.items.iter().map(|card| card.id.as_str()).collect::<Vec<_>>(),
            ["base", "doc-resume", "doc-intro", "doc-plain"]
        );
    }

    #[test]
    fn a_company_or_a_title_alone_is_still_the_target_and_a_blank_application_is_not() {
        let materials = json!({
            "sections": [{ "section": "doc", "items": [
                {"kind": "document", "id": "doc-co", "title": "회사만"},
                {"kind": "document", "id": "doc-job", "title": "공고만"},
                {"kind": "document", "id": "doc-blank", "title": "빈 지원"}
            ]}]
        });
        let heads = vec![
            ok(json!({ "applicationId": "a1" })),
            ok(json!({ "applicationId": "a2" })),
            ok(json!({ "applicationId": "a3" })),
        ];
        let applications = vec![
            json!({ "id": "a1", "company": "토스", "title": "" }),
            json!({ "id": "a2", "company": "", "title": "서버 개발자" }),
            json!({ "id": "a3", "company": "  ", "title": "" }),
        ];
        let list = cards(profiles_value("ko", ok(profile()), Some(&materials), &heads, &applications).expect("cards"));
        let roles: Vec<&str> = list.items.iter().skip(1).map(|card| card.role.as_str()).collect();
        assert_eq!(roles, ["토스", "서버 개발자", "지원한 곳이 없어요"]);
    }

    #[test]
    fn a_materials_failure_still_keeps_the_base_profile() {
        let value = profiles_value("ko", ok(profile()), None, &[], &[]).expect("base card");
        let list = cards(value);
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].id, "base");
    }

    #[test]
    fn the_list_reads_each_document_and_any_application_missing_from_the_first_page() {
        let mut w = world(|_, path, _| {
            let body = match path.split('?').next().unwrap_or(path) {
                "/me/profile" => profile(),
                "/materials" => materials(),
                "/applications" => json!([{ "id": "app-toss", "company": "토스", "title": "서버 개발자" }]),
                "/documents/doc-resume" => json!({ "id": "doc-resume", "title": "이력서 v3", "applicationId": "app-toss" }),
                "/documents/doc-intro" => json!({ "id": "doc-intro", "applicationId": "app-carrot" }),
                "/documents/doc-plain" => json!({ "id": "doc-plain", "applicationId": null }),
                "/applications/app-carrot" => json!({ "id": "app-carrot", "company": "당근", "title": "백엔드 엔지니어" }),
                _ => json!(null),
            };
            reply(200, json!({ "data": body }))
        });
        let Reply::Answer(Ok(value)) = w.run(ProfileList::new()) else {
            panic!("answer")
        };
        let list = cards(value);
        assert_eq!(list.items[1].role, "토스 · 서버 개발자");
        assert_eq!(list.items[2].role, "당근 · 백엔드 엔지니어");
        assert_eq!(list.items[3].role, "지원한 곳이 없어요");
        let paths = w.paths();
        assert!(paths.iter().any(|path| path.contains("/documents/doc-resume")));
        assert!(paths.iter().any(|path| path.contains("/applications/app-carrot")));
        assert!(!paths.iter().any(|path| path.contains("/applications/app-toss")));
    }
}

#[cfg(test)]
mod memory_edit_tests {
    use super::*;

    #[test]
    fn a_memory_source_says_whether_its_conversation_is_gone() {
        assert_eq!(memory_source("ko", &json!({ "sourceConversationId": "c1" })), "대화에서 저장했어요");
        assert_eq!(memory_source("ko", &json!({ "sourceConversationId": null })), "지운 대화에서 저장했어요");
        assert_eq!(memory_source("ko", &json!({})), "");
    }

    #[test]
    fn a_409_carries_the_current_server_row() {
        let details = json!({ "current": { "text": "서버에서 고친 글", "updatedAt": "v9" } });
        let failure = ApiFailure {
            kind: ErrorKind::Conflict,
            status: 409,
            code: "CONFLICT".into(),
            message: "x".into(),
            user_message: None,
            details: details.as_object().cloned(),
        };
        assert_eq!(
            memory_conflict(&failure),
            Some(ServerMemory {
                text: "서버에서 고친 글".into(),
                updated_at: "v9".into()
            })
        );
        assert_eq!(
            memory_conflict(&ApiFailure {
                status: 500,
                ..failure.clone()
            }),
            None
        );
    }
}

#[cfg(test)]
mod delete_tests;
