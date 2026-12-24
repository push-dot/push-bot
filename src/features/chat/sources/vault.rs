use exact_runner::Value;
use serde_json::{Map, Value as Json};

use super::owned::owned;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::chat::{vault_card, ChatAction, ChatItem, VaultCard};
use crate::features::vault::site_line;
use crate::features::vault::{
    get_pending_requests, is_refused_label, post_secret, post_secret_cancel, post_secret_use, ERROR_EXPIRED, KIND_LOGIN, KIND_OTP, STATUS_APPROVED,
    STATUS_CANCELED, STATUS_DENIED, STATUS_DONE, STATUS_EXPIRED, STATUS_PENDING,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;

const REFUSED_CODE: &str = "SECRET_KIND_REFUSED";
const IDENTITY_REFUSED_CODE: &str = "IDENTITY_NOT_ACCEPTED";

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

fn set_status(app: &mut App, bot: &str, request_id: &str, status: &str) {
    app.chat().sessions.of(bot).dispatch(&ChatAction::VaultStatus {
        request_id: request_id.into(),
        status: status.into(),
    });
}

fn reply(ok: bool, error: &str) -> shapes::VaultReply {
    shapes::VaultReply { ok, error: error.into() }
}

fn expired(f: &ApiFailure) -> bool {
    f.code == ERROR_EXPIRED || f.status == 410
}

fn failed_text(language: &str, f: &ApiFailure, other_key: &str) -> String {
    if expired(f) {
        catalog_text(language, "vault.failed.expired", &[])
    } else {
        catalog_text(language, other_key, &[])
    }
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

fn sheet_title(language: &str, card: &VaultCard) -> String {
    match card.kind.as_str() {
        KIND_LOGIN => catalog_text(language, "chat.vault.loginTitle", &[]),
        KIND_OTP => catalog_text(language, "chat.vault.code", &[]),
        _ if card.label.is_empty() => catalog_text(language, "agenda.kind.vaultRequest.fallbackTitle", &[]),
        _ => card.label.clone(),
    }
}

fn view(language: &str, card: &VaultCard) -> shapes::VaultRequest {
    shapes::VaultRequest {
        found: true,
        missing: false,
        flow: card.flow.clone(),
        kind: card.kind.clone(),
        label: card.label.clone(),
        title: sheet_title(language, card),
        site: site_line(&card.site_name, &card.site_domain),
        status: card.status.clone(),
        refused: is_refused_label(&card.label),
    }
}

fn run(steps: Steps) -> Started {
    owned(steps)
}

fn pending_cards(got: &[Fetched], bot: &str) -> Vec<VaultCard> {
    got.first()
        .and_then(|g| g.clone().ok().flatten())
        .map(|data| {
            data.get("items")
                .unwrap_or(&data)
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Json::as_object)
                        .filter(|v| v.get("botId").and_then(Json::as_str).is_none_or(|id| id == bot))
                        .filter_map(|v| Some(vault_card(v, v.get("type")?.as_str()?)))
                        .filter(|c| !c.request_id.is_empty())
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn start(app: &mut App, source: &str, args: &[Value]) -> Started {
    let bot = text(args, 0);
    let request_id = text(args, 1);
    match source {
        "chatVaultRequest" => {
            let found = card_of(app, &bot, &request_id);
            super::owned::now(
                found
                    .as_ref()
                    .map_or_else(shapes::VaultRequest::default, |card| view(app_language(app), card))
                    .to_value(),
            )
        }
        "chatVaultFetchRequest" => {
            let request_id = text(args, 1);
            run(Steps::new(vec![get_pending_requests()], move |app, _, _, got| {
                Ok(pending_cards(&got, &bot)
                    .iter()
                    .find(|c| c.request_id == request_id)
                    .map_or_else(
                        || shapes::VaultRequest {
                            missing: true,
                            ..Default::default()
                        },
                        |card| view(app_language(app), card),
                    )
                    .to_value())
            }))
        }
        "chatVaultSubmit" => {
            let Some(card) = card_of(app, &bot, &request_id).filter(|c| c.status == STATUS_PENDING && !is_refused_label(&c.label)) else {
                return super::owned::now(
                    shapes::VaultSubmit {
                        ok: false,
                        error: catalog_text(app_language(app), "vault.failed.submit", &[]),
                        refused: false,
                    }
                    .to_value(),
                );
            };
            let fields = fields_of(&card.kind, args);
            let fetch = post_secret(&request_id, &card.kind, &card.site_domain, &card.mode, fields);
            run(Steps::new(vec![fetch], move |app, _, _, got| {
                let language = app_language(app).to_string();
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
                        set_status(app, &bot, &request_id, STATUS_DONE);
                        done(true, "", false)
                    }
                    Err(f) if f.code == REFUSED_CODE => done(false, &catalog_text(&language, "vault.note.refusedBody", &[]), true),
                    Err(f) if f.code == IDENTITY_REFUSED_CODE => done(false, &catalog_text(&language, "vault.note.identityRefusedBody", &[]), true),
                    Err(f) => {
                        if expired(f) {
                            set_status(app, &bot, &request_id, STATUS_EXPIRED);
                        }
                        done(false, &failed_text(&language, f, "vault.failed.submit"), false)
                    }
                }
            }))
        }
        "chatVaultCancel" => run(Steps::new(vec![post_secret_cancel(&request_id)], move |app, _, _, got| {
            let language = app_language(app).to_string();
            Ok(match &got[0] {
                Ok(_) => {
                    set_status(app, &bot, &request_id, STATUS_CANCELED);
                    reply(true, "")
                }
                Err(f) => {
                    if expired(f) {
                        set_status(app, &bot, &request_id, STATUS_EXPIRED);
                    }
                    reply(false, &failed_text(&language, f, "vault.failed.use"))
                }
            }
            .to_value())
        })),
        "chatVaultUse" => {
            let approved = args.get(2).and_then(Value::as_bool).unwrap_or_default();
            run(Steps::new(vec![post_secret_use(&request_id, approved)], move |app, _, _, got| {
                let language = app_language(app).to_string();
                Ok(match &got[0] {
                    Ok(_) => {
                        set_status(app, &bot, &request_id, if approved { STATUS_APPROVED } else { STATUS_DENIED });
                        reply(true, "")
                    }
                    Err(f) => {
                        if expired(f) {
                            set_status(app, &bot, &request_id, STATUS_EXPIRED);
                        }
                        reply(false, &failed_text(&language, f, "vault.failed.use"))
                    }
                }
                .to_value())
            }))
        }
        "chatVaultPending" => {
            let pending: Vec<String> = app
                .chat()
                .sessions
                .of(&bot)
                .state
                .items
                .iter()
                .filter_map(|item| match item {
                    ChatItem::Vault(card) if card.status == STATUS_PENDING => Some(card.request_id.clone()),
                    _ => None,
                })
                .collect();
            run(Steps::new(vec![get_pending_requests()], move |app, _, _, got| {
                let fetched = got.first().is_some_and(Result::is_ok);
                let cards = pending_cards(&got, &bot);
                let ok = !cards.is_empty();
                if fetched {
                    let session = app.chat().sessions.of(&bot);
                    let stale: Vec<String> = session
                        .state
                        .items
                        .iter()
                        .filter_map(|item| match item {
                            ChatItem::Vault(card)
                                if card.status == STATUS_PENDING
                                    && session.known.contains(&card.id)
                                    && pending.contains(&card.request_id)
                                    && !cards.iter().any(|c| c.request_id == card.request_id) =>
                            {
                                Some(card.request_id.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    if ok {
                        session.dispatch(&ChatAction::Vault(cards));
                    }
                    if !stale.is_empty() {
                        session.dispatch(&ChatAction::VaultExpire(stale));
                    }
                }
                Ok(reply(ok, "").to_value())
            }))
        }
        _ => None,
    }
}
