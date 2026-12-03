use std::collections::BTreeSet;
use std::path::Path;

use exact_kernel::{Kernel, PropId};
use exact_runner::{Answer, DataError, DataSource, Dispatch, Event, Outcome, Response, Runner, Store, Value, Work};
use push_bot_data::infra::native::{clipboard, purchases, push};

const REFUSED: &str = "not a module this app's plan names";

#[derive(Default)]
struct Probe {
    pasted: Option<String>,
}

fn probe(text: &str) -> Value {
    Value::record(vec![Value::str(text)])
}

impl DataSource for Probe {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }

    fn grants(&self) -> &str {
        "clipboard.read"
    }

    fn answer(&mut self, _: &mut Store, source: &str, _: &[Value]) -> Result<Answer, DataError> {
        Ok(match source {
            "purchasesProbe" => Answer::Later(purchases::purchases_status()),
            "pushProbe" => Answer::Later(push::push_permission_state()),
            "clipboardProbe" => Answer::Now(probe(self.pasted.as_deref().unwrap_or("not asked"))),
            "clipboardRead" => Answer::Later(clipboard::read_text()),
            _ => return Err(DataError::UnknownSource(source.into())),
        })
    }

    fn parse(&mut self, _: &mut Store, source: &str, _: &[Value], outcome: Outcome) -> Result<Answer, DataError> {
        let text = match source {
            "purchasesProbe" => purchases::purchases_status_reply(&outcome).map(|s| format!("store {}", s.store)),
            "pushProbe" => push::push_permission_state_reply(&outcome).map(|s| format!("permission {}", s.state)),
            "clipboardRead" => clipboard::read_text_reply(&outcome).map(|t| format!("pasted {t:?}")),
            _ => return Err(DataError::UnknownSource(source.into())),
        };
        let text = text.unwrap_or_else(|e| format!("error {}", e.code));
        if source == "clipboardRead" {
            self.pasted = Some(text.clone());
        }
        Ok(Answer::Now(probe(&text)))
    }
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

fn module_answer(r: &mut Runner<Probe>, platform: &str) -> Vec<String> {
    let requests = r.take_requests();
    let mut targets = vec![];
    for q in requests {
        assert!(q.request.is_native(), "{} is not a module call", q.target);
        let outcome = match r.native_work(&q.request) {
            Dispatch::Run(Work::Now(substitute)) => substitute(),
            Dispatch::Run(Work::Later(_)) => Outcome::Response(Response {
                status: 200,
                headers: vec![],
                body: platform.as_bytes().to_vec(),
            }),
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
        "clipboard.readText",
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
fn purchases_and_push_calls_from_rust_are_admitted_and_answered() {
    let mut r = boot();
    assert_eq!(module_answer(&mut r, ""), ["purchases", "push"]);
    assert_eq!(text(&r, "purchases"), "store none");
    assert_eq!(text(&r, "push"), "permission prompt");
    assert!(r.journal().any(|l| l.ends_with("native purchases.purchasesStatus (substituted)")));
    assert!(r.journal().any(|l| l.ends_with("native push.pushPermissionState (substituted)")));
}

#[test]
fn a_clipboard_read_from_rust_after_a_tap_is_admitted_and_answered() {
    let mut r = boot();
    r.bind_extensions(&["clipboard"], &[]);
    module_answer(&mut r, "");
    assert_eq!(text(&r, "clipboard"), "not asked");
    tap(&mut r, "paste");
    assert_eq!(module_answer(&mut r, r#""https://toss.im/career""#), ["pasted"]);
    assert_eq!(text(&r, "clipboard"), r#"pasted "https://toss.im/career""#);
    assert!(!r.journal().any(|l| l.contains("clipboard.readText (substituted)")));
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
