use exact_runner::{Outcome, Store};

use super::super::api::{fetched, get_billing_now, get_profile_now, post_verify};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::billing::billing;
use crate::features::billing::{is_consumable, reflects, refusal_of, verify_failure_text_in, Refusal, StoreItem};
use crate::features::my::user_id;
use crate::shared::api::errors::{network_failure, ApiFailure};
use crate::shared::infra::language::app_text;
use crate::shared::infra::native::purchases;

#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    pub ok: bool,
    pub error: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Again {
    Queue,
    Restore,
}

#[derive(Debug, Default)]
pub struct Purchases {
    running: Option<(u64, u64)>,
    again: Option<Again>,
    last: Option<(u64, Result<Settled, String>)>,
    next: u64,
    fake: FakeStore,
    recovered: Option<u64>,
}

#[derive(Debug, Default)]
struct FakeStore {
    n: u64,
    queue: Vec<StoreItem>,
    owned: Vec<StoreItem>,
}

impl FakeStore {
    fn buy(&mut self, item_id: &str) {
        self.n += 1;
        self.queue.push(StoreItem {
            item_id: item_id.into(),
            purchase_token: format!("fake-{}", self.n),
            purchased: true,
            jws: Some(format!("fake.{item_id}.{}", self.n)),
            account: None,
        });
    }

    fn finish(&mut self, item: &StoreItem) {
        self.queue.retain(|q| q.purchase_token != item.purchase_token);
        if !is_consumable(&item.item_id) {
            match self.owned.iter_mut().find(|o| o.item_id == item.item_id) {
                Some(owned) => *owned = item.clone(),
                None => self.owned.push(item.clone()),
            }
        }
    }
}

impl Purchases {
    pub fn finished(&self, run: u64) -> bool {
        !matches!(self.running, Some((r, _)) if r == run)
    }

    pub fn buy_fake(&mut self, item_id: &str) {
        self.fake.buy(item_id);
    }

    pub fn recover_now(&mut self, sign_in: u64) -> bool {
        if self.recovered == Some(sign_in) {
            return false;
        }
        self.recovered = Some(sign_in);
        true
    }

    pub fn recovery_failed(&mut self) {
        self.recovered = None;
    }
}

fn item_of(p: purchases::PurchaseDetails) -> StoreItem {
    let apple = p.apple.as_ref();
    StoreItem {
        item_id: p.item_id.clone(),
        purchase_token: p.purchase_token.clone(),
        purchased: p.purchase_state == "purchased",
        jws: apple.and_then(|a| a.jws_representation.clone()),
        account: apple.and_then(|a| a.app_account_token.as_ref()).map(|t| t.to_lowercase()),
    }
}

fn by_token(items: Vec<StoreItem>) -> Vec<StoreItem> {
    let mut kept: Vec<StoreItem> = vec![];
    for item in items {
        match kept.iter_mut().find(|k| k.purchase_token == item.purchase_token) {
            Some(k) => *k = item,
            None => kept.push(item),
        }
    }
    kept
}

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Start,
    Awaiting(u64),
    Status,
    Owned,
    Unfinished(Vec<StoreItem>),
    Account(usize),
    Verify(usize),
    Applied(usize),
    Finish(usize, bool),
}

pub struct Settle {
    restore: bool,
    step: Step,
    run: u64,
    sign_in: u64,
    fake: bool,
    restoring: bool,
    items: Vec<StoreItem>,
    settled: Vec<String>,
    dropped: Vec<String>,
    mine: Option<String>,
    error: String,
    error_pending: Option<ApiFailure>,
}

impl Settle {
    pub fn new(restore: bool) -> Settle {
        Settle {
            restore,
            step: Step::Start,
            run: 0,
            sign_in: 0,
            fake: false,
            restoring: restore,
            items: vec![],
            settled: vec![],
            dropped: vec![],
            mine: None,
            error: String::new(),
            error_pending: None,
        }
    }

    fn fail(&mut self, text: &str) {
        if self.error.is_empty() {
            self.error = text.into();
        }
    }

    fn done(&mut self, app: &mut App, result: Result<Settled, String>) -> Next {
        let purchases = &mut app.billing.purchases;
        if result.is_err() {
            purchases.again = None;
        }
        purchases.running = None;
        purchases.last = Some((self.run, result.clone()));
        Next::Done(Reply::Settled(result))
    }

    fn superseded(&self, app: &App) -> bool {
        self.sign_in != app.auth.sessions.sign_in()
    }

    fn leave(&mut self, app: &mut App) -> Next {
        let result = Ok(Settled {
            ok: false,
            error: String::new(),
        });
        if matches!(app.billing.purchases.running, Some((run, _)) if run == self.run) {
            return self.done(app, result);
        }
        Next::Done(Reply::Settled(result))
    }

    fn outlived(&mut self, app: &mut App, step: Step, got: Got) -> Next {
        match step {
            Step::Verify(at) if fetched(got).is_ok() => self.finish(app, at, true),
            Step::Awaiting(_) => Next::Done(Reply::Settled(Ok(Settled {
                ok: false,
                error: String::new(),
            }))),
            _ => self.leave(app),
        }
    }

    fn read(&mut self, app: &mut App) -> Next {
        if self.fake {
            let fake = &app.billing.purchases.fake;
            let owned = if self.restoring { fake.owned.clone() } else { vec![] };
            self.items = by_token(owned.into_iter().chain(fake.queue.clone()).collect());
            return self.next_item(app, 0);
        }
        if self.restoring {
            self.step = Step::Owned;
            return Next::Need(Need::Native(purchases::list_purchases()));
        }
        self.step = Step::Unfinished(vec![]);
        Next::Need(Need::Native(purchases::unfinished_purchases()))
    }

    fn next_item(&mut self, app: &mut App, from: usize) -> Next {
        if self.superseded(app) {
            return self.leave(app);
        }
        for at in from..self.items.len() {
            let item = &self.items[at];
            if !item.purchased || self.settled.contains(&item.purchase_token) || self.dropped.contains(&item.purchase_token) {
                continue;
            }
            if item.account.is_some() {
                self.step = Step::Account(at);
                return get_profile_now();
            }
            return self.verify(app, at);
        }
        match app.billing.purchases.again.take() {
            None => {
                let result = Settled {
                    ok: self.error.is_empty(),
                    error: self.error.clone(),
                };
                self.done(app, Ok(result))
            }
            Some(again) => {
                self.restoring = again == Again::Restore;
                self.read(app)
            }
        }
    }

    fn other_account(&self, at: usize) -> bool {
        self.items[at].account.is_some() && self.items[at].account != self.mine
    }

    fn verify(&mut self, app: &mut App, at: usize) -> Next {
        let item = &self.items[at];
        let Some(jws) = item.jws.clone() else {
            self.fail(&app_text(app, "billing.failed", &[]));
            return self.next_item(app, at + 1);
        };
        self.step = Step::Verify(at);
        post_verify(&item.item_id, &jws)
    }

    fn finish(&mut self, app: &mut App, at: usize, settles: bool) -> Next {
        let item = self.items[at].clone();
        if self.fake {
            app.billing.purchases.fake.finish(&item);
            return self.finished(app, at, settles, true);
        }
        self.step = Step::Finish(at, settles);
        let request = if is_consumable(&item.item_id) {
            purchases::consume(&purchases::ConsumeOptions {
                purchase_token: item.purchase_token,
            })
        } else {
            purchases::acknowledge(&purchases::AcknowledgeOptions {
                purchase_token: item.purchase_token,
            })
        };
        match request {
            Ok(request) => Next::Need(Need::Native(request)),
            Err(_) => self.finished(app, at, settles, false),
        }
    }

    fn finished(&mut self, app: &mut App, at: usize, settles: bool, ok: bool) -> Next {
        let token = self.items[at].purchase_token.clone();
        match (settles, ok) {
            (true, true) => self.settled.push(token),
            (true, false) => self.fail(&verify_failure_text_in(&app.language, None)),
            _ => {}
        }
        self.next_item(app, at + 1)
    }

    fn refused(&mut self, app: &mut App, at: usize, failure: &ApiFailure, refusal: Refusal) -> Next {
        self.fail(&verify_failure_text_in(&app.language, Some(failure)));
        if refusal != Refusal::Final {
            return self.next_item(app, at + 1);
        }
        self.dropped.push(self.items[at].purchase_token.clone());
        self.finish(app, at, false)
    }
}

fn native(got: Got) -> Outcome {
    match got {
        Got::Native(outcome) => outcome,
        _ => Outcome::Failed {
            kind: exact_runner::FailureKind::Refused,
            message: "not a module reply".into(),
        },
    }
}

impl Flow for Settle {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let step = std::mem::replace(&mut self.step, Step::Start);
        if step != Step::Start && self.superseded(app) {
            return self.outlived(app, step, got);
        }
        match step {
            Step::Start => {
                self.sign_in = app.auth.sessions.sign_in();
                let purchases = &mut app.billing.purchases;
                if let Some((run, _)) = purchases.running.filter(|(_, owner)| *owner == self.sign_in) {
                    if purchases.again != Some(Again::Restore) {
                        purchases.again = Some(if self.restore { Again::Restore } else { Again::Queue });
                    }
                    self.step = Step::Awaiting(run);
                    return Next::Need(Need::Await(run));
                }
                self.run = purchases.next;
                purchases.next += 1;
                purchases.running = Some((self.run, self.sign_in));
                purchases.again = None;
                self.step = Step::Status;
                Next::Need(Need::Native(purchases::purchases_status().independent_http(1 << 20)))
            }
            Step::Awaiting(run) => {
                let failed = app_text(app, "billing.failed", &[]);
                let result = app
                    .billing
                    .purchases
                    .last
                    .as_ref()
                    .filter(|(r, _)| *r == run)
                    .map(|(_, r)| r.clone())
                    .unwrap_or(Err(failed));
                Next::Done(Reply::Settled(result))
            }
            Step::Status => match purchases::purchases_status_reply(&native(got)) {
                Ok(status) => {
                    self.fake = status.store == "none";
                    self.read(app)
                }
                Err(e) => self.done(app, Err(e.message)),
            },
            Step::Owned => match purchases::list_purchases_reply(&native(got)) {
                Ok(owned) => {
                    self.step = Step::Unfinished(owned.into_iter().map(item_of).collect());
                    Next::Need(Need::Native(purchases::unfinished_purchases()))
                }
                Err(e) => self.done(app, Err(e.message)),
            },
            Step::Unfinished(owned) => match purchases::unfinished_purchases_reply(&native(got)) {
                Ok(unfinished) => {
                    self.items = by_token(owned.into_iter().chain(unfinished.into_iter().map(item_of)).collect());
                    self.next_item(app, 0)
                }
                Err(e) => self.done(app, Err(e.message)),
            },
            Step::Account(at) => {
                self.mine = fetched(got).ok().flatten().map(|p| user_id(&p).to_lowercase());
                if self.mine.is_none() {
                    self.fail(&app_text(app, "billing.failed", &[]));
                    return self.next_item(app, at + 1);
                }
                if self.other_account(at) && (!self.restoring || is_consumable(&self.items[at].item_id)) {
                    if self.restoring {
                        self.fail(&app_text(app, "billing.purchaseOtherAccount", &[]));
                    }
                    return self.next_item(app, at + 1);
                }
                self.verify(app, at)
            }
            Step::Verify(at) => match fetched(got) {
                Ok(_) => self.finish(app, at, true),
                Err(failure) => {
                    let refusal = if self.other_account(at) {
                        Refusal::Retry
                    } else {
                        refusal_of(Some(&failure), &self.items[at].item_id)
                    };
                    if refusal == Refusal::Subscribed {
                        self.step = Step::Applied(at);
                        self.error_pending = Some(failure);
                        return get_billing_now();
                    }
                    self.refused(app, at, &failure, refusal)
                }
            },
            Step::Applied(at) => {
                let failure = self.error_pending.take().unwrap_or_else(|| network_failure(""));
                let applied = fetched(got).ok().flatten().is_some_and(|b| reflects(&billing(&b), &self.items[at].item_id));
                if applied {
                    return self.finish(app, at, true);
                }
                self.refused(app, at, &failure, Refusal::Subscribed)
            }
            Step::Finish(at, settles) => {
                let outcome = native(got);
                let item = &self.items[at];
                let ok = if is_consumable(&item.item_id) {
                    purchases::consume_reply(&outcome).is_ok()
                } else {
                    purchases::acknowledge_reply(&outcome).is_ok()
                };
                self.finished(app, at, settles, ok)
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use exact_runner::{Outcome, Request, Response};
    use serde_json::{json, Value};

    use super::{FakeStore, Settle, Settled};
    use crate::app::flow::Reply;
    use crate::app::world::{signed_in, World};
    use crate::shared::testing::reply;
    use crate::shared::utils::catalog::catalog_text;

    pub(crate) const PAYER: &str = "00000000-0000-4000-8000-000000000001";
    const OTHER: &str = "9b0d4e21-7c3a-4f18-8a52-1d2e3f4a5b6c";

    pub(crate) fn transaction(item: &str, token: &str) -> Value {
        json!({
            "acknowledged": false, "android": null, "expirationTime": null, "itemId": item,
            "purchaseState": "purchased", "purchaseTime": 1, "purchaseToken": token, "quantity": 1, "willAutoRenew": null,
            "apple": {
                "appAccountToken": PAYER, "environment": "xcode", "isUpgraded": false, "jwsRepresentation": format!("jws-{token}"),
                "originalID": token, "ownershipType": "purchased", "revocationDate": null
            }
        })
    }

    struct Run {
        result: Settled,
        verified: usize,
        finished: Vec<String>,
    }

    fn settle(restore: bool, signed_in_as: &'static str, refusal: Option<&'static str>) -> Run {
        let both = json!([transaction("push.bot.pro.monthly", "plan"), transaction("push.bot.credits.topup", "pack")]);
        settle_of(both, restore, signed_in_as, refusal)
    }

    fn settle_of(transactions: Value, restore: bool, signed_in_as: &'static str, refusal: Option<&'static str>) -> Run {
        let finished = Rc::new(RefCell::new(Vec::new()));
        let seen = finished.clone();
        let mut world = World::new(&signed_in(), move |request: &Request| {
            Some(match refusal {
                _ if request.url.ends_with("me/profile") => reply(200, json!({ "data": { "userId": signed_in_as } })),
                Some(code) => reply(409, json!({ "error": { "code": code, "message": code } })),
                None => reply(200, json!({ "data": {} })),
            })
        });
        world.native = Box::new(move |request: &Request| {
            let call: Value = serde_json::from_slice(&request.body).unwrap_or_default();
            let body = match call["source"].as_str().or_else(|| call["send"].as_str())? {
                "purchasesStatus" => {
                    json!({ "android": null, "apple": null, "available": true, "canMakePayments": true, "store": "app-store", "storefront": null })
                }
                "listPurchases" | "unfinishedPurchases" => transactions.clone(),
                source @ ("acknowledge" | "consume") => {
                    seen.borrow_mut().push(source.to_string());
                    Value::Null
                }
                _ => return None,
            };
            Some(Outcome::Response(Response {
                status: 200,
                headers: vec![],
                body: body.to_string().into_bytes(),
            }))
        });
        let result = match world.run(Settle::new(restore)) {
            Reply::Settled(Ok(result)) => result,
            Reply::Settled(Err(e)) => panic!("{e}"),
            _ => panic!("not settled"),
        };
        let verified = world.paths().iter().filter(|p| p.ends_with("billing/iap/verify")).count();
        let finished = finished.borrow().clone();
        Run { result, verified, finished }
    }

    #[test]
    fn a_transaction_as_the_apple_module_builds_it_is_verified_and_finished() {
        let renewing = json!({
            "itemId": "push.bot.pro.monthly", "purchaseToken": "2000000000000001", "purchaseState": "purchased",
            "purchaseTime": 1766700000000.0_f64, "acknowledged": false, "willAutoRenew": true, "quantity": 1,
            "expirationTime": 1769378400000.0_f64, "android": null,
            "apple": {
                "jwsRepresentation": "jws", "originalID": "2000000000000001", "ownershipType": "purchased",
                "environment": "sandbox", "revocationDate": null, "isUpgraded": false, "appAccountToken": OTHER.to_uppercase()
            }
        });
        let run = settle_of(json!([renewing]), false, OTHER, None);
        assert!(run.result.ok, "{}", run.result.error);
        assert_eq!((run.verified, run.finished), (1, vec!["acknowledge".to_string()]));
    }

    #[test]
    fn the_automatic_check_never_sends_another_accounts_transaction() {
        let run = settle(false, OTHER, Some("CONFLICT"));
        assert!(run.result.ok);
        assert_eq!(run.verified, 0);
        assert!(run.finished.is_empty());
    }

    #[test]
    fn a_restore_sends_another_accounts_subscription_and_no_refusal_finishes_it() {
        for code in ["CONFLICT", "ALREADY_SUBSCRIBED", "PURCHASE_OTHER_ACCOUNT"] {
            let run = settle(true, OTHER, Some(code));
            assert!(!run.result.ok, "{code}");
            assert_eq!(run.verified, 1, "{code}");
            assert!(run.finished.is_empty(), "{code}");
        }
    }

    #[test]
    fn a_restore_finishes_another_accounts_subscription_only_when_it_is_accepted() {
        let run = settle(true, OTHER, None);
        assert_eq!(run.verified, 1);
        assert_eq!(run.finished, ["acknowledge"]);
        assert_eq!(run.result.error, catalog_text("ko", "billing.purchaseOtherAccount", &[]));
    }

    #[test]
    fn a_purchase_refused_as_another_accounts_stays_until_the_account_that_paid_gets_it() {
        let refused = settle(false, PAYER, Some("PURCHASE_OTHER_ACCOUNT"));
        assert_eq!(refused.verified, 2);
        assert!(refused.finished.is_empty());
        assert_eq!(refused.result.error, catalog_text("ko", "billing.purchaseOtherAccount", &[]));

        let later = settle(false, PAYER, None);
        assert!(later.result.ok);
        assert_eq!(later.finished, ["acknowledge", "consume"]);
    }

    #[test]
    fn a_plan_owned_again_keeps_its_place_as_the_typescript_map_did() {
        let mut store = FakeStore::default();
        for item in ["push.bot.ultra.monthly", "push.bot.pro.monthly", "push.bot.ultra.monthly"] {
            store.buy(item);
        }
        for item in store.queue.clone() {
            store.finish(&item);
        }
        let owned: Vec<_> = store.owned.iter().map(|o| o.jws.clone().unwrap()).collect();
        assert_eq!(owned, ["fake.push.bot.ultra.monthly.3", "fake.push.bot.pro.monthly.2"]);
    }
}
