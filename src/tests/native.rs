use std::collections::BTreeSet;
use std::path::Path;

use exact_kernel::{Kernel, PropId};
use std::sync::{mpsc, Arc, Mutex};

use exact_runner::{Answer, DataError, DataSource, Dispatch, Event, Outcome, Reply, Response, Runner, Store, Value, Work};
use push_bot_data::features::auth::apple_request;
use push_bot_data::shared::infra::native::{clipboard, purchases, push};
use serde_json::Value as Json;

const REFUSED: &str = "not a module this app's plan names";

const PRODUCT: &str = "push.bot.pro.monthly";

#[derive(Default)]
struct Probe {
    clipboard: Option<String>,
    apple: Option<String>,
}

fn probe(text: &str) -> Value {
    Value::record(vec![Value::str(text)])
}

fn module_error(e: exact_data::modules::ModuleError) -> String {
    format!("error {}", e.code)
}

impl DataSource for Probe {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }

    fn grants(&self) -> &str {
        "clipboard.read\nauth.apple app.push.bot"
    }

    fn answer(&mut self, _: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        Ok(match source {
            "purchasesProbe" => Answer::Later(purchases::purchases_status()),
            "pushProbe" => Answer::Later(push::push_permission_state()),
            "detailsProbe" => Answer::Later(purchases::get_details(&purchases::GetDetailsOptions {
                item_ids: vec![PRODUCT.into()],
            })?),
            "clipboardProbe" => Answer::Now(probe(self.clipboard.as_deref().unwrap_or("not asked"))),
            "appleProbe" => Answer::Now(probe(self.apple.as_deref().unwrap_or("not asked"))),
            "clipboardRead" => Answer::Later(clipboard::read_text()),
            "appleSignIn" => Answer::Later(apple_request("made-up-nonce").expect("the Apple request")),
            "clipboardWrite" => {
                let data = args.first().and_then(Value::as_str).unwrap_or_default().to_string();
                Answer::Later(clipboard::write_text(&clipboard::WriteTextOptions { data })?)
            }
            _ => return Err(DataError::UnknownSource(source.into())),
        })
    }

    fn parse(&mut self, _: &mut Store, source: &str, _: &[Value], outcome: Outcome) -> Result<Answer, DataError> {
        let text = match source {
            "purchasesProbe" => purchases::purchases_status_reply(&outcome).map_or_else(module_error, |s| format!("store {}", s.store)),
            "pushProbe" => push::push_permission_state_reply(&outcome).map_or_else(module_error, |s| format!("permission {}", s.state)),
            "detailsProbe" => purchases::get_details_reply(&outcome).map_or_else(module_error, |d| format!("{} items", d.len())),
            "clipboardRead" => clipboard::read_text_reply(&outcome).map_or_else(module_error, |t| format!("pasted {t:?}")),
            "clipboardWrite" => clipboard::write_text_reply(&outcome).map_or_else(module_error, |()| "copied".into()),
            "appleSignIn" => exact_data::modules::reply("passkeys.get", &outcome).map_or_else(module_error, |credential| {
                format!("signed {}", credential["token"].as_str().unwrap_or_default())
            }),
            _ => return Err(DataError::UnknownSource(source.into())),
        };
        if source.starts_with("clipboard") {
            self.clipboard = Some(text.clone());
        }
        if source == "appleSignIn" {
            self.apple = Some(text.clone());
        }
        Ok(Answer::Now(probe(&text)))
    }
}

type Heard = Arc<Mutex<Vec<Json>>>;

fn platform(r: &Runner<Probe>, answers: &'static [(&'static str, &'static str)]) -> Heard {
    let heard: Heard = Arc::default();
    let log = heard.clone();
    r.native_slot().set(Some(Arc::new(move |body: Vec<u8>, reply: Reply| {
        let call: Json = serde_json::from_slice(&body).expect("a module call is JSON");
        let name = call
            .get("send")
            .or_else(|| call.get("source"))
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_string();
        log.lock().unwrap().push(call);
        let answer = answers.iter().find(|(n, _)| *n == name).map_or("null", |(_, a)| a);
        reply.send(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: answer.as_bytes().to_vec(),
        }));
    })));
    heard
}

fn path(relative: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn boot() -> Runner<Probe> {
    let plan = contract::compile_path(&path("tests/fixtures/native/app.contract")).expect("the fixture compiles");
    let mut r = Runner::boot(plan, Probe::default(), Kernel::with_monospace(), Default::default(), "/").expect("the fixture boots");
    r.set_module_target("ios");
    r
}

fn text(r: &Runner<Probe>, id: &str) -> String {
    let key = r.kernel().find_by_test_id(id)[0];
    r.kernel().node_by_key(key).unwrap().props.str(PropId::Text).unwrap().into()
}

fn tap(r: &mut Runner<Probe>, id: &str) {
    let key = r.kernel().find_by_test_id(id)[0];
    let view = r.kernel().node_by_key(key).unwrap().id;
    r.dispatch(view, Event::Press).unwrap();
}

fn module_answer(r: &mut Runner<Probe>) -> Vec<String> {
    let requests = r.take_requests();
    let mut targets = vec![];
    for q in requests {
        assert!(q.request.is_native(), "{} is not a module call", q.target);
        let outcome = match r.native_work(&q.request) {
            Dispatch::Run(Work::Now(substitute)) => substitute(),
            Dispatch::Run(Work::Later(work)) => {
                let (sent, received) = mpsc::channel();
                work(Reply::new(move |outcome| sent.send(outcome).unwrap()));
                received.recv().unwrap()
            }
            _ => panic!("{} reaches no module", q.target),
        };
        r.fulfill(q.ticket, outcome).unwrap();
        targets.push(q.target);
    }
    assert!(!r.journal().any(|line| line.contains(REFUSED)), "{:?}", r.journal().collect::<Vec<_>>());
    targets
}

#[test]
fn the_app_plan_names_every_module_call_rust_makes() {
    let plan = contract::compile_path(&path("../app.contract")).expect("app.contract compiles");
    let named: BTreeSet<String> = plan
        .modules
        .iter()
        .map(|m| format!("{}.{}", plan.str(m.extension), plan.str(m.declared)))
        .collect();
    for call in [
        "passkeys.get",
        "clipboard.readText",
        "clipboard.writeText",
        "purchases.getDetails",
        "purchases.purchasesStatus",
        "purchases.purchase",
        "purchases.restorePurchases",
        "purchases.unfinishedPurchases",
        "purchases.listPurchases",
        "purchases.acknowledge",
        "purchases.consume",
        "push.pushSubscription",
        "push.pushPermissionState",
        "push.subscribePush",
    ] {
        assert!(named.contains(call), "{call} is not in the plan: {named:?}");
    }
}

#[test]
fn purchases_and_push_reads_from_rust_are_admitted_and_answered_by_the_runner_substitute() {
    let mut r = boot();
    assert_eq!(module_answer(&mut r), ["purchases", "push", "details"]);
    assert_eq!(text(&r, "purchases"), "store none");
    assert_eq!(text(&r, "push"), "permission prompt");
    assert!(r.journal().any(|l| l.ends_with("native purchases.purchasesStatus (substituted)")));
    assert!(r.journal().any(|l| l.ends_with("native push.pushPermissionState (substituted)")));
}

#[test]
fn a_purchases_call_with_arguments_reaches_the_platform_with_them_and_its_answer_comes_back() {
    let mut r = boot();
    r.bind_extensions(&["purchases"], &[]);
    let heard = platform(&r, &[("getDetails", "[]")]);
    module_answer(&mut r);
    let heard = heard.lock().unwrap();
    let call = heard
        .iter()
        .find(|c| c["source"] == "getDetails" || c["send"] == "getDetails")
        .expect("the platform hears getDetails");
    assert_eq!(call["extension"], "purchases");
    assert_eq!(call["args"]["itemIds"], serde_json::json!([PRODUCT]));
    assert_eq!(text(&r, "details"), "0 items");
}

#[test]
fn the_purchase_arguments_carry_the_app_account_token() {
    let options = purchases::PurchaseOptions {
        item_id: PRODUCT.into(),
        account_token: Some("2f1c7a9e-0d6b-4c55-9a3e-6f1b2c3d4e5f".into()),
        ..Default::default()
    };
    let request = purchases::purchase(&options).unwrap();
    let call: Json = serde_json::from_slice(&request.body).unwrap();
    assert_eq!((call["extension"].as_str(), call["send"].as_str()), (Some("purchases"), Some("purchase")));
    assert_eq!(call["args"]["itemId"], PRODUCT);
    assert_eq!(call["args"]["accountToken"], "2f1c7a9e-0d6b-4c55-9a3e-6f1b2c3d4e5f");
}

#[test]
fn a_clipboard_read_from_rust_after_a_tap_reaches_the_platform_and_its_answer_comes_back() {
    let mut r = boot();
    r.bind_extensions(&["clipboard"], &[]);
    let heard = platform(&r, &[("readText", r#""https://toss.im/career""#)]);
    module_answer(&mut r);
    assert_eq!(text(&r, "clipboard"), "not asked");
    tap(&mut r, "paste");
    assert_eq!(module_answer(&mut r), ["pasted"]);
    assert_eq!(text(&r, "clipboard"), r#"pasted "https://toss.im/career""#);
    assert!(heard.lock().unwrap().iter().any(|c| c["send"] == "readText"));
}

#[test]
fn a_clipboard_write_from_rust_reaches_the_platform_with_its_text() {
    let mut r = boot();
    r.bind_extensions(&["clipboard"], &[]);
    let heard = platform(&r, &[("writeText", "null")]);
    module_answer(&mut r);
    tap(&mut r, "copy");
    assert_eq!(module_answer(&mut r), ["copied"]);
    assert_eq!(text(&r, "clipboard"), "copied");
    let heard = heard.lock().unwrap();
    let call = heard.iter().find(|c| c["send"] == "writeText").expect("the platform hears writeText");
    assert_eq!(call["args"]["data"], "https://toss.im/career");
}

#[test]
fn the_apple_sign_in_request_reaches_the_sign_in_package_and_its_answer_comes_back() {
    let mut r = boot();
    r.bind_extensions(&["sign-in", "passkeys"], &[]);
    r.native_slot().host_call(Some(Arc::new(|_: &[u8]| {
        Ok(br#"{"available":true,"providers":{"apple":{"active":true,"passive":true,"withPublicKey":true},"google":{"active":false,"passive":false,"withPublicKey":false}}}"#.to_vec())
    })));
    let heard = platform(
        &r,
        &[(
            "identity",
            r#"{"type":"identity","id":"","configURL":"https://appleid.apple.com","isAutoSelected":false,"token":"made-up-token","handle":"h"}"#,
        )],
    );
    module_answer(&mut r);
    tap(&mut r, "apple-button");
    assert_eq!(module_answer(&mut r), ["signed"]);
    assert_eq!(text(&r, "apple"), "signed made-up-token", "{:?}", r.journal().collect::<Vec<_>>());
    let heard = heard.lock().unwrap();
    let call = heard.iter().find(|c| c["send"] == "identity").expect("the platform hears identity");
    assert_eq!(call["extension"], "sign-in");
    let provider = &call["args"]["identity"]["providers"][0];
    assert_eq!(provider["configURL"], "https://appleid.apple.com");
    assert_eq!(provider["params"]["nonce"].as_str().map(str::len), Some(64));
    assert!(call["args"].get("publicKey").is_none(), "{call}");
}

#[test]
fn without_rust_data_packages_the_same_calls_are_refused() {
    let dir = std::env::temp_dir().join(format!("push-bot-native-unlisted-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(path("tests/fixtures/native/app.contract"), dir.join("app.contract")).unwrap();
    std::fs::write(
        dir.join("app.json"),
        r#"{"name":"Unlisted","id":"app.push.bot.unlisted","app":{"id":"app.push.bot.unlisted","name":"Unlisted"}}"#,
    )
    .unwrap();
    let plan = contract::compile_path(&dir.join("app.contract")).expect("the fixture compiles");
    let mut r = Runner::boot(plan, Probe::default(), Kernel::with_monospace(), Default::default(), "/").unwrap();
    for q in r.take_requests() {
        r.native_work(&q.request);
    }
    std::fs::remove_dir_all(&dir).unwrap();
    for call in ["purchases.purchasesStatus", "push.pushPermissionState"] {
        assert!(r.journal().any(|l| l.contains(&format!("{call}: {REFUSED}"))), "{call} was not refused");
    }
}
