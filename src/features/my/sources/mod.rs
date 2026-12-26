use exact_data::crypto::random_uuid;
use exact_runner::{DataError, Store, Value};
use serde_json::Value as Json;

mod account;
mod consent;
mod drive;
mod feedback;
mod google;
mod memory;
mod notion;
mod overlay;
mod profile;
mod profile_write;
mod settings;
mod usage_csv;

pub use drive::{DriveConnect, CALLBACK as DRIVE_CALLBACK};
pub use google::GoogleReconnect;
pub use notion::{NotionConnect, CALLBACK as NOTION_CALLBACK};
pub use overlay::overlay;

use self::settings::{access_option_key, localized_options};
pub(super) use self::settings::{language_option_key, tone_option_key};
use self::usage_csv::UsageCsvFlow;
use super::api::{
    careers, delete_drive, delete_drive_file, delete_google, delete_notion, delete_notion_page, get_drive_integration, get_google_integration, get_memories,
    get_notion_integration, get_notion_search, get_profile, get_settings, google_integration, post_drive_import, post_notion_import, sync_google, tenure,
    usage_summary, usage_summary_next, usage_summary_response,
};
use crate::app::diagnostics::note_dropped;
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::runtime::Start;
use crate::app::steps::{Fetch, Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::billing::{billing as billing_of, get_billing};
use crate::features::my::{
    aggregate_models, consent_version_is_current, count_text_in, credits_text_in, current_role, google_connection_state, google_synced_text_in, has_usage,
    reply_for_in, tenure_text_in, usage_bucket_label, usage_line_text_in, usage_percent, usage_range, usage_tokens_text, GoogleLinkState, UsagePeriod,
    ACCESS_MODES, DEFAULT_ACCESS_MODE, TONES,
};
use crate::features::my::{business_lines, paid_lines};
use crate::features::terms::operator;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{opt_text, text as json_text};
use crate::shared::api::errors::{malformed_failure, ApiFailure, ErrorKind};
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

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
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

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    if let Some(flow) = feedback::start(source, args) {
        return Some(Ok(Start::Flow(flow)));
    }
    if let Some(started) = memory::start(app, store, source, args) {
        return Some(started);
    }
    if let Some(started) = profile::start(app, store, source, args) {
        return Some(started);
    }
    if let Some(started) = settings::start(app, store, source, args) {
        return Some(started);
    }
    if let Some(started) = account::start(app, store, source, args) {
        return Some(started);
    }
    match source {
        "meHome" => flow(
            Steps::new(vec![get_profile(), get_billing(), get_settings(), get_memories()], |app, store, _, got| {
                home(app, store, got)
            })
            .parallel(),
        ),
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
            flow(UsageCsvFlow::new(period, text(args, 1)))
        }
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a me answer")),
    }
}

#[cfg(test)]
mod delete_tests;
#[cfg(test)]
mod profile_list_tests;
