use exact_runner::{Outcome, Store};
use serde_json::Value as Json;

use crate::app::App;
use crate::features::billing::{
    is_consumable, reflects, refusal_of, verify_body, verify_failure_text, Refusal, StoreItem, BILLING_FAILED, BILLING_OTHER_ACCOUNT,
};
use crate::domain::errors::{network_failure, ApiFailure};
use crate::infra::flow::{Flow, Got, Need, Next, Reply};
use crate::infra::http::{data, Method, Options};
use crate::infra::native::purchases;
use crate::features::me::read;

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
    running: Option<u64>,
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
        self.last.as_ref().is_some_and(|(r, _)| *r == run)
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
    fake: bool,
    restoring: bool,
    items: Vec<StoreItem>,
    settled: Vec<String>,
    dropped: Vec<String>,
    error: String,
    error_pending: Option<ApiFailure>,
}

impl Settle {
    pub fn new(restore: bool) -> Settle {
        Settle {
            restore,
            step: Step::Start,
            run: 0,
            fake: false,
            restoring: restore,
            items: vec![],
            settled: vec![],
            dropped: vec![],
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
        let purchases = &mut app.me.purchases;
        if result.is_err() {
            purchases.again = None;
        }
        purchases.running = None;
        purchases.last = Some((self.run, result.clone()));
        Next::Done(Reply::Settled(result))
    }

    fn read(&mut self, app: &mut App) -> Next {
        if self.fake {
            let fake = &app.me.purchases.fake;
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
        for at in from..self.items.len() {
            let item = &self.items[at];
            if !item.purchased || self.settled.contains(&item.purchase_token) || self.dropped.contains(&item.purchase_token) {
                continue;
            }
            if item.account.is_some() {
                self.step = Step::Account(at);
                return api(Method::Get, "me/profile", None);
            }
            return self.verify(app, at);
        }
        match app.me.purchases.again.take() {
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

    fn verify(&mut self, app: &mut App, at: usize) -> Next {
        let item = &self.items[at];
        let Some(jws) = item.jws.clone() else {
            self.fail(BILLING_FAILED);
            return self.next_item(app, at + 1);
        };
        self.step = Step::Verify(at);
        api(Method::Post, "billing/iap/verify", Some(verify_body(&item.item_id, &jws)))
    }

    fn finish(&mut self, app: &mut App, at: usize, settles: bool) -> Next {
        let item = self.items[at].clone();
        if self.fake {
            app.me.purchases.fake.finish(&item);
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
            (true, false) => self.fail(verify_failure_text(None)),
            _ => {}
        }
        self.next_item(app, at + 1)
    }

    fn refused(&mut self, app: &mut App, at: usize, failure: &ApiFailure, refusal: Refusal) -> Next {
        self.fail(verify_failure_text(Some(failure)));
        if refusal != Refusal::Final {
            return self.next_item(app, at + 1);
        }
        self.dropped.push(self.items[at].purchase_token.clone());
        self.finish(app, at, false)
    }
}

fn api(method: Method, path: &str, body: Option<Json>) -> Next {
    Next::Need(Need::Api(method, path.into(), Options { body, ..Options::default() }))
}

fn fetched(got: Got) -> Result<Option<Json>, ApiFailure> {
    match got {
        Got::Api(result) => result.and_then(|r| data(&r)),
        _ => Err(network_failure("not a reply")),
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
        match std::mem::replace(&mut self.step, Step::Start) {
            Step::Start => {
                let purchases = &mut app.me.purchases;
                if let Some(run) = purchases.running {
                    if purchases.again != Some(Again::Restore) {
                        purchases.again = Some(if self.restore { Again::Restore } else { Again::Queue });
                    }
                    self.step = Step::Awaiting(run);
                    return Next::Need(Need::Await(run));
                }
                self.run = purchases.next;
                purchases.next += 1;
                purchases.running = Some(self.run);
                self.step = Step::Status;
                Next::Need(Need::Native(purchases::purchases_status()))
            }
            Step::Awaiting(run) => {
                let result = app
                    .me
                    .purchases
                    .last
                    .as_ref()
                    .filter(|(r, _)| *r == run)
                    .map(|(_, r)| r.clone())
                    .unwrap_or(Err(BILLING_FAILED.into()));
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
                let mine = fetched(got).ok().flatten().map(|p| read::user_id(&p).to_lowercase());
                let theirs = self.items[at].account.clone();
                match mine {
                    None => self.fail(BILLING_FAILED),
                    Some(ref id) if theirs.as_ref() != Some(id) && self.restoring => self.fail(BILLING_OTHER_ACCOUNT),
                    _ => {}
                }
                if mine.is_none() || theirs != mine {
                    return self.next_item(app, at + 1);
                }
                self.verify(app, at)
            }
            Step::Verify(at) => match fetched(got) {
                Ok(_) => self.finish(app, at, true),
                Err(failure) => {
                    let refusal = refusal_of(Some(&failure), &self.items[at].item_id);
                    if refusal == Refusal::Subscribed {
                        self.step = Step::Applied(at);
                        self.error_pending = Some(failure);
                        return api(Method::Get, "billing", None);
                    }
                    self.refused(app, at, &failure, refusal)
                }
            },
            Step::Applied(at) => {
                let failure = self.error_pending.take().unwrap_or_else(|| network_failure(""));
                let applied = fetched(got)
                    .ok()
                    .flatten()
                    .is_some_and(|b| reflects(&read::billing(&b), &self.items[at].item_id));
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
mod tests {
    use super::FakeStore;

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
