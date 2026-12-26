use std::cell::{Cell, RefCell};
use std::rc::Rc;

use exact_runner::{Outcome, Request, Response, Store, Value};
use serde_json::{json, Value as Json};

use super::settle::tests::{transaction, PAYER};
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{no_store, signed_in, Lane, World};
use crate::shared::infra::secret::Sessions;
use crate::shared::testing::{header, reply};

const NEXT: &str = "9b0d4e21-7c3a-4f18-8a52-1d2e3f4a5b6c";
const PRO: &str = "push.bot.pro.monthly";
const PACK: &str = "push.bot.credits.topup";

type Answer = Rc<Cell<Option<(u16, &'static str)>>>;

struct Phone {
    world: World,
    old: Answer,
    new: Answer,
    finished: Rc<RefCell<Vec<String>>>,
    recovery: u64,
}

fn bought_without_a_name(item: &str, token: &str) -> Json {
    let mut purchase = transaction(item, token);
    purchase["apple"]["appAccountToken"] = Json::Null;
    purchase
}

fn named() -> Json {
    json!([transaction(PRO, "plan"), transaction(PACK, "pack")])
}

fn unnamed() -> Json {
    json!([bought_without_a_name(PRO, "plan"), bought_without_a_name(PACK, "pack")])
}

fn error(status: u16, code: &str) -> Outcome {
    reply(status, json!({ "error": { "code": code, "message": code } }))
}

fn a_recovery_with_its_verify_out(unfinished: Json) -> Phone {
    let (old, new): (Answer, Answer) = (Rc::default(), Rc::default());
    let (first, second) = (old.clone(), new.clone());
    let mut world = World::new(&signed_in(), move |request: &Request| {
        let token = header(request, "Authorization");
        Some(if request.url.ends_with("billing/iap/verify") {
            match (if token == Some("Bearer b") { &second } else { &first }).get()? {
                (200, _) => reply(200, json!({ "data": {} })),
                (status, code) => error(status, code),
            }
        } else if request.url.ends_with("me/profile") {
            match token {
                Some("Bearer b") => reply(200, json!({ "data": { "userId": NEXT } })),
                Some(_) => reply(200, json!({ "data": { "userId": PAYER } })),
                None => error(401, "UNAUTHORIZED"),
            }
        } else if request.url.ends_with("/billing") {
            reply(
                200,
                json!({ "data": { "plan": "PRO", "source": "APP_STORE", "sourceBundleId": "app.push.bot" } }),
            )
        } else if request.url.ends_with("auth/phone/verify") {
            reply(
                200,
                json!({ "data": { "accessToken": "b", "refreshToken": "rb", "expiresIn": 900, "user": { "id": NEXT } } }),
            )
        } else {
            reply(200, json!({ "data": {} }))
        })
    });
    world.lane = Lane::Ordered;
    let finished: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = finished.clone();
    world.native = Box::new(move |request: &Request| {
        let call: Json = serde_json::from_slice(&request.body).unwrap_or_default();
        let body = match call["source"].as_str().or_else(|| call["send"].as_str())? {
            "purchasesStatus" => {
                json!({ "android": null, "apple": null, "available": true, "canMakePayments": true, "store": "app-store", "storefront": null })
            }
            "unfinishedPurchases" => unfinished.clone(),
            done @ ("acknowledge" | "consume") => {
                seen.borrow_mut().push(done.to_string());
                Json::Null
            }
            _ => return no_store(request),
        };
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    let recovery = spawn(&mut world, "meRecover");
    assert_eq!(verifies(&world), ["Bearer a jws-plan"]);
    Phone {
        world,
        old,
        new,
        finished,
        recovery,
    }
}

fn verifies(world: &World) -> Vec<String> {
    world
        .calls
        .iter()
        .filter(|c| c.path == "/billing/iap/verify")
        .map(|c| {
            let token = c.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("authorization")).map_or("", |(_, v)| v);
            let body = c.body.to_string();
            let jws = if body.contains("jws-pack") { "jws-pack" } else { "jws-plan" };
            format!("{token} {jws}")
        })
        .collect()
}

fn billing_reads(world: &World) -> usize {
    world.calls.iter().filter(|c| c.path == "/billing").count()
}

fn token_of(store: &Store) -> Option<String> {
    Sessions::load(store).map(|s| s.access_token)
}

fn spawn(world: &mut World, source: &str) -> u64 {
    let Some(Ok(Start::Flow(flow))) = super::start(&mut world.app, &mut world.store, source, &[]) else {
        panic!("{source} is a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    id
}

fn answered(world: &mut World, id: u64) -> Reply {
    let Some(reply) = world.done.remove(&id) else {
        panic!("it answers while the verify is out: {:?}", world.paths());
    };
    reply
}

fn auth(world: &mut World, source: &str, args: &[Value]) {
    let Some(Ok(Start::Flow(flow))) = crate::features::auth::start(&mut world.app, &mut world.store, source, args) else {
        panic!("{source} is a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    answered(world, id);
}

fn sign_out(world: &mut World) {
    auth(world, "signOut", &[]);
}

fn sign_in_again(world: &mut World) {
    sign_out(world);
    auth(world, "verifyCode", &[Value::str("01012345678"), Value::str("123456")]);
}

#[test]
fn signing_out_and_in_again_finishes_while_the_recoverys_verify_is_out() {
    let mut phone = a_recovery_with_its_verify_out(named());
    sign_in_again(&mut phone.world);
    assert_eq!(token_of(&phone.world.store).as_deref(), Some("b"));
    assert!(!phone.world.done.contains_key(&phone.recovery));
}

#[test]
fn a_read_asked_after_the_recovery_started_answers_while_its_verify_is_out() {
    let mut phone = a_recovery_with_its_verify_out(named());
    let read = spawn(&mut phone.world, "meAccount");
    answered(&mut phone.world, read);
    assert!(!phone.world.done.contains_key(&phone.recovery));
}

#[test]
fn the_next_accounts_recovery_and_plan_page_answer_while_the_old_verify_is_out() {
    let mut phone = a_recovery_with_its_verify_out(named());
    sign_in_again(&mut phone.world);
    for source in ["meRecover", "meBilling", "mePlans"] {
        let id = spawn(&mut phone.world, source);
        answered(&mut phone.world, id);
    }
    assert!(!phone.world.done.contains_key(&phone.recovery));
}

#[test]
fn a_verify_accepted_after_sign_out_finishes_that_purchase_and_nothing_else() {
    let mut phone = a_recovery_with_its_verify_out(unnamed());
    sign_out(&mut phone.world);
    phone.old.set(Some((200, "")));
    phone.world.settle();
    assert_eq!(token_of(&phone.world.store), None);
    assert_eq!(verifies(&phone.world), ["Bearer a jws-plan"]);
    assert_eq!(*phone.finished.borrow(), ["acknowledge"]);
    assert!(phone.world.done.contains_key(&phone.recovery));
}

#[test]
fn the_old_run_never_posts_the_second_purchase_with_the_next_accounts_session() {
    let mut phone = a_recovery_with_its_verify_out(unnamed());
    sign_in_again(&mut phone.world);
    phone.old.set(Some((200, "")));
    phone.world.settle();
    assert_eq!(verifies(&phone.world), ["Bearer a jws-plan"]);
    assert_eq!(*phone.finished.borrow(), ["acknowledge"]);
}

#[test]
fn a_verify_refused_after_another_sign_in_is_not_sent_again_with_the_new_token() {
    let mut phone = a_recovery_with_its_verify_out(named());
    sign_in_again(&mut phone.world);
    phone.old.set(Some((401, "UNAUTHORIZED")));
    phone.world.settle();
    assert_eq!(verifies(&phone.world), ["Bearer a jws-plan"]);
    assert_eq!(token_of(&phone.world.store).as_deref(), Some("b"));
    assert!(!phone.world.paths().iter().any(|p| p.ends_with("/auth/refresh")));
}

fn already_subscribed_after(change: fn(&mut World)) {
    let mut phone = a_recovery_with_its_verify_out(named());
    change(&mut phone.world);
    let before = billing_reads(&phone.world);
    phone.old.set(Some((409, "ALREADY_SUBSCRIBED")));
    phone.world.settle();
    assert_eq!(billing_reads(&phone.world), before);
    assert_eq!(phone.finished.borrow().len(), 0);
    assert!(phone.world.done.contains_key(&phone.recovery));
}

#[test]
fn already_subscribed_after_another_sign_in_reads_no_billing_and_finishes_nothing() {
    already_subscribed_after(sign_in_again);
}

#[test]
fn already_subscribed_after_sign_out_reads_no_billing_and_finishes_nothing() {
    already_subscribed_after(sign_out);
}

#[test]
fn the_old_run_ending_leaves_the_next_accounts_run_the_one_others_join() {
    let mut phone = a_recovery_with_its_verify_out(unnamed());
    sign_in_again(&mut phone.world);
    let next = spawn(&mut phone.world, "meRecover");
    phone.old.set(Some((200, "")));
    phone.world.settle();
    let page = spawn(&mut phone.world, "meBilling");
    assert_eq!(verifies(&phone.world), ["Bearer a jws-plan", "Bearer b jws-plan"]);
    assert!(!phone.world.done.contains_key(&next) && !phone.world.done.contains_key(&page));
    phone.new.set(Some((200, "")));
    phone.world.settle();
    assert!(phone.world.done.contains_key(&next) && phone.world.done.contains_key(&page));
}

fn the_next_accounts_verify_of_a_nameless_purchase_is(status: u16, code: &'static str) -> Vec<String> {
    let mut phone = a_recovery_with_its_verify_out(json!([bought_without_a_name(PRO, "plan")]));
    sign_in_again(&mut phone.world);
    phone.new.set(Some((status, code)));
    let next = spawn(&mut phone.world, "meRecover");
    answered(&mut phone.world, next);
    assert_eq!(verifies(&phone.world), ["Bearer a jws-plan", "Bearer b jws-plan"]);
    let finished = phone.finished.borrow().clone();
    finished
}

#[test]
fn a_nameless_purchase_the_server_does_not_settle_for_the_next_account_is_kept() {
    assert!(the_next_accounts_verify_of_a_nameless_purchase_is(502, "PROVIDER_ERROR").is_empty());
}

#[test]
fn a_nameless_purchase_the_server_holds_for_its_first_owner_is_finished() {
    assert_eq!(the_next_accounts_verify_of_a_nameless_purchase_is(409, "CONFLICT"), ["acknowledge"]);
}
