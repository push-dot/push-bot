use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_runner::{Outcome, Store};
use serde_json::Value;

use super::{ok, reply_value_in};
use crate::app::diagnostics::{failure_code, note_sign_in};
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::{
    apple_credential, apple_full_name, apple_request, apple_token, callback_code, get_oauth_start, pkce_challenge, post_apple_native, post_exchange,
    secret_text, AccountDeleted, AppleCode, Provider, AUTH_CALLBACK, AUTH_CANCELLED,
};
use crate::features::my::api::{delete_me, get_me};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::text as json_text;
use crate::shared::api::errors::ApiFailure;
use crate::shared::api::session::session_of;
use crate::shared::infra::language::app_text;

enum Phase {
    Me,
    AppleAsk(String),
    GoogleStart(String),
    GoogleAuth(String),
    Exchange,
    Remove,
    Forget,
}

pub struct DeleteWith {
    provider: Provider,
    phase: Phase,
    user_id: String,
    apple_code: Option<String>,
    forget: AccountDeleted,
}

impl DeleteWith {
    pub fn new(provider: Provider) -> DeleteWith {
        DeleteWith {
            provider,
            phase: Phase::Me,
            user_id: String::new(),
            apple_code: None,
            forget: AccountDeleted::default(),
        }
    }

    fn told(&self, app: &App, key: &str) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::ReplyShapes {
            ok: false,
            error: app_text(app, key, &[("provider", self.provider.label())]),
        }
        .to_value())))
    }

    fn sign_in_failed(&self, app: &App) -> Next {
        self.told(app, "my.delete.signInFailed")
    }

    fn cancelled(&self, app: &App) -> Next {
        self.told(app, "my.delete.signInCancelled")
    }

    fn other_account(&self, app: &App) -> Next {
        self.told(app, "my.delete.otherAccount")
    }

    fn delete_failed(&self, app: &App, failure: Option<&ApiFailure>) -> Next {
        Next::Done(Reply::Answer(Ok(reply_value_in(app, failure, "my.reply.deleteFailed", "auth.otp.invalid"))))
    }

    fn opened(&mut self, app: &mut App, store: &Store, got: Got) -> Next {
        let me = match data_of(got) {
            Ok(value) => value.unwrap_or_default(),
            Err(failure) => return self.delete_failed(app, Some(&failure)),
        };
        let id = json_text(&me, "id");
        if id.is_empty() {
            return self.delete_failed(app, None);
        }
        self.user_id = id;
        let secret = secret_text(app, store);
        match self.provider {
            Provider::Apple => match apple_request(&secret) {
                Some(request) => {
                    self.phase = Phase::AppleAsk(secret);
                    Next::Need(Need::Native(request))
                }
                None => {
                    note_sign_in(app, "request", "", None);
                    self.sign_in_failed(app)
                }
            },
            Provider::Google => {
                let next = get_oauth_start(Provider::Google, &pkce_challenge(&secret));
                self.phase = Phase::GoogleStart(secret);
                next
            }
            Provider::Github => self.sign_in_failed(app),
        }
    }

    fn apple_back(&mut self, app: &mut App, nonce: &str, outcome: &Outcome) -> Next {
        match apple_credential(app, outcome) {
            Ok(credential) => {
                let token = apple_token(&credential);
                let identity = token["authorization"]["id_token"].as_str().filter(|token| !token.is_empty());
                let code = token["authorization"]["code"].as_str().filter(|code| !code.is_empty());
                match (identity, code) {
                    (Some(identity), Some(code)) => {
                        self.apple_code = Some(code.to_string());
                        self.phase = Phase::Exchange;
                        post_apple_native(identity, nonce, apple_full_name(&token))
                    }
                    _ => {
                        note_sign_in(app, "token", "", None);
                        self.sign_in_failed(app)
                    }
                }
            }
            Err(AppleCode::Cancelled) => self.cancelled(app),
            Err(_) => self.sign_in_failed(app),
        }
    }

    fn google_started(&mut self, app: &mut App, verifier: String, got: Got) -> Next {
        let started = data_of(got).ok().flatten().unwrap_or_default();
        let (Some(url), Some(state)) = (started["authorizationUrl"].as_str(), started["state"].as_str()) else {
            return self.sign_in_failed(app);
        };
        let session = open_auth_session(url, AUTH_CALLBACK, state, false);
        self.phase = Phase::GoogleAuth(verifier);
        Next::Need(Need::Native(session))
    }

    fn google_back(&mut self, app: &mut App, verifier: &str, outcome: &Outcome) -> Next {
        match auth_reply(outcome) {
            Ok(callback) => match callback_code(&callback) {
                Some(code) => {
                    self.phase = Phase::Exchange;
                    post_exchange(&code, verifier)
                }
                None => self.sign_in_failed(app),
            },
            Err((AUTH_CANCELLED, _)) => self.cancelled(app),
            Err(_) => self.sign_in_failed(app),
        }
    }

    fn exchanged(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let body = match data_of(got) {
            Ok(value) => value.unwrap_or_default(),
            Err(_) => return self.sign_in_failed(app),
        };
        let signed = body.get("user").and_then(|user| user.get("id")).and_then(Value::as_str).unwrap_or("");
        if signed.is_empty() || signed != self.user_id {
            return self.other_account(app);
        }
        match session_of(&body, now) {
            Ok(session) => {
                let _ = app.auth.sessions.renew(store, session);
                self.phase = Phase::Remove;
                delete_me(self.apple_code.as_deref())
            }
            Err(failure) => self.delete_failed(app, Some(&failure)),
        }
    }

    fn removed(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match data_of(got) {
            Ok(_) => {
                self.phase = Phase::Forget;
                match self.forget.step(app, store, now, Got::Start) {
                    Next::Done(_) => Next::Done(Reply::Answer(Ok(ok()))),
                    need => need,
                }
            }
            Err(failure) => {
                if self.provider == Provider::Apple {
                    note_sign_in(app, "server", &failure_code(&failure), None);
                }
                self.delete_failed(app, Some(&failure))
            }
        }
    }

    fn forgotten(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.forget.step(app, store, now, got) {
            Next::Done(_) => Next::Done(Reply::Answer(Ok(ok()))),
            need => {
                self.phase = Phase::Forget;
                need
            }
        }
    }
}

impl Flow for DeleteWith {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match (std::mem::replace(&mut self.phase, Phase::Remove), got) {
            (Phase::Me, Got::Start) => {
                self.phase = Phase::Me;
                get_me()
            }
            (Phase::Me, got) => self.opened(app, store, got),
            (Phase::AppleAsk(nonce), Got::Native(outcome)) => self.apple_back(app, &nonce, &outcome),
            (Phase::AppleAsk(_), _) => {
                note_sign_in(app, "request", "", None);
                self.sign_in_failed(app)
            }
            (Phase::GoogleStart(verifier), got) => self.google_started(app, verifier, got),
            (Phase::GoogleAuth(verifier), Got::Native(outcome)) => self.google_back(app, &verifier, &outcome),
            (Phase::GoogleAuth(_), _) => self.sign_in_failed(app),
            (Phase::Exchange, got) => self.exchanged(app, store, now, got),
            (Phase::Remove, got) => self.removed(app, store, now, got),
            (Phase::Forget, got) => self.forgotten(app, store, now, got),
        }
    }
}
