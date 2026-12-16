use exact_runner::Value;
use serde_json::{Map, Value as Json};

use super::owned::owned;
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::chat::{vault_card, ChatAction, ChatItem, VaultCard};
use crate::features::vault::{consent_title, site_line};
use crate::features::vault::{
    get_pending_requests, is_refused_label, post_login_method, post_secret, post_secret_cancel, post_secret_use, ERROR_EXPIRED, FAILED_CHOOSE, FAILED_EXPIRED,
    FAILED_SUBMIT, FAILED_USE, KIND_LOGIN, KIND_OTP, METHOD_GOOGLE, METHOD_PASSWORD, NOTE_REFUSED_BODY, STATUS_APPROVED, STATUS_CANCELED, STATUS_DENIED,
    STATUS_DONE, STATUS_EXPIRED, STATUS_PENDING,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;

const REFUSED_CODE: &str = "SECRET_KIND_REFUSED";

type Started = Option<Result<super::owned::Started, exact_runner::DataError>>;

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn card_of(app: &mut App, bot: &str, request_id: &str) -> Option<VaultCard> {
    app.chat().sessions.of(bot).state.items.iter().find_map(|item| match item {
        ChatItem::Vault(card) if card.request_id == request_id => Some(card.clone()),
        _ => None,
    })
}

fn set_status(app: &mut App, bot: &str, request_id: &str, status: &str, choice: &str) {
    app.chat().sessions.of(bot).dispatch(&ChatAction::VaultStatus {
        request_id: request_id.into(),
        status: status.into(),
        choice: choice.into(),
    });
}

fn reply(ok: bool, error: &str) -> shapes::VaultReply {
    shapes::VaultReply { ok, error: error.into() }
}

fn expired(f: &ApiFailure) -> bool {
    f.code == ERROR_EXPIRED || f.status == 410
}

fn failed_text(f: &ApiFailure, other: &str) -> String {
    if expired(f) { FAILED_EXPIRED } else { other }.into()
}

fn fields_of(kind: &str, args: &[Value]) -> Map<String, Json> {
    let pairs: Vec<(&str, String)> = match kind {
        KIND_LOGIN => vec![("username", text(args, 2)), ("password", text(args, 3))],
        KIND_OTP => vec![("code", text(args, 4))],
        _ => vec![("value", text(args, 5))],
    };
    pairs
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k.to_string(), Json::String(v)))
        .collect()
}

fn sheet_title(card: &VaultCard) -> String {
    match card.kind.as_str() {
        KIND_LOGIN => "로그인 정보".into(),
        KIND_OTP => "인증 코드".into(),
        _ if card.label.is_empty() => "보안 입력".into(),
        _ => card.label.clone(),
    }
}

fn view(card: &VaultCard) -> shapes::VaultRequest {
    shapes::VaultRequest {
        found: true,
        flow: card.flow.clone(),
        kind: card.kind.clone(),
        label: card.label.clone(),
        title: sheet_title(card),
        consent_title: consent_title(&card.label),
        site: site_line(&card.site_name, &card.site_domain),
        identity: card.identity,
        status: card.status.clone(),
        refused: is_refused_label(&card.label),
    }
}

fn run(steps: Steps) -> Started {
    owned(steps)
}

pub fn start(app: &mut App, source: &str, args: &[Value]) -> Started {
    let bot = text(args, 0);
    let request_id = text(args, 1);
    match source {
        "chatVaultRequest" => {
            let found = card_of(app, &bot, &request_id);
            super::owned::now(found.as_ref().map_or_else(shapes::VaultRequest::default, view).to_value())
        }
        "chatVaultSubmit" => {
            let Some(card) = card_of(app, &bot, &request_id).filter(|c| c.status == STATUS_PENDING && !is_refused_label(&c.label)) else {
                return super::owned::now(
                    shapes::VaultSubmit {
                        ok: false,
                        error: FAILED_SUBMIT.into(),
                        refused: false,
                    }
                    .to_value(),
                );
            };
            let fields = fields_of(&card.kind, args);
            let consent = card.identity && args.get(6).and_then(Value::as_bool).unwrap_or_default();
            let fetch = post_secret(&request_id, &card.kind, &card.site_domain, &card.mode, fields, consent);
            run(Steps::new(vec![fetch], move |app, _, _, got| {
                let done = |ok: bool, error: &str, refused: bool| {
                    Ok(shapes::VaultSubmit {
                        ok,
                        error: error.into(),
                        refused,
                    }
                    .to_value())
                };
                match &got[0] {
                    Ok(_) => {
                        set_status(app, &bot, &request_id, STATUS_DONE, "");
                        done(true, "", false)
                    }
                    Err(f) if f.code == REFUSED_CODE => done(false, NOTE_REFUSED_BODY, true),
                    Err(f) => {
                        if expired(f) {
                            set_status(app, &bot, &request_id, STATUS_EXPIRED, "");
                        }
                        done(false, &failed_text(f, FAILED_SUBMIT), false)
                    }
                }
            }))
        }
        "chatVaultCancel" => run(Steps::new(vec![post_secret_cancel(&request_id)], move |app, _, _, got| {
            Ok(match &got[0] {
                Ok(_) => {
                    set_status(app, &bot, &request_id, STATUS_CANCELED, "");
                    reply(true, "")
                }
                Err(f) => {
                    if expired(f) {
                        set_status(app, &bot, &request_id, STATUS_EXPIRED, "");
                    }
                    reply(false, &failed_text(f, FAILED_USE))
                }
            }
            .to_value())
        })),
        "chatVaultMethod" => {
            let method = if text(args, 2) == METHOD_GOOGLE { METHOD_GOOGLE } else { METHOD_PASSWORD };
            run(Steps::new(vec![post_login_method(&request_id, method)], move |app, _, _, got| {
                Ok(match &got[0] {
                    Ok(_) => {
                        set_status(app, &bot, &request_id, STATUS_DONE, method);
                        reply(true, "")
                    }
                    Err(f) => {
                        if expired(f) {
                            set_status(app, &bot, &request_id, STATUS_EXPIRED, "");
                        }
                        reply(false, &failed_text(f, FAILED_CHOOSE))
                    }
                }
                .to_value())
            }))
        }
        "chatVaultUse" => {
            let approved = args.get(2).and_then(Value::as_bool).unwrap_or_default();
            run(Steps::new(vec![post_secret_use(&request_id, approved)], move |app, _, _, got| {
                Ok(match &got[0] {
                    Ok(_) => {
                        set_status(app, &bot, &request_id, if approved { STATUS_APPROVED } else { STATUS_DENIED }, "");
                        reply(true, "")
                    }
                    Err(f) => {
                        if expired(f) {
                            set_status(app, &bot, &request_id, STATUS_EXPIRED, "");
                        }
                        reply(false, &failed_text(f, FAILED_USE))
                    }
                }
                .to_value())
            }))
        }
        "chatVaultPending" => run(Steps::new(vec![get_pending_requests()], move |app, _, _, got| {
            let cards: Vec<VaultCard> = match got.first().and_then(|g| g.clone().ok().flatten()) {
                Some(data) => data
                    .get("items")
                    .unwrap_or(&data)
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Json::as_object)
                            .filter_map(|v| Some(vault_card(v, v.get("type")?.as_str()?)))
                            .filter(|c| !c.request_id.is_empty())
                            .collect()
                    })
                    .unwrap_or_default(),
                None => vec![],
            };
            let ok = got.first().is_some_and(Result::is_ok);
            if !cards.is_empty() {
                app.chat().sessions.of(&bot).dispatch(&ChatAction::Vault(cards));
            }
            Ok(reply(ok, "").to_value())
        })),
        _ => None,
    }
}
