use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_data::modules::ModuleValue;
use exact_runner::{Outcome, Store};
use serde_json::{json, Value};

use super::seat;
use crate::app::diagnostics::{failure_code, note_sign_in};
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::api::{get_oauth_start, post_apple_native, post_exchange};
use crate::features::auth::constants::{APPLE_CLIENT_ID, APPLE_CONFIG_URL, AUTH_CALLBACK, AUTH_CANCELLED};
use crate::features::auth::{callback_code, login_failed_in, pkce_challenge, sha256_hex, Provider};
use crate::shapes::{self, ContractValue};
use crate::shared::infra::native::sign_in::{IdentityCredentialRequestOptions, IdentityProviderParams, IdentityProviderRequestOptions};
use crate::shared::infra::secret::Sessions;

fn signed_in(ok: bool, message: String) -> Next {
    Next::Done(Reply::Answer(Ok(shapes::SignInReply { ok, message }.to_value())))
}

pub(crate) fn secret_text(app: &mut App, store: &Store) -> String {
    format!("{}{}", app.auth.key(store), app.auth.key(store))
}

fn finish(app: &mut App, store: &mut Store, now: f64, got: Got, provider: Provider) -> Next {
    let value = data_of(got).map(|v| v.unwrap_or_default());
    let body = value.as_ref().ok().cloned();
    if let Some(v) = &body {
        app.auth.profile_default_pending = v.get("created").and_then(Value::as_bool).unwrap_or(false);
        if let Some(id) = v.get("user").and_then(|u| u.get("id")).and_then(Value::as_str) {
            app.user_id = id.into();
        }
    }
    let saved = app.auth.save_sign_in(store, value, now);
    match (&body, matches!(saved, Ok(Ok(())))) {
        (Some(v), true) => seat::keep(&mut app.auth, v),
        _ => app.auth.held = None,
    }
    match saved {
        Ok(Ok(())) => signed_in(true, String::new()),
        _ => signed_in(false, login_failed_in(&app.language, provider)),
    }
}

#[derive(Debug)]
enum OAuthStep {
    Start,
    Started(String),
    Authorizing(String),
    Exchanging,
}

#[derive(Debug)]
pub struct OAuthSignIn {
    provider: Provider,
    step: OAuthStep,
}

impl OAuthSignIn {
    pub fn new(provider: Provider) -> OAuthSignIn {
        OAuthSignIn {
            provider,
            step: OAuthStep::Start,
        }
    }

    fn failed(&self, app: &App) -> Next {
        signed_in(false, login_failed_in(&app.language, self.provider))
    }
}

impl Flow for OAuthSignIn {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match (std::mem::replace(&mut self.step, OAuthStep::Exchanging), got) {
            (OAuthStep::Start, _) => {
                let verifier = secret_text(app, store);
                let next = get_oauth_start(self.provider, &pkce_challenge(&verifier));
                self.step = OAuthStep::Started(verifier);
                next
            }
            (OAuthStep::Started(verifier), got) => {
                let started = data_of(got).ok().flatten().unwrap_or_default();
                let (Some(url), Some(state)) = (started["authorizationUrl"].as_str(), started["state"].as_str()) else {
                    return self.failed(app);
                };
                let session = open_auth_session(url, AUTH_CALLBACK, state, false);
                self.step = OAuthStep::Authorizing(verifier);
                Next::Need(Need::Native(session))
            }
            (OAuthStep::Authorizing(verifier), Got::Native(outcome)) => match auth_reply(&outcome) {
                Ok(callback) => match callback_code(&callback) {
                    Some(code) => post_exchange(&code, &verifier),
                    None => self.failed(app),
                },
                Err((AUTH_CANCELLED, _)) => signed_in(false, String::new()),
                Err(_) => self.failed(app),
            },
            (OAuthStep::Authorizing(_), _) => self.failed(app),
            (OAuthStep::Exchanging, got) => finish(app, store, now, got, self.provider),
        }
    }
}

pub fn apple_request(nonce: &str) -> Option<exact_runner::Request> {
    let identity = IdentityCredentialRequestOptions {
        mode: Some("active".into()),
        providers: vec![IdentityProviderRequestOptions {
            config_u_r_l: APPLE_CONFIG_URL.into(),
            client_id: APPLE_CLIENT_ID.into(),
            params: Some(IdentityProviderParams {
                nonce: Some(sha256_hex(nonce)),
                code_challenge: None,
            }),
            ..IdentityProviderRequestOptions::default()
        }],
        ..IdentityCredentialRequestOptions::default()
    };
    let identity = identity.encode().ok()??;
    Some(exact_data::modules::request("passkeys", "send", "get", json!({ "identity": identity })))
}

pub fn apple_token(credential: &Value) -> Value {
    match &credential["token"] {
        Value::String(text) => serde_json::from_str(text).unwrap_or_default(),
        token => token.clone(),
    }
}

pub fn apple_full_name(token: &Value) -> Value {
    let name = &token["user"]["name"];
    json!({ "givenName": name["firstName"], "familyName": name["lastName"] })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AppleCode {
    Code(String),
    Cancelled,
    Failed,
}

pub(crate) fn apple_credential(app: &mut App, outcome: &Outcome) -> Result<Value, AppleCode> {
    exact_data::modules::reply("passkeys.get", outcome).map_err(|error| {
        let body = match outcome {
            Outcome::Response(response) => serde_json::from_slice::<Value>(&response.body).unwrap_or_default(),
            _ => Value::Null,
        };
        let apple = body["apple"]["code"].as_str();
        if error.code == "AbortError" || apple == Some("canceled") {
            return AppleCode::Cancelled;
        }
        note_sign_in(app, "reply", &error.code, apple);
        AppleCode::Failed
    })
}

pub(crate) fn apple_authorization_code(app: &mut App, outcome: &Outcome) -> AppleCode {
    match apple_credential(app, outcome) {
        Ok(credential) => match apple_token(&credential)["authorization"]["code"].as_str().filter(|code| !code.is_empty()) {
            Some(code) => AppleCode::Code(code.to_string()),
            None => {
                note_sign_in(app, "token", "", None);
                AppleCode::Failed
            }
        },
        Err(stopped) => stopped,
    }
}

#[derive(Debug)]
enum AppleStep {
    Start,
    Asking(String),
    Exchanging,
}

#[derive(Debug)]
pub struct AppleSignIn(AppleStep);

impl Default for AppleSignIn {
    fn default() -> AppleSignIn {
        AppleSignIn(AppleStep::Start)
    }
}

fn apple_failed(app: &App) -> Next {
    signed_in(false, login_failed_in(&app.language, Provider::Apple))
}

fn apple_answer(app: &mut App, outcome: &Outcome, nonce: &str) -> Next {
    match apple_credential(app, outcome) {
        Ok(credential) => {
            let token = apple_token(&credential);
            match token["authorization"]["id_token"].as_str().filter(|t| !t.is_empty()) {
                Some(identity_token) => post_apple_native(identity_token, nonce, apple_full_name(&token)),
                None => {
                    note_sign_in(app, "token", "", None);
                    apple_failed(app)
                }
            }
        }
        Err(AppleCode::Cancelled) => signed_in(false, String::new()),
        Err(_) => apple_failed(app),
    }
}

impl Flow for AppleSignIn {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match (std::mem::replace(&mut self.0, AppleStep::Exchanging), got) {
            (AppleStep::Start, _) => {
                let nonce = secret_text(app, store);
                match apple_request(&nonce) {
                    Some(request) => {
                        self.0 = AppleStep::Asking(nonce);
                        Next::Need(Need::Native(request))
                    }
                    None => {
                        note_sign_in(app, "request", "", None);
                        apple_failed(app)
                    }
                }
            }
            (AppleStep::Asking(nonce), Got::Native(outcome)) => apple_answer(app, &outcome, &nonce),
            (AppleStep::Asking(_), _) => {
                note_sign_in(app, "request", "", None);
                apple_failed(app)
            }
            (AppleStep::Exchanging, got) => {
                let refused = match &got {
                    Got::Api(Err(failure)) => Some(failure_code(failure)),
                    _ => None,
                };
                let next = finish(app, store, now, got, Provider::Apple);
                if Sessions::load(store).is_none() {
                    note_sign_in(app, "server", refused.as_deref().unwrap_or_default(), None);
                }
                next
            }
        }
    }
}

#[cfg(test)]
mod tests;
