use exact_runner::{Outcome, Request, Response, Store};
use serde_json::json;

use super::refresher::*;
use crate::app::App;
use crate::features::auth::SETTLE_TIMEOUT_MS;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::api::session::Session;
use crate::shared::infra::http::{data, Exchange, Method, Options, Step};
use crate::shared::infra::secret::Sessions;
use crate::shared::testing::{body_of, header, offline, reply, store};

const BASE: &str = "https://api.test/api/v1";
const NOW: f64 = 1_000_000.0;

fn session(n: u32) -> Session {
    Session {
        access_token: format!("a{n}"),
        refresh_token: format!("r{n}"),
        access_expires_at: 0.0,
        user_id: String::new(),
    }
}

fn grant(n: u32) -> Outcome {
    reply(
        200,
        json!({ "data": { "accessToken": format!("a{n}"), "refreshToken": format!("r{n}"), "expiresIn": 900 } }),
    )
}

struct Setup {
    store: Store,
    sessions: Sessions,
    refresh: Refresher,
}

impl Setup {
    fn new() -> Setup {
        let mut setup = Setup {
            store: store(&[]),
            sessions: Sessions::default(),
            refresh: Refresher::default(),
        };
        setup.sessions.save(&mut setup.store, &session(1)).unwrap();
        setup
    }

    fn ask(&mut self, sent: &str) -> Ask {
        self.refresh.refresh(&self.store, &self.sessions, BASE, Some(sent), 0)
    }

    fn start(&mut self, sent: &str) -> (u64, String) {
        match self.ask(sent) {
            Ask::Start(id, request) => (id, body_of(&request)["refreshToken"].as_str().unwrap().to_string()),
            other => panic!("expected an exchange, got {other:?}"),
        }
    }

    fn answer(&mut self, flight: u64, outcome: Outcome) -> bool {
        self.refresh.landed(&mut self.store, &mut self.sessions, flight, outcome, 0.0).renewed
    }

    fn switch_to(&mut self, n: u32) {
        self.sessions.clear(&mut self.store).unwrap();
        self.sessions.save(&mut self.store, &session(n)).unwrap();
    }

    fn refresh_token(&self) -> Option<String> {
        Sessions::load(&self.store).map(|s| s.refresh_token)
    }
}

#[test]
fn a_refresh_answered_after_a_sign_out_does_not_sign_the_person_back_in() {
    let mut s = Setup::new();
    let before = s.sessions.sign_in();
    let (flight, _) = s.start("a1");
    s.sessions.clear(&mut s.store).unwrap();
    assert!(!s.answer(flight, grant(2)));
    assert_eq!(Sessions::load(&s.store), None);
    assert_eq!(s.sessions.sign_in(), before + 1);
}

#[test]
fn a_refresh_answered_after_another_sign_in_keeps_the_new_session_and_does_not_retry_as_it() {
    let mut s = Setup::new();
    let (flight, _) = s.start("a1");
    s.switch_to(3);
    assert!(!s.answer(flight, grant(2)));
    assert_eq!(s.refresh_token().as_deref(), Some("r3"));
}

#[test]
fn a_refresh_of_the_current_session_keeps_the_rotated_tokens() {
    let mut s = Setup::new();
    let (flight, asked) = s.start("a1");
    assert_eq!(asked, "r1");
    assert!(s.answer(flight, grant(2)));
    assert_eq!(s.refresh_token().as_deref(), Some("r2"));
}

#[test]
fn a_request_sent_before_a_refresh_of_the_same_sign_in_retries_with_the_rotated_token() {
    let mut s = Setup::new();
    let (flight, _) = s.start("a1");
    s.answer(flight, grant(2));
    assert_eq!(s.ask("a1"), Ask::Now(true));
}

#[test]
fn a_request_sent_as_an_earlier_account_is_not_retried_as_the_one_signed_in_now() {
    let mut s = Setup::new();
    s.switch_to(3);
    assert_eq!(s.ask("a1"), Ask::Now(false));
}

#[test]
fn a_token_rotated_under_one_sign_in_does_not_retry_under_the_next() {
    let mut s = Setup::new();
    let (flight, _) = s.start("a1");
    s.answer(flight, grant(2));
    s.switch_to(3);
    assert_eq!(s.ask("a1"), Ask::Now(false));
}

#[test]
fn a_request_of_the_new_sign_in_does_not_join_the_exchange_of_the_one_before() {
    let mut s = Setup::new();
    let (x, first) = s.start("a1");
    s.switch_to(3);
    let (y, second) = s.start("a3");
    assert_eq!([first, second], ["r1", "r3"]);
    assert_eq!([s.answer(x, grant(2)), s.answer(y, grant(4))], [false, true]);
    assert_eq!(s.refresh_token().as_deref(), Some("r4"));
}

#[test]
fn requests_of_one_sign_in_join_the_exchange_in_flight_and_hear_its_answer() {
    let mut s = Setup::new();
    let (flight, _) = s.start("a1");
    assert_eq!(s.refresh.refresh(&s.store, &s.sessions, BASE, Some("a1"), 7), Ask::Wait);
    let landed = s.refresh.landed(&mut s.store, &mut s.sessions, flight, grant(2), 0.0);
    assert_eq!(
        landed,
        Landed {
            renewed: true,
            waiters: vec![0, 7],
            failure: None
        }
    );
}

#[test]
fn freeze_waits_for_the_exchange_in_flight() {
    let mut s = Setup::new();
    let (flight, _) = s.start("a1");
    assert!(!s.refresh.freeze(&s.sessions, 9));
    let landed = s.refresh.landed(&mut s.store, &mut s.sessions, flight, grant(2), 0.0);
    assert!(landed.waiters.contains(&9));
    assert_eq!(s.refresh_token().as_deref(), Some("r2"));
}

#[test]
fn freeze_over_a_hung_exchange_is_left_to_the_callers_timeout() {
    let mut s = Setup::new();
    s.start("a1");
    assert!(!s.refresh.freeze(&s.sessions, 9));
    assert_eq!(SETTLE_TIMEOUT_MS, 5_000.0);
}

#[test]
fn after_freeze_no_new_exchange_starts_so_the_refresh_token_a_sign_out_reads_stays_the_last_one() {
    let mut s = Setup::new();
    assert!(s.refresh.freeze(&s.sessions, 9));
    assert_eq!(s.ask("a1"), Ask::Now(false));
    assert_eq!(s.refresh_token().as_deref(), Some("r1"));
}

#[test]
fn a_new_sign_in_is_not_frozen_by_the_sign_out_before_it() {
    let mut s = Setup::new();
    s.refresh.freeze(&s.sessions, 9);
    s.switch_to(3);
    assert_eq!(s.start("a3").1, "r3");
}

struct Client {
    store: Store,
    sessions: Sessions,
    refresh: Refresher,
    calls: Vec<Request>,
}

impl Client {
    fn new(access_token: &str, access_expires_at: f64) -> Client {
        let stored = json!({ "accessToken": access_token, "refreshToken": format!("refresh-of-{access_token}"), "accessExpiresAt": access_expires_at });
        Client {
            store: store(&[("session", &stored.to_string())]),
            sessions: Sessions::default(),
            refresh: Refresher::default(),
            calls: vec![],
        }
    }

    fn send(&mut self, route: &mut impl FnMut(&Request) -> Outcome, request: Request) -> Outcome {
        let outcome = route(&request);
        self.calls.push(request);
        outcome
    }

    fn run(&mut self, paths: &[&str], mut route: impl FnMut(&Request) -> Outcome) -> Vec<Result<Response, ApiFailure>> {
        let mut exchanges: Vec<Exchange> = paths.iter().map(|p| Exchange::new(Method::Get, p, Options::default(), || "k".into())).collect();
        let token = access_token(&self.store);
        let mut steps: Vec<Option<Step>> = exchanges.iter_mut().map(|e| Some(Step::Send(e.send(BASE, token.as_deref())))).collect();
        let mut results: Vec<Option<Result<Response, ApiFailure>>> = paths.iter().map(|_| None).collect();
        let mut flights = vec![];
        loop {
            let mut progressed = false;
            for i in 0..paths.len() {
                match steps[i].take() {
                    Some(Step::Send(request)) => {
                        let outcome = self.send(&mut route, request);
                        steps[i] = Some(exchanges[i].landed(outcome));
                        progressed = true;
                    }
                    Some(Step::Refresh(sent)) => match self.refresh.refresh(&self.store, &self.sessions, BASE, Some(&sent), i as u64) {
                        Ask::Now(renewed) => {
                            steps[i] = Some(exchanges[i].refreshed(BASE, renewed, access_token(&self.store).as_deref()));
                            progressed = true;
                        }
                        Ask::Start(id, request) => flights.push((id, request)),
                        Ask::Wait => {}
                    },
                    Some(Step::Wait(_)) => {}
                    Some(Step::Done(result)) => results[i] = Some(result),
                    None => {}
                }
            }
            if progressed {
                continue;
            }
            let Some((id, request)) = flights.pop() else { break };
            let outcome = self.send(&mut route, request);
            let landed = self.refresh.landed(&mut self.store, &mut self.sessions, id, outcome, NOW);
            for w in landed.waiters {
                steps[w as usize] =
                    Some(exchanges[w as usize].refreshed_with(BASE, landed.renewed, access_token(&self.store).as_deref(), landed.failure.clone()));
            }
        }
        results.into_iter().map(Option::unwrap).collect()
    }
}

fn expired() -> Outcome {
    reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "expired" } }))
}

fn refreshing(request: &Request) -> Outcome {
    if request.url.ends_with("/auth/refresh") {
        return reply(200, json!({ "data": { "accessToken": "new", "refreshToken": "r2", "expiresIn": 900 } }));
    }
    if header(request, "Authorization") == Some("Bearer new") {
        reply(200, json!({ "data": "ok" }))
    } else {
        expired()
    }
}

fn path_and_bearer(r: &Request) -> (String, Option<String>) {
    (r.url.replace(BASE, ""), header(r, "Authorization").map(str::to_string))
}

#[test]
fn a_401_refreshes_the_session_once_and_retries_the_request_with_the_new_token() {
    let mut client = Client::new("old", NOW + 600_000.0);
    let results = client.run(&["bots"], refreshing);
    assert_eq!(data(results[0].as_ref().unwrap()), Ok(Some(json!("ok"))));
    let seen: Vec<_> = client.calls.iter().map(path_and_bearer).collect();
    assert_eq!(
        seen,
        [
            ("/bots".into(), Some("Bearer old".into())),
            ("/auth/refresh".into(), None),
            ("/bots".into(), Some("Bearer new".into()))
        ]
    );
    assert_eq!(body_of(&client.calls[1]), json!({ "refreshToken": "refresh-of-old" }));
    assert_eq!(
        Sessions::load(&client.store),
        Some(Session {
            access_token: "new".into(),
            refresh_token: "r2".into(),
            access_expires_at: NOW + 900_000.0,
            user_id: String::new(),
        })
    );
}

#[test]
fn requests_that_hit_401_together_share_one_refresh() {
    let mut client = Client::new("old", NOW + 600_000.0);
    let results = client.run(&["bots", "materials", "me/profile"], refreshing);
    assert!(results.iter().all(Result::is_ok));
    assert_eq!(client.calls.iter().filter(|c| c.url.ends_with("/auth/refresh")).count(), 1);
}

#[test]
fn a_refused_refresh_signs_the_person_out_and_the_request_fails_as_unauthorized() {
    let mut client = Client::new("old", NOW + 600_000.0);
    let results = client.run(&["bots"], |r| {
        if r.url.ends_with("/auth/refresh") {
            reply(401, json!({ "error": { "code": "INVALID_GRANT", "message": "revoked" } }))
        } else {
            expired()
        }
    });
    assert_eq!(results[0].as_ref().unwrap_err().kind, ErrorKind::Unauthorized);
    assert_eq!(client.store.get("session"), None);
    assert_eq!(client.calls.len(), 2);
}

#[test]
fn a_refused_refresh_gives_the_waiting_request_its_code() {
    let mut client = Client::new("old", NOW + 600_000.0);
    let results = client.run(&["bots"], |r| {
        if r.url.ends_with("/auth/refresh") {
            reply(401, json!({ "error": { "code": "SESSION_REPLACED", "message": "replaced" } }))
        } else {
            expired()
        }
    });
    assert_eq!(results[0].as_ref().unwrap_err().code, "SESSION_REPLACED");
}

#[test]
fn a_refresh_lost_to_the_network_keeps_the_session_for_the_next_try() {
    let mut client = Client::new("old", NOW + 600_000.0);
    let results = client.run(&["bots"], |r| if r.url.ends_with("/auth/refresh") { offline("offline") } else { expired() });
    assert_eq!(results[0].as_ref().unwrap_err().kind, ErrorKind::Unauthorized);
    assert!(client.store.get("session").is_some());
}

#[test]
fn a_malformed_refresh_reply_keeps_the_session_and_fails_as_invalid_response() {
    for body in [
        json!({}),
        json!({ "data": { "accessToken": "new", "refreshToken": "r2" } }),
        json!({ "data": { "accessToken": "new", "refreshToken": "r2", "expiresIn": "900" } }),
    ] {
        assert_eq!(exchange_reply(reply(200, body.clone())).unwrap_err().code, "INVALID_RESPONSE");
        let mut client = Client::new("old", NOW + 600_000.0);
        let results = client.run(&["bots"], |r| {
            if r.url.ends_with("/auth/refresh") {
                reply(200, body.clone())
            } else {
                expired()
            }
        });
        assert_eq!(results[0].as_ref().unwrap_err().kind, ErrorKind::Unauthorized);
        assert_eq!(access_token(&client.store).as_deref(), Some("old"));
        assert_eq!(client.calls.len(), 2);
    }
}

#[test]
fn fresh_refreshes_first_when_access_expires_within_a_minute_and_renew_always_does() {
    let mut soon = Client::new("old", NOW + 30_000.0);
    assert!(matches!(soon.refresh.fresh(&soon.store, &soon.sessions, BASE, NOW, false, 0), Ask::Start(..)));
    let mut later = Client::new("old", NOW + 600_000.0);
    assert_eq!(later.refresh.fresh(&later.store, &later.sessions, BASE, NOW, false, 0), Ask::Now(false));
    assert!(matches!(later.refresh.fresh(&later.store, &later.sessions, BASE, NOW, true, 0), Ask::Start(..)));
    let mut out = Client::new("old", 0.0);
    out.sessions.clear(&mut out.store).unwrap();
    assert_eq!(out.refresh.fresh(&out.store, &out.sessions, BASE, NOW, true, 0), Ask::Now(false));
}

#[test]
fn the_exchange_sends_json_and_client_version_headers_and_reads_the_grant_inside_data() {
    let request = exchange_request(BASE, "r1", "1.0.0", "ko", "");
    assert_eq!(request.url, "https://api.test/api/v1/auth/refresh");
    assert_eq!(
        (
            header(&request, "Authorization"),
            header(&request, "X-Client-App"),
            header(&request, "X-Client-Version"),
            header(&request, "Accept-Language"),
        ),
        (None, None, Some("1.0.0"), Some("ko"))
    );
    assert_eq!(header(&request, "X-Time-Zone"), None);
    let mut app = App::new(BASE, |_| "key".into(), Default::default());
    app.set_time_zone("America/New_York");
    let zoned = exchange_request(BASE, "r1", "1.0.0", "ko", &app.time_zone);
    assert_eq!(header(&zoned, "X-Time-Zone"), Some("America/New_York"));
    assert_eq!(exchange_reply(grant(2)).unwrap().refresh_token, "r2");
    let failure = exchange_reply(reply(500, json!("x"))).unwrap_err();
    assert_eq!((failure.kind, failure.message.as_str()), (ErrorKind::Server, "refresh failed"));
}

#[test]
fn a_rotation_answered_while_the_keychain_is_unreadable_is_kept_and_a_refusal_then_signs_no_one_out() {
    let mut s = Setup::new();
    let (flight, _) = s.start("a1");
    s.store = store(&[("exact.unavailable.session", "")]);
    assert!(s.answer(flight, grant(2)));
    assert_eq!(s.refresh_token().as_deref(), Some("r2"));
    let mut refused = Setup::new();
    let (flight, _) = refused.start("a1");
    refused.store = store(&[("exact.unavailable.session", "")]);
    assert!(!refused.answer(flight, reply(401, json!({ "error": { "code": "INVALID_GRANT" } }))));
    assert!(Sessions::read(&refused.store).is_err());
}

#[test]
fn a_thaw_lets_the_sign_in_refresh_again() {
    let mut s = Setup::new();
    assert!(s.refresh.freeze(&s.sessions, 9));
    assert_eq!(s.ask("a1"), Ask::Now(false));
    s.refresh.thaw(&s.sessions);
    assert_eq!(s.start("a1").1, "r1");
}

#[test]
fn a_refresh_answer_without_a_user_keeps_the_account_of_the_session() {
    let mut s = Setup::new();
    s.sessions
        .save(
            &mut s.store,
            &Session {
                user_id: "u1".into(),
                ..session(1)
            },
        )
        .unwrap();
    let (flight, _) = s.start("a1");
    assert!(s.answer(flight, grant(2)));
    let kept = Sessions::load(&s.store).unwrap();
    assert_eq!((kept.access_token.as_str(), kept.user_id.as_str()), ("a2", "u1"));
}
