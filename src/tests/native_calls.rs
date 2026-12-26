use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};

use exact_kernel::Kernel;
use exact_runner::{Answer, DataError, DataSource, Dispatch, Event, Outcome, Reply, Request, Response, Runner, Store, Value, Work};
use push_bot_data::features::auth::apple_request;
use push_bot_data::shared::infra::native::{clipboard, purchases, push};
use push_bot_data::PushBot;
use serde_json::{json, Value as Json};

const HOST_OPS: [&str; 8] = [
    "scanState",
    "cancelScan",
    "deleteTemp",
    "pdfText",
    "readScan",
    "coverPhoto",
    "writeUpload",
    "notifications",
];

const RUST_MODULE_CALLS: [(&str, &str, &str); 6] = [
    ("pushPermissionState", "push", "pushPermissionState"),
    ("purchasesStatus", "purchases", "purchasesStatus"),
    ("listPurchases", "purchases", "listPurchases"),
    ("unfinishedPurchases", "purchases", "unfinishedPurchases"),
    ("consume", "purchases", "consume"),
    ("acknowledge", "purchases", "acknowledge"),
];

const LISTED: &[&str] = &[
    "rust clipboard::read_text",
    "rust push::push_permission_state",
    "rust purchases::acknowledge",
    "rust purchases::consume",
    "rust purchases::list_purchases",
    "rust purchases::purchases_status",
    "rust purchases::unfinished_purchases",
    "rust request passkeys.get",
    "rust open_auth_session",
    "rust op cancelScan",
    "rust op coverPhoto",
    "rust op deleteTemp",
    "rust op notifications",
    "rust op pdfText",
    "rust op readScan",
    "rust op scanState",
    "rust op writeUpload",
    "typescript readText",
    "contract authenticate",
    "contract getDetails",
    "contract purchase",
    "contract purchasesStatus",
    "contract pushPermissionState",
    "contract pushSubscription",
    "contract restorePurchases",
    "contract storeUpdateStatus",
    "contract subscribePush",
    "contract openURL",
    "contract openSettings",
    "contract share",
    "contract showFile",
    "contract haptic",
    "contract file input",
];

struct App(PushBot);

fn built(name: &str, app: &mut PushBot, store: &mut Store) -> Request {
    let text = Value::str;
    let (source, args) = match name {
        "scanState" => ("scanProgress", vec![]),
        "cancelScan" => ("cancelScan", vec![text("r1")]),
        "readText" => return clipboard::read_text(),
        "apple" => return apple_request("made-up-nonce").expect("the Apple request"),
        "pushPermissionState" => return push::push_permission_state(),
        "purchasesStatus" => return purchases::purchases_status(),
        "listPurchases" => return purchases::list_purchases(),
        "unfinishedPurchases" => return purchases::unfinished_purchases(),
        "consume" => return purchases::consume(&purchases::ConsumeOptions { purchase_token: "t".into() }).unwrap(),
        "acknowledge" => return purchases::acknowledge(&purchases::AcknowledgeOptions { purchase_token: "t".into() }).unwrap(),
        op => return Request::native(json!({ "op": op, "path": "app:/tmp/picked/a.pdf" }).to_string().into_bytes()),
    };
    match app.answer(store, source, &args).expect("the app has this source") {
        Answer::Later(request) => request,
        _ => panic!("{source} asked for nothing"),
    }
}

impl DataSource for App {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }

    fn grants(&self) -> &str {
        self.0.grants()
    }

    fn answer(&mut self, store: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        if source != "rust" {
            return Err(DataError::UnknownSource(source.into()));
        }
        let name = args.first().and_then(Value::as_str).unwrap_or_default().to_string();
        Ok(Answer::Later(built(&name, &mut self.0, store)))
    }

    fn parse(&mut self, _: &mut Store, _: &str, _: &[Value], _: Outcome) -> Result<Answer, DataError> {
        Ok(Answer::Now(Value::record(vec![Value::str("")])))
    }
}

fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

type Heard = Arc<Mutex<Vec<Json>>>;

fn boot() -> (Runner<App>, Heard) {
    let plan = contract::compile_path(&path("tests/fixtures/native_calls/app.contract")).expect("the fixture compiles");
    let mut r = Runner::boot(plan, App(PushBot::default()), Kernel::with_monospace(), Default::default(), "/").expect("the fixture boots");
    r.set_module_target("ios");
    r.bind_extensions(&["clipboard", "local-auth", "passkeys", "purchases", "push", "sign-in", "store-update"], &[]);
    r.native_slot().host_call(Some(Arc::new(|_: &[u8]| {
        Ok(br#"{"available":true,"providers":{"apple":{"active":true,"passive":true,"withPublicKey":true},"google":{"active":false,"passive":false,"withPublicKey":false}}}"#.to_vec())
    })));
    let heard: Heard = Arc::default();
    let log = heard.clone();
    r.native_slot().set(Some(Arc::new(move |body: Vec<u8>, reply: Reply| {
        log.lock().unwrap().push(serde_json::from_slice(&body).expect("a native call is JSON"));
        reply.send(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: b"null".to_vec(),
        }));
    })));
    (r, heard)
}

fn drain(r: &mut Runner<App>) {
    loop {
        let requests = r.take_requests();
        if requests.is_empty() {
            return;
        }
        for q in requests {
            let outcome = match r.native_work(&q.request) {
                Dispatch::Run(Work::Now(now)) => now(),
                Dispatch::Run(Work::Later(work)) => {
                    let (sent, received) = mpsc::channel();
                    work(Reply::new(move |outcome| sent.send(outcome).unwrap()));
                    received.recv().unwrap()
                }
                _ => panic!("{} reaches nothing", q.target),
            };
            r.fulfill(q.ticket, outcome).unwrap();
        }
    }
}

fn tap(r: &mut Runner<App>, id: &str) {
    let key = r.kernel().find_by_test_id(id)[0];
    let view = r.kernel().node_by_key(key).unwrap().id;
    r.dispatch(view, Event::Press).unwrap();
    drain(r);
}

fn arrived(heard: &Heard, extension: &str, name: &str) -> bool {
    heard
        .lock()
        .unwrap()
        .iter()
        .any(|c| c["extension"] == extension && (c["send"] == name || c["source"] == name))
}

#[test]
fn every_native_call_of_the_app_arrives_at_the_platform() {
    let (mut r, heard) = boot();
    drain(&mut r);
    for button in ["read", "check", "ask", "buy", "restore", "readText", "apple"] {
        tap(&mut r, button);
    }
    for (button, _, _) in RUST_MODULE_CALLS {
        tap(&mut r, button);
    }
    for op in HOST_OPS {
        tap(&mut r, op);
    }
    let refusals: Vec<String> = r
        .journal()
        .filter(|l| l.contains("refused") || l.contains("substituted"))
        .map(str::to_string)
        .collect();
    let mut missing = vec![];
    for (extension, name) in [
        ("push", "pushPermissionState"),
        ("push", "pushSubscription"),
        ("push", "subscribePush"),
        ("purchases", "purchasesStatus"),
        ("purchases", "getDetails"),
        ("purchases", "purchase"),
        ("purchases", "restorePurchases"),
        ("store-update", "storeUpdateStatus"),
        ("local-auth", "authenticate"),
        ("clipboard", "readText"),
        ("sign-in", "identity"),
    ]
    .into_iter()
    .chain(RUST_MODULE_CALLS.map(|(_, e, n)| (e, n)))
    {
        if !arrived(&heard, extension, name) {
            missing.push(format!("{extension}.{name}"));
        }
    }
    for op in HOST_OPS {
        if !heard.lock().unwrap().iter().any(|c| c["op"] == op) {
            missing.push(format!("op {op}"));
        }
    }
    assert!(missing.is_empty(), "did not arrive: {missing:?}\n{refusals:#?}");
}

#[test]
fn the_app_plan_names_every_module_call_in_the_list() {
    let plan = contract::compile_path(&path("../app.contract")).expect("app.contract compiles");
    let named: BTreeSet<String> = plan
        .modules
        .iter()
        .map(|m| format!("{}.{}", plan.str(m.extension), plan.str(m.declared)))
        .collect();
    for call in [
        "local-auth.authenticate",
        "purchases.getDetails",
        "purchases.purchase",
        "purchases.purchasesStatus",
        "purchases.restorePurchases",
        "push.pushPermissionState",
        "push.pushSubscription",
        "push.subscribePush",
        "store-update.storeUpdateStatus",
    ] {
        assert!(named.contains(call), "{call} is not in the plan: {named:?}");
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let at = entry.unwrap().path();
        let name = at.file_name().unwrap().to_string_lossy().into_owned();
        if at.is_dir() {
            if !["tests", "fixtures", "target"].contains(&name.as_str()) {
                files(&at, out);
            }
        } else if !name.ends_with("tests.rs") && !name.ends_with(".test.contract") {
            out.push(at);
        }
    }
}

fn word_before(text: &str) -> &str {
    let start = text.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + 1);
    &text[start..]
}

fn calls_of(file: &Path, text: &str, found: &mut BTreeSet<String>) {
    let name = file.to_string_lossy();
    if name.ends_with(".rs") {
        for module in ["clipboard", "purchases", "push", "sign_in"] {
            let head = format!("{module}::");
            for (at, _) in text.match_indices(&head) {
                let rest = &text[at + head.len()..];
                let call: String = rest.chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
                let before = word_before(&text[..at]);
                if before.is_empty() && !call.is_empty() && !call.ends_with("_reply") && rest[call.len()..].starts_with('(') {
                    found.insert(format!("rust {module}::{call}"));
                }
            }
        }
        for head in ["\"op\": \"", "\"op\":\""] {
            for (at, _) in text.match_indices(head) {
                let op: String = text[at + head.len()..].chars().take_while(|c| c.is_alphanumeric()).collect();
                found.insert(format!("rust op {op}"));
            }
        }
        for (at, head) in text.match_indices("modules::request(") {
            let mut quoted = text[at + head.len()..].split('"').skip(1).step_by(2);
            let extension = quoted.next().unwrap_or_default();
            let call = quoted.nth(1).unwrap_or_default();
            found.insert(format!("rust request {extension}.{call}"));
        }
        if text.contains("open_auth_session(") {
            found.insert("rust open_auth_session".into());
        }
        return;
    }
    let typescript = name.ends_with(".ts");
    for line in text.lines() {
        if line.contains("from \"@exact/") || line.contains("from '@exact/") {
            let imported = line.split(" from ").next().unwrap_or_default();
            for word in imported.split(|c: char| !c.is_alphanumeric()) {
                if word.starts_with(|c: char| c.is_ascii_lowercase()) && !["use", "import", "type"].contains(&word) {
                    found.insert(format!("{} {word}", if typescript { "typescript" } else { "contract" }));
                }
            }
        }
    }
    for builtin in ["openURL", "openSettings", "share", "showFile", "haptic"] {
        if text.match_indices(&format!("{builtin}(")).any(|(at, _)| word_before(&text[..at]).is_empty()) {
            found.insert(format!("contract {builtin}"));
        }
    }
    if text.contains("input type=\"file\"") {
        found.insert("contract file input".into());
    }
}

#[test]
fn a_native_call_that_is_not_in_the_list_fails() {
    let mut sources = vec![path("../app.contract"), path("../app.ts")];
    files(&path("."), &mut sources);
    let mut found = BTreeSet::new();
    for file in sources {
        let kind = file.extension().and_then(|e| e.to_str()).unwrap_or_default();
        if ["rs", "contract", "ts"].contains(&kind) {
            calls_of(&file, &std::fs::read_to_string(&file).unwrap(), &mut found);
        }
    }
    let listed: BTreeSet<String> = LISTED.iter().map(|s| s.to_string()).collect();
    let unlisted: Vec<&String> = found.difference(&listed).collect();
    let gone: Vec<&String> = listed.difference(&found).collect();
    assert!(
        unlisted.is_empty() && gone.is_empty(),
        "not listed: {unlisted:?}\nlisted but not found: {gone:?}"
    );
}
