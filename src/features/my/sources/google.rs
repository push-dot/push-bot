use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_data::crypto::{base64url, random_bytes};
use exact_runner::{Store, Value};
use serde_json::Value as Json;

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::{callback_code, pkce_challenge};
use crate::features::my::api::{post_google_complete, post_google_connect, GOOGLE_REDIRECT_URI};
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_text;

pub const RECONNECT_FAILED: &str = "my.google.reconnectFailed";

fn reply_value(app: &App, ok: bool) -> Value {
    shapes::ReplyShapes {
        ok,
        error: if ok { String::new() } else { app_text(app, RECONNECT_FAILED, &[]) },
    }
    .to_value()
}

fn done(app: &App, ok: bool) -> Next {
    Next::Done(Reply::Answer(Ok(reply_value(app, ok))))
}

fn query_param(callback: &str, name: &str) -> Option<String> {
    url::Url::parse(callback)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
}

#[derive(Debug)]
enum Step {
    Start,
    Connecting(String),
    Authorizing { verifier: String, state: String },
    Completing,
    Done,
}

#[derive(Debug)]
pub struct GoogleReconnect {
    step: Step,
}

impl GoogleReconnect {
    pub fn new() -> GoogleReconnect {
        GoogleReconnect { step: Step::Start }
    }
}

impl Flow for GoogleReconnect {
    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, Step::Done) {
            Step::Start => {
                let mut bytes = [0u8; 32];
                if random_bytes(store, &mut bytes).is_err() {
                    return done(_app, false);
                }
                let verifier = base64url(&bytes);
                self.step = Step::Connecting(verifier.clone());
                post_google_connect(&pkce_challenge(&verifier))
            }
            Step::Connecting(verifier) => match data_of(got) {
                Ok(Some(body)) => {
                    let (Some(url), Some(state)) = (body.get("authorizationUrl").and_then(Json::as_str), body.get("state").and_then(Json::as_str)) else {
                        return done(_app, false);
                    };
                    self.step = Step::Authorizing {
                        verifier,
                        state: state.to_string(),
                    };
                    Next::Need(Need::Native(open_auth_session(url, GOOGLE_REDIRECT_URI, state, false)))
                }
                _ => done(_app, false),
            },
            Step::Authorizing { verifier, state } => match got {
                Got::Native(outcome) => match auth_reply(&outcome) {
                    Ok(callback) => {
                        let (Some(code), Some(returned)) = (callback_code(&callback), query_param(&callback, "state")) else {
                            return done(_app, false);
                        };
                        if returned != state {
                            return done(_app, false);
                        }
                        self.step = Step::Completing;
                        post_google_complete(&code, &verifier)
                    }
                    Err(_) => done(_app, false),
                },
                _ => done(_app, false),
            },
            Step::Completing => match data_of(got) {
                Ok(Some(_)) => done(_app, true),
                _ => done(_app, false),
            },
            Step::Done => done(_app, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Request, Response};
    use serde_json::json;

    use super::*;
    use crate::app::world::{World, BASE};
    use crate::shared::testing::reply;

    const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth?client_id=g&state=s1";

    fn callback(status: u16, body: &str) -> Outcome {
        Outcome::Response(Response {
            status,
            headers: vec![],
            body: body.as_bytes().to_vec(),
        })
    }

    fn world(auth: Outcome, complete: Outcome) -> World {
        World::new(&[], move |r: &Request| {
            let path = r.url.replace(BASE, "");
            Some(if path == "/integrations/google/connect" {
                reply(200, json!({ "data": { "authorizationUrl": AUTHORIZE, "state": "s1", "expiresAt": "x" } }))
            } else if r.is_auth() {
                auth.clone()
            } else if path == "/integrations/google/complete" {
                complete.clone()
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        })
    }

    fn answer(reply: Reply) -> (bool, String) {
        let Reply::Answer(Ok(value)) = reply else {
            panic!("expected an answer, got {reply:?}")
        };
        let parsed = crate::shapes::ReplyShapes::from_value(&value).expect("reply");
        (parsed.ok, parsed.error)
    }

    fn connected() -> Outcome {
        reply(
            200,
            json!({ "data": {
                "enabled": true,
                "connected": true,
                "scopes": [],
                "gmailStatus": "CONNECTED",
                "calendarStatus": "CONNECTED",
                "needsReauth": false,
                "lastSyncedAt": null
            } }),
        )
    }

    #[test]
    fn a_reconnect_sends_pkce_opens_the_google_callback_and_completes_the_code() {
        let mut world = world(callback(200, "push://integrations/google/callback?code=c1&state=s1"), connected());
        assert_eq!(answer(world.run(GoogleReconnect::new())), (true, String::new()));
        assert_eq!(
            world.paths(),
            ["POST /integrations/google/connect", "POST exact-auth:", "POST /integrations/google/complete"]
        );
        let connect = &world.calls[0].body;
        assert_eq!(connect["codeChallengeMethod"], "S256");
        assert_eq!(connect["redirectUri"], "push://integrations/google/callback");
        let challenge = connect["codeChallenge"].as_str().unwrap();
        assert_eq!(challenge.len(), 43);
        let auth: Json = world.calls[1].body.clone();
        assert_eq!(auth["url"], AUTHORIZE);
        assert_eq!(auth["callback"], "push://integrations/google/callback");
        assert_eq!(auth["state"], "s1");
        let complete = &world.calls[2].body;
        assert_eq!(complete["integrationCode"], "c1");
        let verifier = complete["codeVerifier"].as_str().unwrap();
        assert_eq!(verifier.len(), 43);
        assert!(verifier.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(pkce_challenge(verifier), challenge);
    }

    #[test]
    fn a_failed_complete_keeps_the_reauth_state_and_says_to_retry() {
        let mut world = world(
            callback(200, "push://integrations/google/callback?code=c1&state=s1"),
            reply(401, json!({ "error": { "code": "UNAUTHENTICATED", "message": "bad code" } })),
        );
        assert_eq!(
            answer(world.run(GoogleReconnect::new())),
            (false, "연결하지 못했어요. 다시 시도해 주세요.".into())
        );
        assert!(world.paths().iter().any(|path| path == "POST /integrations/google/complete"));
    }

    #[test]
    fn a_cancelled_or_mismatched_callback_never_calls_complete() {
        let mut cancelled = world(callback(499, "cancelled"), connected());
        assert_eq!(
            answer(cancelled.run(GoogleReconnect::new())),
            (false, "연결하지 못했어요. 다시 시도해 주세요.".into())
        );
        assert!(!cancelled.paths().iter().any(|path| path.ends_with("/complete")));
        let mut mismatched = world(callback(200, "push://integrations/google/callback?code=c1&state=other"), connected());
        assert_eq!(
            answer(mismatched.run(GoogleReconnect::new())),
            (false, "연결하지 못했어요. 다시 시도해 주세요.".into())
        );
        assert!(!mismatched.paths().iter().any(|path| path.ends_with("/complete")));
    }
}
