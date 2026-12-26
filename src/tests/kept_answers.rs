use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use exact_data::Mixed;
use exact_kernel::Kernel;
use exact_plan::Plan;
use exact_runner::{DataError, DataSource, Outcome, Response, Runner, StoreWrite, Value};
use push_bot_data::PushBot;

const MAY_BE_KEPT: [&str; 6] = ["access", "updateGate", "exactDelivery", "exactPage", "exactTime", "exactViewport"];
const ACCOUNT_READINGS: [&str; 4] = ["me", "chatHead", "chatPlan", "codePlan"];

struct Script {
    ready: Arc<AtomicBool>,
    app_id: String,
}

impl DataSource for Script {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }

    fn app_id(&self) -> &str {
        &self.app_id
    }

    fn grants(&self) -> &str {
        "clipboard.read"
    }

    fn ready(&self) -> bool {
        self.ready.load(Ordering::Relaxed)
    }
}

fn contract() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")
}

fn plan() -> Plan {
    contract::compile_path(&contract()).expect("app.contract compiles")
}

fn source_of<'a>(plan: &'a Plan, resource: &str) -> Option<&'a str> {
    plan.resources.iter().find(|r| plan.str(r.name) == resource).map(|r| plan.str(r.source))
}

#[test]
fn every_account_resource_is_read_fresh_at_a_start() {
    let plan = plan();
    let unlisted: BTreeSet<&str> = plan
        .resources
        .iter()
        .filter(|r| !r.transient && !MAY_BE_KEPT.contains(&plan.str(r.source)))
        .map(|r| plan.str(r.source))
        .collect();
    assert_eq!(unlisted, BTreeSet::new());
}

fn answered(url: &str) -> Outcome {
    let data = if url.contains("/me/consents") {
        r#"{"terms":{"version":"1","termsValid":true}}"#
    } else if url.contains("/me/bot-access") {
        r#"{"status":"ADMITTED","phoneVerified":true}"#
    } else if url.contains("/bots/b1") {
        r#"{"id":"b1","kind":"company","displayName":"made-up","color":"teal"}"#
    } else if url.ends_with("/bots") {
        "[]"
    } else {
        "{}"
    };
    Outcome::Response(Response {
        status: 200,
        headers: vec![],
        body: format!(r#"{{"data":{data}}}"#).into_bytes(),
    })
}

#[derive(Default)]
struct Start {
    store: BTreeMap<String, Vec<u8>>,
    written: BTreeSet<String>,
    asked: BTreeSet<String>,
}

impl Start {
    fn persist(&mut self, writes: Vec<StoreWrite>) {
        for write in writes {
            match write.value {
                Some(value) => {
                    self.written.insert(write.name.clone());
                    self.store.insert(write.name, value);
                }
                None => {
                    self.store.remove(&write.name);
                }
            }
        }
    }

    fn account_entries<'a>(plan: &Plan, names: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
        names
            .filter_map(|name| name.strip_prefix("exact.kept."))
            .filter(|resource| !source_of(plan, resource).is_some_and(|source| MAY_BE_KEPT.contains(&source)))
            .map(str::to_string)
            .collect()
    }
}

fn start(earlier: Option<&BTreeMap<String, Vec<u8>>>, path: &str, every_resource_lasts: bool) -> Start {
    let ready = Arc::new(AtomicBool::new(false));
    let app_id = PushBot::default().app_id().to_string();
    let script = Script { ready: ready.clone(), app_id };
    let data = Mixed::new(script, PushBot::default(), &["chatClipboardText"], push_bot_data::RUST_SOURCES).expect("one app");
    let mut built = plan();
    if every_resource_lasts {
        built.resources.iter_mut().for_each(|r| r.transient = false);
    }
    let session = r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":9999999999999}"#;
    let mut run = Start::default();
    run.store
        .extend(earlier.into_iter().flatten().map(|(name, value)| (name.clone(), value.clone())));
    run.store.insert("session".into(), session.as_bytes().to_vec());
    let snapshot = run.store.clone().into_iter().collect();
    let mut r = Runner::boot_stored(built, data, Kernel::with_monospace(), snapshot, Default::default(), path).expect("the app boots");
    run.persist(r.take_store_writes());
    ready.store(true, Ordering::Relaxed);
    r.data_ready().expect("the data module is ready");
    for _ in 0..20 {
        for request in r.take_requests() {
            run.asked.insert(request.target.clone());
            r.fulfill(request.ticket, answered(&request.request.url)).expect("the answer commits");
        }
        run.persist(r.take_store_writes());
    }
    run
}

const PATHS: [&str; 4] = ["/", "/bots/b1", "/code/s1", "/my"];

#[test]
fn account_contents_answered_once_are_read_fresh_at_the_next_start() {
    let plan = plan();
    let mut asked = BTreeSet::new();
    let mut kept = BTreeSet::new();
    let mut access = false;
    for path in PATHS {
        let run = start(None, path, false);
        access |= run.written.contains("exact.kept.access");
        kept.extend(Start::account_entries(&plan, run.written.iter()));
        asked.extend(run.asked);
    }
    assert!(ACCOUNT_READINGS.iter().all(|name| asked.contains(*name)), "{asked:?}");
    assert!(access, "keeping is on");
    assert_eq!(kept, BTreeSet::new());
}

#[test]
fn a_signed_in_start_reads_account_contents_fresh() {
    let plan = plan();
    for path in PATHS {
        let earlier = start(None, path, true).store;
        let held = Start::account_entries(&plan, earlier.keys());
        assert!(held.contains("me"), "{path}: {held:?}");
        let run = start(Some(&earlier), path, false);
        assert_eq!(Start::account_entries(&plan, run.store.keys()), BTreeSet::new(), "{path}");
    }
}
