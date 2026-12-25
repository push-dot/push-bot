use exact_runner::{Store, Value};

use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::code::api::{
    code_keys, delete_code_key, get_code_keys, get_sessions, put_code_consent, put_code_key, sessions_counted, CodeKeysWire, SessionWire, COMPANY_ANTHROPIC,
    COMPANY_OPENAI,
};
use crate::features::code::utils::{display_name, duration_text};
use crate::features::my::CODE_KEY_CONSENT_VERSION;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;

const COMPANIES: [(&str, &str, &str); 2] = [(COMPANY_ANTHROPIC, "Anthropic", "anthropic/"), (COMPANY_OPENAI, "OpenAI", "openai/")];
const STATUS_REFUSED: &str = "REFUSED";
const REASON_PLAN_REQUIRED: &str = "PLAN_REQUIRED";

fn page(language: &str, wire: &CodeKeysWire) -> shapes::CodeKeys {
    let rows: Vec<shapes::CodeKeyRow> = COMPANIES
        .iter()
        .filter_map(|(company, name, _)| {
            let key = wire.keys.iter().find(|key| key.company == *company);
            let offer = wire.companies.iter().find(|offer| offer.company == *company);
            let models = offer.map_or_else(Vec::new, |offer| named_apart(&offer.models));
            (wire.available || key.is_some()).then(|| shapes::CodeKeyRow {
                company: company.to_string(),
                name: name.to_string(),
                saved: key.is_some(),
                consent_required: offer.is_none_or(|offer| offer.consent_required),
                consent_current: offer.is_some_and(|offer| offer.consent_version == CODE_KEY_CONSENT_VERSION),
                last4: key.map(|key| key.last4.clone()).unwrap_or_default(),
                default_model: offer
                    .and_then(|offer| offer.default_model.as_deref())
                    .map(|id| {
                        models
                            .iter()
                            .find(|model| model.id == id)
                            .map_or_else(|| display_name(id), |model| model.name.clone())
                    })
                    .unwrap_or_default(),
                models,
                note: match key {
                    Some(key) if key.status == STATUS_REFUSED => catalog_text(language, "codeKeys.refused", &[]),
                    _ => String::new(),
                },
            })
        })
        .collect();
    let blocked = match (wire.available, wire.reason.as_deref()) {
        _ if rows.is_empty() => String::new(),
        (true, _) => String::new(),
        (false, Some(REASON_PLAN_REQUIRED)) => catalog_text(language, "codeKeys.planRequired", &[]),
        (false, _) => catalog_text(language, "codeKeys.unusable", &[]),
    };
    shapes::CodeKeys {
        shown: !rows.is_empty(),
        available: wire.available,
        credits: wire
            .server_credits_per_30_min
            .map_or_else(String::new, |n| catalog_text(language, "codeKeys.credits", &[("n", &format!("{n}"))])),
        blocked,
        rows,
    }
}

fn named_apart(ids: &[String]) -> Vec<shapes::CodeModel> {
    ids.iter()
        .map(|id| {
            let shared = ids.iter().filter(|other| display_name(other) == display_name(id)).count() > 1;
            let own = id.split_once('/').map_or(id.as_str(), |(_, model)| model);
            shapes::CodeModel {
                name: if shared { own.to_string() } else { display_name(id) },
                id: id.clone(),
                ultra: false,
            }
        })
        .collect()
}

fn runs_on_key(session: &SessionWire, company: &str) -> bool {
    let prefix = COMPANIES.iter().find(|(id, ..)| *id == company).map(|(.., prefix)| *prefix);
    session.status == "running"
        && session.key_source == "OWN_KEY"
        && prefix.zip(session.model.as_deref()).is_some_and(|(prefix, model)| model.starts_with(prefix))
}

pub fn list() -> Steps {
    Steps::new(vec![get_code_keys()], |app, _, _, mut got| {
        let body = got.remove(0)?.unwrap_or_default();
        Ok(page(&app.language, &code_keys(&body)).to_value())
    })
}

pub fn runs(company: String) -> Steps {
    Steps::new(vec![get_sessions()], move |_, _, _, mut got| {
        let body = got.remove(0)?.unwrap_or_default();
        let running = sessions_counted(&body).0.iter().any(|session| runs_on_key(session, &company));
        Ok(shapes::CodeKeyRuns { running }.to_value())
    })
}

pub fn delete(language: &str, company: &str) -> Steps {
    let failed = catalog_text(language, "codeKeys.delete.failed", &[]);
    Steps::new(vec![delete_code_key(company)], move |_, _, _, mut got| {
        let ok = got.remove(0).is_ok();
        let reply: Value = shapes::ReplyShapes {
            ok,
            error: if ok { String::new() } else { failed.clone() },
        }
        .to_value();
        Ok(reply)
    })
}

pub fn refusal_text(language: &str, code: &str, company: &str, model: &str, own_key: bool) -> Option<String> {
    let key = match code {
        "CODE_KEY_REFUSED" => "codeKeys.session.refused",
        "CODE_KEY_NO_FUNDS" => "codeKeys.session.noFunds",
        "CODE_KEY_RATE_LIMITED" => "codeKeys.session.rateLimited",
        "CODE_KEY_DELETED" | "CODE_KEY_REQUIRED" => "codeKeys.session.deleted",
        "CODE_KEY_NOT_ALLOWED" => "codeKeys.session.notAllowed",
        "CODE_KEY_CALL_LIMIT" => "codeKeys.session.callLimit",
        "CONNECTION_CONSENT_REQUIRED" if own_key => "codeKeys.session.consent",
        "FEATURE_DISABLED" if own_key => "codeKeys.unusable",
        _ => return None,
    };
    let name = company_name(company)
        .or_else(|| COMPANIES.iter().find(|(.., prefix)| model.starts_with(prefix)).map(|(_, name, _)| *name))
        .unwrap_or_default();
    Some(catalog_text(language, key, &[("company", name)]))
}

fn company_name(company: &str) -> Option<&'static str> {
    COMPANIES.iter().find(|(id, ..)| *id == company).map(|(_, name, _)| *name)
}

fn saved(ok: bool, error: String, terms: bool, consent: bool) -> Next {
    answered(ok, error, terms, consent, false)
}

fn answered(ok: bool, error: String, terms: bool, consent: bool, consented: bool) -> Next {
    Next::Done(Reply::Answer(Ok(shapes::CodeKeySaved {
        ok,
        error,
        terms,
        consent,
        consented,
        keep: false,
    }
    .to_value())))
}

fn held(next: Next) -> Next {
    let Next::Done(Reply::Answer(Ok(value))) = next else {
        return next;
    };
    let Some(mut reply) = shapes::CodeKeySaved::from_value(&value) else {
        return Next::Done(Reply::Answer(Ok(value)));
    };
    reply.keep = true;
    Next::Done(Reply::Answer(Ok(reply.to_value())))
}

fn save_error(language: &str, now: f64, name: &str, failure: &ApiFailure) -> Next {
    let text = |key: &str, values: &[(&str, &str)]| saved(false, catalog_text(language, key, values), false, false);
    match failure.code.as_str() {
        "CODE_KEY_INVALID" => text("codeKeys.save.invalid", &[("company", name)]),
        "VALIDATION_ERROR" if failure.details.as_ref().and_then(|d| d.get("field")).and_then(|f| f.as_str()) == Some("key") => {
            text("codeKeys.save.invalid", &[("company", name)])
        }
        "CODE_KEY_CHECK_FAILED" => text("codeKeys.save.unchecked", &[("company", name)]),
        "CODE_KEY_NOT_ALLOWED" => text("codeKeys.save.blocked", &[("company", name)]),
        "RATE_LIMITED" => match failure.details.as_ref().and_then(|d| d.get("retryAfterSec")).and_then(|s| s.as_f64()) {
            Some(seconds) => text("codeKeys.save.tooMany", &[("time", &duration_text(language, now, now + seconds * 1000.0))]),
            None => text("codeKeys.save.failed", &[]),
        },
        "CONSENT_REQUIRED" | "PLAN_REQUIRED" | "FEATURE_DISABLED" => text("codeKeys.unusable", &[]),
        "TERMS_UPDATE_REQUIRED" => saved(false, String::new(), true, false),
        "CONNECTION_CONSENT_REQUIRED" => saved(false, String::new(), false, true),
        _ => text("codeKeys.save.failed", &[]),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Sent {
    Nothing,
    Consent,
    Key,
}

pub struct Save {
    company: String,
    key: Option<String>,
    agree: bool,
    agree_only: bool,
    sent: Sent,
}

impl Save {
    pub fn new(company: String, key: String, agree: bool) -> Save {
        Save {
            company,
            key: Some(key.trim().to_string()).filter(|key| !key.is_empty()),
            agree,
            agree_only: false,
            sent: Sent::Nothing,
        }
    }

    pub fn agreement(company: String) -> Save {
        Save {
            company,
            key: None,
            agree: true,
            agree_only: true,
            sent: Sent::Nothing,
        }
    }

    fn put_key(&mut self) -> Option<Next> {
        let key = self.key.take()?;
        self.sent = Sent::Key;
        Some(put_code_key(&self.company, &key))
    }
}

impl Flow for Save {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        let failed = |language: &str| saved(false, catalog_text(language, "codeKeys.save.failed", &[]), false, false);
        let Some(name) = company_name(&self.company) else {
            return failed(&app.language);
        };
        match self.sent {
            Sent::Nothing => {
                if !self.agree_only && self.key.is_none() {
                    return failed(&app.language);
                }
                if self.agree {
                    self.sent = Sent::Consent;
                    return put_code_consent(&self.company, CODE_KEY_CONSENT_VERSION, &app.language);
                }
                self.put_key().unwrap_or_else(|| failed(&app.language))
            }
            Sent::Consent => match data_of(got) {
                Ok(_) if self.agree_only => answered(true, String::new(), false, false, true),
                Ok(_) => self.put_key().unwrap_or_else(|| failed(&app.language)),
                Err(failure) => {
                    self.key = None;
                    match failure.code.as_str() {
                        "TERMS_UPDATE_REQUIRED" => saved(false, String::new(), true, false),
                        "FEATURE_DISABLED" | "PLAN_REQUIRED" | "CONSENT_REQUIRED" => {
                            held(saved(false, catalog_text(&app.language, "codeKeys.unusable", &[]), false, false))
                        }
                        _ => held(saved(false, catalog_text(&app.language, "connections.consent.failed", &[]), false, false)),
                    }
                }
            },
            Sent::Key => match data_of(got) {
                Ok(_) => {
                    app.code_key_saved = true;
                    answered(true, String::new(), false, false, self.agree)
                }
                Err(failure) => match save_error(&app.language, now, name, &failure) {
                    Next::Done(Reply::Answer(Ok(value))) if self.agree => {
                        let reply = shapes::CodeKeySaved::from_value(&value);
                        match reply {
                            Some(reply) if failure.kind == ErrorKind::Network => {
                                held(answered(reply.ok, reply.error, reply.terms, reply.consent, !reply.consent))
                            }
                            Some(reply) => answered(reply.ok, reply.error, reply.terms, reply.consent, !reply.consent),
                            None => failed(&app.language),
                        }
                    }
                    other if failure.kind == ErrorKind::Network => held(other),
                    other => other,
                },
            },
        }
    }
}

pub fn notice(app: &mut App) -> Value {
    let text = if std::mem::take(&mut app.code_key_saved) {
        catalog_text(&app.language, "codeKeys.saved", &[])
    } else {
        String::new()
    };
    shapes::CodeKeyNotice { text }.to_value()
}
