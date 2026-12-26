use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::{Outcome, Request, Response, Value};
use serde_json::{json, Value as Json};

use super::settle::tests::{transaction, PAYER};
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{no_store, signed_in, World};
use crate::shapes::{ContractValue, MySettle, ReplyShapes};
use crate::shared::testing::reply;

const SCREENS: [&str; 3] = [
    include_str!("../../../screens/auth/auth.test.contract"),
    include_str!("../../../screens/my/purchase.test.contract"),
    include_str!("../../../screens/chat/chat.test.contract"),
];

const PRO: &str = "push.bot.pro.monthly";
const ULTRA: &str = "push.bot.ultra.monthly";
const PACK: &str = "push.bot.credits.topup";

struct Phone {
    restore: bool,
    item: &'static str,
    plan: &'static str,
    owned: Json,
    unfinished: Json,
    verify: (u16, &'static str),
    billing_plan: &'static str,
}

struct Run {
    answer: MySettle,
    posted: Vec<Json>,
    finished: Vec<String>,
}

fn bought(item: &'static str, plan: &'static str) -> Phone {
    Phone {
        restore: false,
        item,
        plan,
        owned: json!([]),
        unfinished: json!([transaction(item, "new")]),
        verify: (200, ""),
        billing_plan: plan,
    }
}

fn restoring(owned: Json) -> Phone {
    Phone {
        restore: true,
        item: "",
        plan: "FREE",
        owned,
        unfinished: json!([]),
        verify: (200, ""),
        billing_plan: "FREE",
    }
}

fn started(world: &mut World, source: &str, args: &[Value]) -> Value {
    let Some(Ok(Start::Flow(flow))) = super::start(&mut world.app, &mut world.store, source, args) else {
        panic!("{source} is a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    let Some(Reply::Answer(Ok(value))) = world.done.remove(&id) else {
        panic!("{source} answers");
    };
    value
}

fn me_settle(phone: Phone) -> Run {
    let (status, code) = phone.verify;
    let billing_plan = phone.billing_plan;
    let mut world = World::new(&signed_in(), move |request: &Request| {
        Some(if request.url.ends_with("me/profile") {
            reply(200, json!({ "data": { "userId": PAYER } }))
        } else if request.url.ends_with("/billing") {
            reply(
                200,
                json!({ "data": { "plan": billing_plan, "source": "APP_STORE", "sourceBundleId": "app.push.bot" } }),
            )
        } else if status == 200 {
            reply(200, json!({ "data": {} }))
        } else {
            let message = if code == "VALIDATION_ERROR" { "purchase is not valid" } else { code };
            reply(status, json!({ "error": { "code": code, "message": message } }))
        })
    });
    let finished = Rc::new(RefCell::new(Vec::new()));
    let seen = finished.clone();
    let (owned, unfinished) = (phone.owned, phone.unfinished);
    world.native = Box::new(move |request: &Request| {
        let call: Json = serde_json::from_slice(&request.body).unwrap_or_default();
        let body = match call["source"].as_str().or_else(|| call["send"].as_str())? {
            "purchasesStatus" => {
                json!({ "android": null, "apple": null, "available": true, "canMakePayments": true, "store": "app-store", "storefront": null })
            }
            "listPurchases" => owned.clone(),
            "unfinishedPurchases" => unfinished.clone(),
            done @ ("acknowledge" | "consume") => {
                seen.borrow_mut().push(done.to_string());
                Json::Null
            }
            _ => return None,
        };
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    let args = [Value::Bool(phone.restore), Value::str(phone.item), Value::str(phone.plan)];
    let answer = MySettle::from_value(&started(&mut world, "meSettle", &args)).unwrap();
    let posted = world.calls.iter().filter(|c| c.path == "/billing/iap/verify").map(|c| c.body.clone()).collect();
    let finished = finished.borrow().clone();
    Run { answer, posted, finished }
}

fn me_fake_buy() -> Json {
    let mut world = World::new(&signed_in(), |_| None);
    world.native = Box::new(no_store);
    let answered = ReplyShapes::from_value(&started(&mut world, "meFakeBuy", &[Value::str(PRO)])).unwrap();
    json!({ "ok": answered.ok, "error": answered.error })
}

fn given(answer: &MySettle) -> (bool, &str, &str) {
    (answer.ok, answer.error.as_str(), answer.notice.as_str())
}

const OTHER_ACCOUNT: &str = "다른 계정에 연결된 구독이에요. 구독한 Apple 계정으로 로그인해 주세요.";
const CLOSED: &str = "지금은 결제할 수 없어요. 잠시 뒤에 다시 해 주세요.";
const FAILED: &str = "결제하지 못했어요. 잠시 후 다시 시도해 주세요.";
const RESTORED: &str = "구매 항목을 복원했어요.";
const NEXT_RENEWAL: &str = "다음 결제일부터 PRO로 바뀌어요.";

fn a_plan_bought() -> Run {
    me_settle(bought(ULTRA, "FREE"))
}

fn other_account() -> Run {
    me_settle(Phone {
        verify: (409, "CONFLICT"),
        ..bought(PRO, "FREE")
    })
}

fn already_held() -> Run {
    me_settle(Phone {
        verify: (409, "ALREADY_SUBSCRIBED"),
        billing_plan: "PRO",
        ..bought(PRO, "FREE")
    })
}

fn payments_closed() -> Run {
    me_settle(Phone {
        verify: (503, "PAYMENTS_DISABLED"),
        ..bought(ULTRA, "FREE")
    })
}

fn refused() -> Run {
    me_settle(Phone {
        verify: (400, "VALIDATION_ERROR"),
        ..bought(ULTRA, "FREE")
    })
}

fn provider_down() -> Run {
    me_settle(Phone {
        verify: (502, "PROVIDER_ERROR"),
        ..bought(ULTRA, "FREE")
    })
}

fn subscribed_but_not_applied() -> Run {
    me_settle(Phone {
        verify: (409, "ALREADY_SUBSCRIBED"),
        ..bought(ULTRA, "FREE")
    })
}

fn nothing_to_restore() -> Run {
    me_settle(restoring(json!([])))
}

fn restore_refused() -> Run {
    me_settle(Phone {
        verify: (409, "CONFLICT"),
        ..restoring(json!([transaction(PRO, "held")]))
    })
}

fn a_pack_bought() -> Run {
    me_settle(bought(PACK, "PRO"))
}

fn a_downgrade() -> Run {
    me_settle(bought(PRO, "ULTRA"))
}

fn posts_the_token(run: &Run, token: &str) {
    assert_eq!(run.posted.len(), 1);
    assert!(run.posted[0].to_string().contains(&format!("jws-{token}")), "{}", run.posted[0]);
}

#[test]
fn a_new_plan_is_posted_and_acknowledged() {
    let run = a_plan_bought();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished), ((true, "", ""), vec!["acknowledge".to_string()]));
}

#[test]
fn a_new_purchase_refused_as_another_accounts_says_so() {
    let run = other_account();
    posts_the_token(&run, "new");
    assert_eq!(given(&run.answer), (false, OTHER_ACCOUNT, ""));
}

#[test]
fn a_plan_billing_already_holds_is_finished_quietly() {
    let run = already_held();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished), ((true, "", ""), vec!["acknowledge".to_string()]));
}

#[test]
fn payments_closed_at_verify_keep_the_purchase() {
    let run = payments_closed();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished.len()), ((false, CLOSED, ""), 0));
}

#[test]
fn any_other_refusal_of_a_plan_is_the_plain_failure() {
    let run = refused();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished), ((false, FAILED, ""), vec!["acknowledge".to_string()]));
}

#[test]
fn a_provider_failure_keeps_the_purchase() {
    let run = provider_down();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished.len()), ((false, FAILED, ""), 0));
}

#[test]
fn already_subscribed_for_a_plan_billing_does_not_hold_keeps_the_purchase() {
    let run = subscribed_but_not_applied();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished.len()), ((false, FAILED, ""), 0));
}

#[test]
fn a_restore_with_nothing_held_posts_nothing_and_says_restored() {
    let run = nothing_to_restore();
    assert_eq!((given(&run.answer), run.posted.len()), ((true, "", RESTORED), 0));
}

#[test]
fn a_restore_of_another_accounts_subscription_says_so() {
    let run = restore_refused();
    posts_the_token(&run, "held");
    assert_eq!(
        (given(&run.answer), run.finished),
        ((false, OTHER_ACCOUNT, ""), vec!["acknowledge".to_string()])
    );
}

#[test]
fn a_credit_pack_is_posted_and_consumed() {
    let run = a_pack_bought();
    posts_the_token(&run, "new");
    assert_eq!((given(&run.answer), run.finished), ((true, "", ""), vec!["consume".to_string()]));
}

#[test]
fn pro_bought_under_ultra_starts_at_the_next_renewal() {
    let run = a_downgrade();
    posts_the_token(&run, "new");
    assert_eq!(given(&run.answer), (true, "", NEXT_RENEWAL));
}

#[test]
fn every_written_purchase_answer_in_the_screen_tests_is_one_the_sources_give() {
    let settled: Vec<Json> = [
        a_plan_bought,
        other_account,
        already_held,
        payments_closed,
        refused,
        nothing_to_restore,
        restore_refused,
        a_pack_bought,
        a_downgrade,
        provider_down,
        subscribed_but_not_applied,
    ]
    .iter()
    .map(|case| {
        let answer = case().answer;
        json!({ "ok": answer.ok, "error": answer.error, "notice": answer.notice })
    })
    .collect();
    let given = [("meSettle", settled), ("meFakeBuy", vec![me_fake_buy()])];
    for (source, answers) in given {
        let head = format!("  answer source {source} with ");
        let written: Vec<Json> = SCREENS
            .iter()
            .flat_map(|screen| screen.lines())
            .filter_map(|line| line.strip_prefix(&head))
            .map(|text| serde_json::from_str(text).unwrap())
            .collect();
        assert!(!written.is_empty(), "{source} is written nowhere");
        for value in written {
            assert!(answers.contains(&value), "{source} never answers {value}");
        }
    }
}
