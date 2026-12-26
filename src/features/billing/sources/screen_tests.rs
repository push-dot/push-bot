use exact_runner::{Outcome, Request, Response, Value};
use serde_json::{json, Value as Json};

use super::settle::tests::{transaction, PAYER};
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World};
use crate::shapes::{ContractValue, MySettle, ReplyShapes};
use crate::shared::testing::reply;

const SCREEN: &str = include_str!("../../../screens/my/purchase.test.contract");

fn written(test: &str, source: &str) -> Json {
    let block = SCREEN.split("\ntest \"").find(|b| b.starts_with(test)).expect("the screen test");
    let head = format!("  answer source {source} with ");
    let line = block.lines().find_map(|l| l.strip_prefix(&head)).expect("its written answer");
    serde_json::from_str(line).unwrap()
}

fn given(settled: &MySettle) -> Json {
    json!({ "ok": settled.ok, "error": settled.error, "notice": settled.notice })
}

fn store_holding(item: &str, refusal: (u16, &'static str)) -> World {
    let mut world = World::new(&signed_in(), move |request: &Request| {
        Some(if request.url.ends_with("me/profile") {
            reply(200, json!({ "data": { "userId": PAYER } }))
        } else {
            reply(refusal.0, json!({ "error": { "code": refusal.1, "message": refusal.1 } }))
        })
    });
    let held = json!([transaction(item, "new")]);
    world.native = Box::new(move |request: &Request| {
        let call: Json = serde_json::from_slice(&request.body).unwrap_or_default();
        let body = match call["source"].as_str().or_else(|| call["send"].as_str())? {
            "purchasesStatus" => {
                json!({ "android": null, "apple": null, "available": true, "canMakePayments": true, "store": "app-store", "storefront": null })
            }
            "unfinishedPurchases" => held.clone(),
            "acknowledge" => Json::Null,
            _ => return None,
        };
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    world
}

fn me_settle(world: &mut World, item: &str, plan: &str) -> MySettle {
    let args = [Value::Bool(false), Value::str(item), Value::str(plan)];
    let Some(Ok(Start::Flow(flow))) = super::start(&mut world.app, &mut world.store, "meSettle", &args) else {
        panic!("meSettle is a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    let Some(Reply::Answer(Ok(value))) = world.done.remove(&id) else {
        panic!("meSettle answers");
    };
    MySettle::from_value(&value).unwrap()
}

#[test]
fn a_new_purchase_refused_as_another_accounts_answers_what_the_screen_test_writes() {
    let mut world = store_holding("push.bot.pro.monthly", (409, "CONFLICT"));
    let settled = me_settle(&mut world, "push.bot.pro.monthly", "FREE");
    let posted: Vec<&Json> = world.calls.iter().filter(|c| c.path == "/billing/iap/verify").map(|c| &c.body).collect();
    assert_eq!(posted.len(), 1);
    assert!(posted[0].to_string().contains("jws-new"), "{}", posted[0]);
    assert_eq!(settled.error, "다른 계정에 연결된 구독이에요. 구독한 Apple 계정으로 로그인해 주세요.");
    assert_eq!(given(&settled), written("a purchase tied to another account", "meSettle"));
}

#[test]
fn without_a_store_the_buy_the_screen_tests_write_is_what_the_source_answers() {
    let mut world = World::new(&signed_in(), |_| None);
    world.native = Box::new(crate::app::world::no_store);
    let args = [Value::str("push.bot.pro.monthly")];
    let Some(Ok(Start::Flow(flow))) = super::start(&mut world.app, &mut world.store, "meFakeBuy", &args) else {
        panic!("meFakeBuy is a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    let Some(Reply::Answer(Ok(value))) = world.done.remove(&id) else {
        panic!("meFakeBuy answers");
    };
    let answered = ReplyShapes::from_value(&value).unwrap();
    assert_eq!(
        json!({ "ok": answered.ok, "error": answered.error }),
        written("a purchase tied to another account", "meFakeBuy")
    );
}
