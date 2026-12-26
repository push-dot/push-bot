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
        r#"{"updatedAt":null,"terms":{"version":"1.3","age14At":"x","serviceTermsAt":"x","privacyAt":"x","marketing":false,"marketingAt":null}}"#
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

fn older_app(ready: Arc<AtomicBool>) -> Mixed<Script, PushBot> {
    let app_id = PushBot::default().app_id().to_string();
    let script = Script { ready, app_id };
    let rust: Vec<&str> = push_bot_data::RUST_SOURCES
        .iter()
        .copied()
        .filter(|source| *source != "chatClipboardText")
        .collect();
    Mixed::new(script, PushBot::default(), &["chatClipboardText"], &rust).expect("one app")
}

fn run<D: DataSource>(data: D, ready: impl FnOnce(), earlier: Option<&BTreeMap<String, Vec<u8>>>, path: &str, every_resource_lasts: bool) -> Start {
    let mut built = plan();
    if every_resource_lasts {
        built.resources.iter_mut().for_each(|r| r.transient = false);
    }
    let session = r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":9999999999999,"userId":"u1"}"#;
    let mut run = Start::default();
    run.store
        .extend(earlier.into_iter().flatten().map(|(name, value)| (name.clone(), value.clone())));
    run.store.insert("session".into(), session.as_bytes().to_vec());
    let snapshot = run.store.clone().into_iter().collect();
    let mut r = Runner::boot_stored(built, data, Kernel::with_monospace(), snapshot, Default::default(), path).expect("the app boots");
    run.persist(r.take_store_writes());
    ready();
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

fn shipped(earlier: Option<&BTreeMap<String, Vec<u8>>>, path: &str, every_resource_lasts: bool) -> Start {
    run(PushBot::default(), || {}, earlier, path, every_resource_lasts)
}

fn older(path: &str) -> Start {
    let ready = Arc::new(AtomicBool::new(false));
    let data = older_app(ready.clone());
    run(data, move || ready.store(true, Ordering::Relaxed), None, path, true)
}

fn kept_of(store: &BTreeMap<String, Vec<u8>>) -> BTreeSet<&String> {
    store.keys().filter(|name| name.starts_with("exact.kept.")).collect()
}

fn first_frame<D: DataSource>(data: D, store: &BTreeMap<String, Vec<u8>>, path: &str) -> BTreeSet<String> {
    let snapshot = store.clone().into_iter().collect();
    let r = Runner::boot_stored(plan(), data, Kernel::with_monospace(), snapshot, Default::default(), path).expect("the app boots");
    test_ids_on_screen(&r)
}

fn test_ids_on_screen<D: DataSource>(r: &Runner<D>) -> BTreeSet<String> {
    literal_test_ids(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .into_iter()
        .filter(|id| !r.kernel().find_by_test_id(id).is_empty())
        .collect()
}

fn literal_test_ids(app: &Path) -> BTreeSet<String> {
    let mut files = vec![app.join("app.contract")];
    let mut folders = vec![app.join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a source folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "contract") {
                files.push(path);
            }
        }
    }
    files
        .iter()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file).expect("a contract file");
            text.split("testId=\"")
                .skip(1)
                .filter_map(|rest| rest.split('"').next().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .collect()
}

const PATHS: [&str; 4] = ["/", "/bots/b1", "/code/s1", "/my"];

#[test]
fn a_start_as_the_shell_builds_the_app_keeps_no_answer() {
    for path in PATHS {
        for every_resource_lasts in [false, true] {
            let run = shipped(None, path, every_resource_lasts);
            assert!(!run.asked.is_empty(), "{path}");
            let written: Vec<&String> = run.written.iter().filter(|name| name.starts_with("exact.kept.")).collect();
            assert_eq!(written, Vec::<&String>::new(), "{path}");
        }
    }
}

#[test]
fn answers_an_older_version_kept_are_never_shown() {
    for path in PATHS {
        let old = older(path).store;
        assert!(old.contains_key("exact.kept.me"), "{path}: {:?}", kept_of(&old));
        let mut clean = old.clone();
        clean.retain(|name, _| !name.starts_with("exact.kept."));
        let shown = first_frame(PushBot::default(), &clean, path);
        assert!(!shown.is_empty(), "{path}");
        assert_eq!(first_frame(PushBot::default(), &old, path), shown, "{path}");
        let after = shipped(Some(&old), path, false);
        assert_eq!(kept_of(&after.store), BTreeSet::new(), "{path}");
    }
}

#[test]
fn the_first_frame_of_a_later_start_is_what_an_older_version_showed_once_its_module_loaded() {
    let old = older("/").store;
    let ready = Arc::new(AtomicBool::new(false));
    let snapshot = old.into_iter().collect();
    let mut r = Runner::boot_stored(plan(), older_app(ready.clone()), Kernel::with_monospace(), snapshot, Default::default(), "/").expect("boots");
    ready.store(true, Ordering::Relaxed);
    r.data_ready().expect("the data module is ready");
    let new = shipped(None, "/", false).store;
    assert_eq!(first_frame(PushBot::default(), &new, "/"), test_ids_on_screen(&r));
}
