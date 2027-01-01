use std::collections::{BTreeMap, VecDeque};

use exact_runner::{Outcome, Request, Response, Store};

use super::task::{fetch_of, Task, Wait, Want};
use crate::app::App;
use crate::features::auth::access_token;
use crate::shared::api::errors::{aborted_failure, ApiFailure};
use crate::shared::infra::http::{url_of, Exchange, Method, Options, Step};
use crate::shared::infra::native::{purchases, push};
use crate::shared::infra::route::{failed, Way};

const RECENT_MS: f64 = 1500.0;
const KEPT_MS: f64 = 10_000.0;
const FREE_BYTES: u32 = 4 << 20;

type Fetched = Result<Response, ApiFailure>;

pub(super) enum Slot {
    Out(Exchange),
    Done(Fetched),
    Retry(Exchange, String),
    Wait(Exchange, f64),
    Shared(Exchange, String, u64),
}

pub(super) enum Again {
    Refresh(Exchange, String),
    At(Exchange, f64),
    Shared(Exchange, String, u64),
}

pub(super) struct Rest {
    pub(super) results: Vec<Option<Fetched>>,
    pub(super) retries: VecDeque<(usize, Again)>,
    pub(super) current: usize,
}

#[derive(Debug)]
struct Done {
    key: String,
    at: f64,
    age: u64,
    result: Fetched,
}

#[derive(Debug, Default)]
pub struct Replies {
    sign_in: u64,
    next: u64,
    age: u64,
    writes: u32,
    out: BTreeMap<u64, (String, u64)>,
    done: BTreeMap<u64, Done>,
}

#[derive(Debug, PartialEq)]
pub enum Ask {
    Lead(u64),
    Join(u64),
    Known(Response),
}

pub fn key(language: &str, method: Method, path: &str, options: &Options) -> Option<String> {
    let plain = method == Method::Get
        && options.body.is_none()
        && options.bytes.is_none()
        && options.headers.is_empty()
        && options.body_from.is_none()
        && options.body_to.is_none();
    plain.then(|| format!("{language} {}", url_of("", path, &options.query)))
}

fn path_of(key: &str) -> &str {
    let url = key.split_once(' ').map_or("", |(_, url)| url);
    url.split('?').next().unwrap_or_default().trim_matches('/')
}

fn free_lane(key: &str) -> bool {
    let path = path_of(key);
    matches!(
        path,
        "bots"
            | "me/profile"
            | "me/settings"
            | "me/consents"
            | "me/memories"
            | "me/memory-topics"
            | "me/code-keys"
            | "me/code-limits"
            | "me/agenda"
            | "me/notice"
            | "me/contact"
            | "me/bot-access"
            | "billing"
            | "ai/usage/summary"
            | "legal"
            | "applications"
            | "materials"
            | "code/sessions"
            | "code/plugins"
            | "integrations/google"
            | "integrations/github"
            | "integrations/notion"
            | "integrations/drive"
    ) || path.strip_prefix("bots/").is_some_and(|id| !id.is_empty() && !id.contains('/'))
}

impl Replies {
    pub fn ask(&mut self, key: &str, now: f64, join: bool) -> Ask {
        let known = self
            .done
            .values()
            .rev()
            .filter(|d| path_of(key) == "legal" && d.key == key && d.age == self.age && now - d.at < RECENT_MS)
            .find_map(|d| d.result.as_ref().ok());
        if let Some(response) = known {
            return Ask::Known(response.clone());
        }
        if let Some((ticket, _)) = self.out.iter().find(|(_, (k, age))| join && k == key && *age == self.age) {
            return Ask::Join(*ticket);
        }
        self.next += 1;
        self.out.insert(self.next, (key.into(), self.age));
        Ask::Lead(self.next)
    }

    pub fn landed(&mut self, ticket: u64, now: f64, result: Fetched) {
        self.done.retain(|_, d| now - d.at < KEPT_MS);
        if let Some((key, age)) = self.out.remove(&ticket) {
            self.done.insert(ticket, Done { key, at: now, age, result });
        }
    }

    pub fn left(&mut self, ticket: u64) {
        self.out.remove(&ticket);
    }

    pub fn retire(&mut self, ticket: u64) {
        if let Some((_, age)) = self.out.get_mut(&ticket) {
            *age = u64::MAX;
        }
    }

    fn lost(&self, ticket: u64) -> bool {
        match self.settled(ticket) {
            Some(Some(result)) => matches!(result, Err(f) if f.code == aborted_failure().code),
            Some(None) => true,
            None => false,
        }
    }

    pub fn settled(&self, ticket: u64) -> Option<Option<Fetched>> {
        match self.done.get(&ticket) {
            Some(done) => Some(Some(done.result.clone())),
            None if self.out.contains_key(&ticket) => None,
            None => Some(None),
        }
    }

    pub fn changed(&mut self) {
        self.age += 1;
    }

    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            self.sign_in = sign_in;
            self.out.clear();
            self.done.clear();
            self.changed();
        }
    }

    fn write_started(&mut self) {
        self.writes += 1;
        self.changed();
    }

    fn write_ended(&mut self) {
        self.writes = self.writes.saturating_sub(1);
        self.changed();
    }
}

pub(super) fn replies(app: &mut App) -> &mut Replies {
    app.library.replies.sync(app.auth.sessions.sign_in());
    &mut app.library.replies
}

pub(super) fn phone_read(request: &Request) -> bool {
    request.body.starts_with(br#"{"op":"scanState""#)
        || [push::push_permission_state(), purchases::purchases_status()]
            .iter()
            .any(|read| read.body == request.body)
}

pub(super) fn finished(app: &mut App, exchange: &Exchange, result: &Fetched, now: f64) {
    let replies = replies(app);
    if let Some(ticket) = exchange.lead {
        replies.landed(ticket, now, result.clone());
    }
    if exchange.writes() {
        replies.write_ended();
    } else if matches!(result, Err(f) if f.status == 401 || f.status == 403) {
        replies.changed();
    }
}

fn dropped(app: &mut App, exchange: &Exchange) {
    let replies = replies(app);
    if let Some(ticket) = exchange.lead {
        replies.left(ticket);
    }
    if exchange.writes() {
        replies.write_ended();
    }
}

fn base(app: &App, exchange: &mut Exchange, now: f64) -> String {
    exchange.way = app.route.way(exchange.method(), exchange.path(), exchange.slow(), now);
    app.route.base(exchange.way, &app.auth.base)
}

pub(super) fn resent(app: &App, store: &Store, exchange: &mut Exchange, now: f64) -> Request {
    let base = base(app, exchange, now);
    exchange.send(&base, access_token(store).as_deref())
}

pub(super) fn refreshed(app: &App, store: &Store, exchange: &mut Exchange, now: f64, renewed: bool, failure: Option<ApiFailure>) -> Step {
    let base = base(app, exchange, now);
    exchange.refreshed_with(&base, renewed, access_token(store).as_deref(), failure)
}

pub(super) fn second_try(app: &mut App, store: &Store, exchange: &mut Exchange, outcome: &Outcome, now: f64) -> Option<Request> {
    if exchange.way != Way::Short {
        return None;
    }
    if !failed(outcome) {
        if matches!(outcome, Outcome::Response(response) if response.status < 500) {
            app.route.good(now);
        }
        return None;
    }
    app.route.bad(now);
    if !exchange.may_repeat(outcome) {
        return None;
    }
    exchange.way = Way::Present;
    Some(exchange.send(&app.auth.base, access_token(store).as_deref()))
}

pub(super) fn stream_ended(app: &mut App, short: bool, end: &Outcome, now: f64) {
    replies(app).changed();
    if short && failed(end) {
        app.route.bad(now);
    }
}

fn sent(app: &mut App, store: &mut Store, now: f64, exchange: &mut Exchange, key: Option<&str>) -> Request {
    let replies = replies(app);
    if exchange.writes() {
        replies.write_started();
    } else if replies.writes == 0 && key.is_some_and(free_lane) {
        exchange.free(FREE_BYTES);
    }
    let base = base(app, exchange, now);
    exchange.send_with_context(&base, access_token(store).as_deref(), &app.version, &app.language, &app.time_zone)
}

impl Task {
    pub(super) fn api(&mut self, app: &mut App, store: &mut Store, now: f64, method: Method, path: &str, options: Options) -> Want {
        let key = key(&app.language, method, path, &options);
        let mut exchange = app
            .library
            .intents
            .exchange(method, path, options, || app.auth.key(store))
            .at(app.auth.sessions.sign_in());
        match key {
            Some(key) => self.read(app, store, now, exchange, key),
            None => {
                let request = sent(app, store, now, &mut exchange, None);
                self.wait = Wait::Call(exchange);
                Want::Send(request)
            }
        }
    }

    fn read(&mut self, app: &mut App, store: &mut Store, now: f64, mut exchange: Exchange, key: String) -> Want {
        let join = !app.web;
        match replies(app).ask(&key, now, join) {
            Ask::Known(response) => self.resume(app, store, now, super::flow::Got::Api(Ok(response))),
            Ask::Lead(ticket) => {
                exchange.lead = Some(ticket);
                let request = sent(app, store, now, &mut exchange, Some(&key));
                self.wait = Wait::Call(exchange);
                Want::Send(request)
            }
            Ask::Join(ticket) => {
                self.wait = Wait::Shared(exchange, key, ticket);
                Want::Hold
            }
        }
    }

    pub(super) fn shared(&mut self, app: &mut App, store: &mut Store, now: f64, exchange: Exchange, key: String, ticket: u64) -> Want {
        let replies = replies(app);
        if replies.lost(ticket) {
            let others = self.rest.iter().flat_map(|rest| &rest.retries);
            let more = others.into_iter().any(|(_, again)| matches!(again, Again::Shared(_, _, t) if replies.lost(*t)));
            return match self.rest.take() {
                Some(rest) if more => self.resend(app, store, now, rest, (exchange, key)),
                rest => {
                    self.rest = rest;
                    self.read(app, store, now, exchange, key)
                }
            };
        }
        match replies.settled(ticket) {
            Some(Some(result)) => self.exchanged(app, store, now, exchange, Step::Done(result)),
            _ => {
                self.wait = Wait::Shared(exchange, key, ticket);
                Want::Hold
            }
        }
    }

    fn resend(&mut self, app: &mut App, store: &mut Store, now: f64, rest: Rest, current: (Exchange, String)) -> Want {
        let mut slots: Vec<Option<Slot>> = rest.results.into_iter().map(|result| result.map(Slot::Done)).collect();
        let mut lost = vec![(rest.current, current.0, current.1)];
        for (at, again) in rest.retries {
            slots[at] = Some(match again {
                Again::Refresh(exchange, sent) => Slot::Retry(exchange, sent),
                Again::At(exchange, until) => Slot::Wait(exchange, until),
                Again::Shared(exchange, key, ticket) if !replies(app).lost(ticket) => Slot::Shared(exchange, key, ticket),
                Again::Shared(exchange, key, _) => {
                    lost.push((at, exchange, key));
                    continue;
                }
            });
        }
        let mut requests = vec![];
        for (at, exchange, key) in lost {
            slots[at] = Some(self.place(app, store, now, at, exchange, Some(key), &mut requests));
        }
        self.send_round(app, store, now, slots.into_iter().flatten().collect(), requests)
    }

    #[allow(clippy::too_many_arguments, reason = "the one place a call of a batch is asked")]
    fn place(
        &mut self,
        app: &mut App,
        store: &mut Store,
        now: f64,
        index: usize,
        mut exchange: Exchange,
        key: Option<String>,
        requests: &mut Vec<Request>,
    ) -> Slot {
        let join = !app.web;
        match key.as_deref().map(|key| replies(app).ask(key, now, join)) {
            Some(Ask::Known(response)) => return Slot::Done(Ok(response)),
            Some(Ask::Join(ticket)) => return Slot::Shared(exchange, key.unwrap_or_default(), ticket),
            Some(Ask::Lead(ticket)) => exchange.lead = Some(ticket),
            None => {}
        }
        let request = sent(app, store, now, &mut exchange, key.as_deref());
        requests.push(Request {
            fetch: Some(fetch_of(self.id, index)),
            ..request
        });
        Slot::Out(exchange)
    }

    fn send_round(&mut self, app: &mut App, store: &mut Store, now: f64, slots: Vec<Slot>, requests: Vec<Request>) -> Want {
        if requests.is_empty() {
            return self.gathered(app, store, now, slots);
        }
        self.wait = Wait::All(slots);
        Want::Many(requests)
    }

    pub(super) fn all(&mut self, app: &mut App, store: &mut Store, now: f64, calls: Vec<(Method, String, Options)>) -> Want {
        let mut requests = vec![];
        let mut slots = vec![];
        for (index, (method, path, options)) in calls.into_iter().enumerate() {
            let key = key(&app.language, method, &path, &options);
            let exchange = Exchange::new(method, &path, options, || app.auth.key(store)).at(app.auth.sessions.sign_in());
            slots.push(self.place(app, store, now, index, exchange, key, &mut requests));
        }
        self.send_round(app, store, now, slots, requests)
    }

    pub(super) fn gathered(&mut self, app: &mut App, store: &mut Store, now: f64, slots: Vec<Slot>) -> Want {
        let mut rest = Rest {
            results: vec![],
            retries: Default::default(),
            current: 0,
        };
        let mut joined = vec![];
        for (at, slot) in slots.into_iter().enumerate() {
            let mut result = None;
            match slot {
                Slot::Done(done) => result = Some(done),
                Slot::Retry(exchange, sent) => rest.retries.push_back((at, Again::Refresh(exchange, sent))),
                Slot::Wait(exchange, until) => rest.retries.push_back((at, Again::At(exchange, until))),
                Slot::Shared(exchange, key, ticket) => joined.push((at, Again::Shared(exchange, key, ticket))),
                Slot::Out(_) => {}
            }
            rest.results.push(result);
        }
        rest.retries.extend(joined);
        self.rest = Some(rest);
        self.retry(app, store, now)
    }

    fn exchanges(&self) -> impl Iterator<Item = &Exchange> {
        let waiting: Vec<&Exchange> = match &self.wait {
            Wait::Call(e) | Wait::Flight(_, e) | Wait::Join(e) | Wait::Joined(e, ..) | Wait::Retry(e, _) => vec![e],
            Wait::All(slots) => slots
                .iter()
                .filter_map(|slot| match slot {
                    Slot::Out(e) | Slot::Retry(e, _) | Slot::Wait(e, _) => Some(e),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        };
        let queued = self.rest.iter().flat_map(|rest| &rest.retries).filter_map(|(_, again)| match again {
            Again::Refresh(e, _) | Again::At(e, _) => Some(e),
            Again::Shared(..) => None,
        });
        waiting.into_iter().chain(queued)
    }

    pub(super) fn unlist(&self, app: &mut App) {
        for ticket in self.exchanges().filter_map(|e| e.lead) {
            replies(app).retire(ticket);
        }
    }

    pub(super) fn drop_calls(&mut self, app: &mut App) {
        for exchange in self.exchanges() {
            dropped(app, exchange);
        }
        if matches!(self.wait, Wait::Stream | Wait::Native(true)) {
            replies(app).changed();
        }
    }
}

#[cfg(test)]
mod tests;
