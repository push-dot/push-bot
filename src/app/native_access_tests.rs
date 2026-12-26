use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use exact_kernel::Kernel;
use exact_runner::{Outcome, Request, Runner};
use serde_json::json;

use super::native_tests::storage;
use crate::shared::testing::{header, reply};
use crate::PushBot;

type Kept = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Copy, PartialEq)]
enum Server {
    Admits,
    Silent,
    Offline,
    Ended,
    Waitlists,
    TokenRanOut,
}

struct Start {
    runner: Runner<PushBot>,
    store: Kept,
    fetched: Vec<String>,
    native: Vec<String>,
    server: Server,
    at: f64,
}

fn session(user: &str, expires: f64) -> Vec<u8> {
    json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": expires, "userId": user })
        .to_string()
        .into_bytes()
}

fn signed_in(user: &str) -> Kept {
    Kept::from([("session".into(), session(user, 9.0e15))])
}

fn served(server: Server, request: &Request) -> Option<Outcome> {
    let url = request.url.as_str();
    let path = url.rsplit("/v1/").next().unwrap_or_default().split('?').next().unwrap_or_default();
    let data = |value| Some(reply(200, json!({ "data": value })));
    match server {
        Server::Silent => None,
        Server::Offline => Some(crate::shared::infra::http::body::failed_read("offline")),
        Server::Ended => Some(reply(401, json!({ "error": { "code": "SESSION_REVOKED", "message": "ended" } }))),
        Server::TokenRanOut if path != "auth/refresh" && header(request, "Authorization") == Some("Bearer a") => {
            Some(reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "expired" } })))
        }
        Server::Admits | Server::Waitlists | Server::TokenRanOut => match path {
            "auth/refresh" => data(json!({ "accessToken": "a2", "refreshToken": "r2", "expiresIn": 3600 })),
            "me/consents" => data(
                json!({ "updatedAt": null, "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x", "marketing": false, "marketingAt": null } }),
            ),
            "me/bot-access" => {
                let status = if server != Server::Waitlists { "ADMITTED" } else { "WAITLISTED" };
                data(json!({ "status": status, "source": null, "invitesLeft": 0, "phoneVerified": true, "joinedAt": null, "admittedAt": null }))
            }
            "bots" => data(json!([])),
            _ => Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "none" } }))),
        },
    }
}

impl Start {
    fn new(store: &Kept, server: Server) -> Start {
        let plan = contract::compile_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")).expect("compiles");
        let snapshot = store.clone().into_iter().collect();
        let mut runner = Runner::boot_stored(plan, PushBot::default(), Kernel::with_monospace(), snapshot, Default::default(), "/").expect("boots");
        runner.set_module_target("ios");
        runner.listen(Arc::new(|| {}));
        Start {
            runner,
            store: store.clone(),
            fetched: Vec::new(),
            native: Vec::new(),
            server,
            at: 0.0,
        }
    }

    fn run(mut self, rounds: usize) -> Start {
        for _ in 0..rounds {
            for sent in self.runner.take_requests() {
                let told = match sent.request.storage.as_deref() {
                    Some(op) => Some(storage(op)),
                    None if sent.request.is_native() => {
                        self.native.push(String::from_utf8_lossy(&sent.request.body).into_owned());
                        Some(reply(200, json!({ "ok": true })))
                    }
                    None if sent.request.continuation.is_some() => None,
                    None => {
                        let url = sent.request.url.split("/api/v1/").last().unwrap_or_default();
                        self.fetched.push(format!("{} {url}", sent.request.method));
                        served(self.server, &sent.request)
                    }
                };
                if let Some(told) = told {
                    let _ = self.runner.fulfill(sent.ticket, told);
                }
            }
            let _ = self.runner.apply_announced();
            self.at += 100.3;
            let _ = self.runner.advance(self.at);
            for write in self.runner.take_store_writes() {
                match write.value {
                    Some(value) => self.store.insert(write.name, value),
                    None => self.store.remove(&write.name),
                };
            }
        }
        self
    }

    fn home(&self) -> bool {
        ["bots-loading", "bots-list"]
            .iter()
            .any(|id| !self.runner.kernel().find_by_test_id(id).is_empty())
    }

    fn entries(&self) -> usize {
        self.fetched.iter().filter(|line| *line == "GET me/bot-access").count()
    }
}

fn admitted_once() -> Kept {
    let first = Start::new(&signed_in("u1"), Server::Admits).run(15);
    assert!(first.home(), "{:?}", first.fetched);
    first.store
}

#[test]
fn a_later_start_shows_home_before_the_server_has_answered() {
    let kept = admitted_once();
    assert!(Start::new(&kept, Server::Silent).home(), "on the first frame");
    assert!(Start::new(&kept, Server::Silent).run(10).home());
    assert!(!Start::new(&signed_in("u1"), Server::Silent).run(10).home(), "without a kept answer");
}

#[test]
fn the_server_still_decides_after_the_kept_answer() {
    let kept = admitted_once();
    for server in [Server::Ended, Server::Waitlists] {
        let after = Start::new(&kept, server).run(15);
        assert!(!after.home(), "{:?}", after.fetched);
        assert!(!Start::new(&after.store, Server::Silent).run(5).home());
    }
}

#[test]
fn a_kept_answer_fits_one_account_and_one_app_version() {
    let kept = admitted_once();
    let mut other = kept.clone();
    other.insert("session".into(), session("u2", 9.0e15));
    assert!(!Start::new(&other, Server::Silent).home());

    let mut signed_out = kept.clone();
    signed_out.remove("session");
    let after = Start::new(&signed_out, Server::Silent).run(5);
    let mut again = after.store.clone();
    again.insert("session".into(), session("u1", 9.0e15));
    assert!(!Start::new(&again, Server::Silent).home());

    let mut older = kept.clone();
    let record = String::from_utf8(older["admitted"].clone()).expect("json");
    older.insert("admitted".into(), record.replace("\"version\":\"1.0.0\"", "\"version\":\"0.9.0\"").into_bytes());
    assert_ne!(older, kept);
    assert!(!Start::new(&older, Server::Silent).home());
}

#[test]
fn the_record_holds_the_answer_and_whom_it_belongs_to() {
    let kept = admitted_once();
    let record: serde_json::Value = serde_json::from_slice(&kept["admitted"]).expect("json");
    let mut names: Vec<&str> = record.as_object().expect("an object").keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["build", "locale", "terms", "user", "version"]);
}

#[test]
fn a_later_start_sends_no_more_than_the_first() {
    let kept = admitted_once();
    let sent = |store: &Kept| {
        let mut lines = Start::new(store, Server::Admits).run(30).fetched;
        lines.sort();
        lines
    };
    let mut without = kept.clone();
    without.remove("admitted");
    assert_eq!(sent(&kept), sent(&without));

    let lines = Start::new(&kept, Server::TokenRanOut).run(30).fetched;
    assert_eq!(lines.iter().filter(|line| line.contains("auth/refresh")).count(), 1, "{lines:?}");
}

#[test]
fn without_a_network_home_stays_and_the_server_is_not_asked_in_a_loop() {
    let kept = admitted_once();
    let mut start = Start::new(&kept, Server::Offline).run(30);
    assert!(start.home());
    assert_eq!(start.entries(), 1, "{:?}", start.fetched);
    assert!(!start.native.iter().any(|asked| asked.to_lowercase().contains("push")), "{:?}", start.native);
    start.server = Server::Admits;
    start = start.run(60);
    assert_eq!(start.entries(), 2, "{:?}", start.fetched);
    assert!(start.home());
    assert!(start.native.iter().any(|asked| asked.to_lowercase().contains("push")), "{:?}", start.native);
}
