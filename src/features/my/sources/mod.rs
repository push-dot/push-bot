use exact_runner::{DataError, Store, Value};
use serde_json::Value as Json;

mod account;
mod connections;
mod consent;
mod delete_with;
mod drive;
mod form_drafts;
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
use super::api::{careers, get_memories, get_profile, get_settings, tenure, usage_summary, usage_summary_next, usage_summary_response};
use crate::app::diagnostics::note_dropped;
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::runtime::Start;
use crate::app::steps::{Fetch, Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::billing::{billing as billing_of, get_billing};
use crate::features::my::{
    aggregate_models, count_text_in, credits_text_in, current_role, has_usage, reply_for_in, tenure_text_in, usage_bucket_label, usage_line_text_in,
    usage_percent, usage_range, usage_tokens_text, UsagePeriod, ACCESS_MODES, DEFAULT_ACCESS_MODE, TONES,
};
use crate::features::my::{business_lines, paid_lines_in};
use crate::features::terms::operator_in;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{opt_text, text as json_text};
use crate::shared::api::errors::{malformed_failure, ApiFailure, ErrorKind};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::initial_of;

pub const SOURCES: [&str; 58] = [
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
    "formDraft",
    "careerDraft",
    "formKeepDraft",
    "careerKeepDraft",
    "formPruneDrafts",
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
    "meDeleteWay",
    "meDeleteAccountWith",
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
                                label: usage_bucket_label(&app.language, &b.start, &self.period, app.time_zone(store)),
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
    if let Some(drafts) = form_drafts::start(source, args) {
        return flow(drafts);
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
    if let Some(started) = connections::start(app, store, source, args) {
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
                business: business_lines(&app.language, &operator_in(&app.language)),
                paid: paid_lines_in(&app.language),
            }
            .to_value(),
        ),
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
