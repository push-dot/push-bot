use super::{flag, flow, now_value, text, write};
use crate::app::flow::{Flow, Got, Need, Next};
use crate::app::runtime::Start;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::my::api::{get_consents, get_settings, on, patch_settings, put_ai_transfer_agree, put_ai_transfer_off, put_consents, put_terms_consent};
use crate::features::my::{
    business_lines, marketing_opt_in_notice_in, marketing_result_in, support_body_in, support_mail_in, SupportContext, AI_TRANSFER_OFF_TIMEOUT_MS, LANGS,
    READ_FILES_KEY, THEMES, TONES,
};
use crate::features::terms::operator_in;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{known_notice, notice_version, text as json_text};
use crate::shared::api::errors::{malformed_failure, ApiFailure};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

const NOTIFY_ROWS: [(&str, &str, &str); 5] = [
    ("notifyDeadline", "my.notify.deadline.label", "my.notify.deadline.sub"),
    ("notifyOffer", "my.notify.offer", ""),
    ("notifyComment", "my.notify.comment", ""),
    ("notifyAiDone", "my.notify.aiDone", "my.notify.aiDoneSub"),
    ("notifyApplicationStage", "my.notify.applicationStage", ""),
];

pub(super) fn localized_options(app: &App, rows: &[&str], key_for: impl Fn(&str) -> String) -> Vec<shapes::MyOption> {
    rows.iter()
        .map(|key| shapes::MyOption {
            key: (*key).into(),
            label: app_text(app, &key_for(key), &[]),
        })
        .collect()
}

pub(in crate::features::my) fn tone_option_key(key: &str) -> String {
    match key {
        "as_is" => "settings.tone.asIs".into(),
        other => format!("settings.tone.{other}"),
    }
}

pub(super) fn access_option_key(key: &str) -> String {
    match key {
        "ALWAYS_ASK" => "settings.access.alwaysAsk".into(),
        "AUTO" => "settings.access.auto".into(),
        _ => "settings.access.bypass".into(),
    }
}

fn theme_option_key(key: &str) -> String {
    format!("my.theme.{key}")
}

pub(in crate::features::my) fn language_option_key(key: &str) -> String {
    format!("language.{key}")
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
            support_mail_in(&app.language, &operator_in(&app.language), &context)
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
        business: business_lines(&app.language, &operator_in(&app.language)),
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
    let notice = notice_version(&consents);
    let newer = on && valid && version == crate::shared::utils::constants::AI_NOTICE_FIRST && notice == crate::shared::utils::constants::AI_NOTICE_NEWEST;
    let shown = if on { known_notice(&version) } else { notice };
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
        notice_version: notice.into(),
        shown_version: shown.into(),
        newer,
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

pub(super) fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meSetTalk" => flow(write(app.language.clone(), patch_settings(json!({ text(args, 0): text(args, 1) })), None)),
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
        "meAgreeAiTransfer" => {
            let version = known_notice(&text(args, 0)).to_string();
            flow(Steps::new(vec![put_ai_transfer_agree(&version)], |app, _, _, got| {
                let ok = matches!(&got[0], Ok(_));
                if ok {
                    app.gate.clear_consent();
                }
                Ok(shapes::ReplyShapes {
                    ok,
                    error: if ok { String::new() } else { app_text(app, "my.failed.aiTransfer", &[]) },
                }
                .to_value())
            }))
        }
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
        _ => None,
    }
}
