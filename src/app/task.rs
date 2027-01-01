use std::collections::VecDeque;

use exact_data::storage;
use exact_runner::{Outcome, Request, Response, Store};

use super::flow::{Flow, Got, Need, Next, Reply};
use crate::app::{kept_views, App};
use crate::features::auth::{access_token, Ask, Landed};
use crate::features::auth::{SETTLE_TIMEOUT_MS, STORE_RETRY_MS, TURN_TIMEOUT_MS};
use crate::shared::api::errors::{network_failure, ApiFailure};
use crate::shared::infra::expo;
use crate::shared::infra::http::{checked, Exchange, Method, Options, Step};
use crate::shared::infra::mock;

#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    Send(Request),
    Stream(Request),
    Emit(Reply),
    Many(Vec<Request>),
    Pending,
    Hold,
    Done(Reply),
}

type Fetched = Result<Response, ApiFailure>;

fn mock_reply(method: Method, path: &str, options: &Options, now: f64) -> Fetched {
    checked(mock::response(method.as_str(), path, &options.query, options.body.as_ref(), now))
}

enum Slot {
    Out(Exchange),
    Done(Fetched),
    Retry(Exchange, String),
    Wait(Exchange, f64),
}

enum Again {
    Refresh(Exchange, String),
    At(Exchange, f64),
}

struct Rest {
    results: Vec<Option<Fetched>>,
    retries: VecDeque<(usize, Again)>,
    current: usize,
}

const BATCH: u64 = 1 << 63;

const STREAM_FETCHES: usize = 0x80;

pub fn stream_fetch(fetch: u64) -> bool {
    batch_of(fetch).is_some_and(|(_, index)| index >= STREAM_FETCHES)
}

pub fn fetch_of(task: u64, index: usize) -> u64 {
    BATCH | (task << 8) | index as u64
}

fn batch_of(fetch: u64) -> Option<(u64, usize)> {
    (fetch & BATCH != 0).then(|| ((fetch & !BATCH) >> 8, (fetch & 0xff) as usize))
}

enum Wait {
    Idle,
    Call(Exchange),
    Flight(u64, Exchange),
    Join(Exchange),
    Joined(Exchange, bool, Option<ApiFailure>),
    Storage,
    Expo,
    Native,
    Stream,
    Token(u64),
    TokenJoin,
    TokenJoined,
    Hold(Need, f64),
    Retry(Exchange, f64),
    RetryAll(f64),
    All(Vec<Slot>),
}

struct Serial {
    calls: VecDeque<(Method, String, Options)>,
    results: Vec<Result<Response, ApiFailure>>,
}

pub struct Task {
    id: u64,
    flow: Box<dyn Flow>,
    wait: Wait,
    rest: Option<Rest>,
    streams: usize,
    stream_deadline: Option<f64>,
    stream_timeout: Option<f64>,
    serial: Option<Serial>,
    one_at_a_time: bool,
}

impl Task {
    pub fn new(id: u64, flow: impl Flow + 'static) -> Task {
        Task::boxed(id, Box::new(flow))
    }

    pub fn boxed(id: u64, flow: Box<dyn Flow>) -> Task {
        Task {
            id,
            flow,
            wait: Wait::Idle,
            rest: None,
            streams: 0,
            stream_deadline: None,
            stream_timeout: None,
            serial: None,
            one_at_a_time: cfg!(target_arch = "wasm32"),
        }
    }

    #[cfg(test)]
    pub fn one_at_a_time(mut self) -> Task {
        self.one_at_a_time = true;
        self
    }

    fn next_in_serial(&mut self, app: &mut App, store: &mut Store, now: f64) -> Want {
        let serial = self.serial.as_mut().expect("a serial batch");
        match serial.calls.pop_front() {
            Some((method, path, options)) => self.need(app, store, now, Need::Api(method, path, options)),
            None => {
                let results = self.serial.take().map(|s| s.results).unwrap_or_default();
                self.resume(app, store, now, Got::All(results))
            }
        }
    }

    pub fn start(&mut self, app: &mut App, store: &mut Store, now: f64) -> Want {
        self.resume(app, store, now, Got::Start)
    }

    pub(crate) fn resume(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Want {
        self.wait = Wait::Idle;
        if let (Some(serial), Got::Api(result)) = (self.serial.as_mut(), &got) {
            serial.results.push(result.clone());
            return self.next_in_serial(app, store, now);
        }
        if let (Some(rest), Got::Api(result)) = (self.rest.as_mut(), &got) {
            rest.results[rest.current] = Some(result.clone());
            return self.retry(app, store, now);
        }
        let silent = matches!(got, Got::Silent);
        let streaming = silent || matches!(got, Got::Message(_));
        if matches!(got, Got::Message(_)) {
            if let Some(ms) = self.stream_timeout {
                self.stream_deadline = Some(now + ms);
            }
        } else if matches!(got, Got::Ended(_)) {
            self.stream_deadline = None;
            self.stream_timeout = None;
        }
        match self.flow.step(app, store, now, got) {
            Next::Halt(reply) => Want::Done(reply),
            Next::Emit(reply) if streaming => {
                self.wait = Wait::Stream;
                Want::Emit(reply)
            }
            Next::Done(reply) if silent => Want::Done(reply),
            Next::Done(reply) if streaming => {
                self.wait = Wait::Stream;
                Want::Emit(reply)
            }
            Next::Need(_) if streaming => {
                self.wait = Wait::Stream;
                Want::Emit(Reply::Answer(Err(crate::shared::api::errors::malformed_failure(0))))
            }
            Next::Emit(reply) | Next::Done(reply) => Want::Done(reply),
            Next::Need(need) => self.need(app, store, now, need),
        }
    }

    fn need(&mut self, app: &mut App, store: &mut Store, now: f64, need: Need) -> Want {
        match crate::app::outgoing::masked(need, now) {
            Need::Api(method, path, options) => {
                if mock::enabled() {
                    let result = mock_reply(method, &path, &options, now);
                    if let Ok(response) = &result {
                        app.gate.observe(response);
                    }
                    return self.resume(app, store, now, Got::Api(result));
                }
                let mut exchange = app
                    .library
                    .intents
                    .exchange(method, &path, options, || app.auth.key(store))
                    .at(app.auth.sessions.sign_in());
                let request = exchange.send_with_context(&app.auth.base, access_token(store).as_deref(), &app.version, &app.language, &app.time_zone);
                self.wait = Wait::Call(exchange);
                Want::Send(request)
            }
            Need::All(calls) if self.one_at_a_time => {
                self.serial = Some(Serial {
                    calls: calls.into(),
                    results: vec![],
                });
                self.next_in_serial(app, store, now)
            }
            Need::All(calls) if mock::enabled() => {
                let results: Vec<Result<Response, ApiFailure>> = calls
                    .into_iter()
                    .map(|(method, path, options)| mock_reply(method, &path, &options, now))
                    .collect();
                for result in &results {
                    if let Ok(response) = result {
                        app.gate.observe(response);
                    }
                }
                self.resume(app, store, now, Got::All(results))
            }
            Need::All(calls) => {
                let token = access_token(store);
                let mut requests = vec![];
                let mut slots = vec![];
                for (index, (method, path, options)) in calls.into_iter().enumerate() {
                    let mut exchange = Exchange::new(method, &path, options, || app.auth.key(store)).at(app.auth.sessions.sign_in());
                    let request = exchange.send_with_context(&app.auth.base, token.as_deref(), &app.version, &app.language, &app.time_zone);
                    requests.push(Request {
                        fetch: Some(fetch_of(self.id, index)),
                        ..request
                    });
                    slots.push(Slot::Out(exchange));
                }
                if slots.is_empty() {
                    return self.resume(app, store, now, Got::All(vec![]));
                }
                self.wait = Wait::All(slots);
                Want::Many(requests)
            }
            Need::Storage(op, args) => {
                self.wait = Wait::Storage;
                Want::Send(storage::request(op, args))
            }
            Need::Native(request) => {
                self.wait = Wait::Native;
                Want::Send(request)
            }
            Need::Stream(request) => {
                self.streams += 1;
                self.stream_deadline = None;
                self.stream_timeout = None;
                if mock::enabled() {
                    for message in mock::frames(&request, now) {
                        self.resume(app, store, now, Got::Message(message));
                    }
                    let end = mock::stream_end();
                    if let Outcome::Response(response) = &end {
                        app.gate.observe(response);
                    }
                    return self.resume(app, store, now, Got::Ended(end));
                }
                self.wait = Wait::Stream;
                Want::Stream(Request {
                    fetch: Some(self.stream_fetch()),
                    ..request
                })
            }
            Need::StreamTimed(request, ms) => {
                self.streams += 1;
                self.stream_deadline = Some(now + ms);
                self.stream_timeout = Some(ms);
                if mock::enabled() {
                    for message in mock::frames(&request, now) {
                        self.resume(app, store, now, Got::Message(message));
                    }
                    let end = mock::stream_end();
                    if let Outcome::Response(response) = &end {
                        app.gate.observe(response);
                    }
                    return self.resume(app, store, now, Got::Ended(end));
                }
                self.wait = Wait::Stream;
                Want::Stream(Request {
                    fetch: Some(self.stream_fetch()),
                    ..request
                })
            }
            Need::Token(_) if mock::enabled() => self.resume(app, store, now, Got::Access(access_token(store))),
            Need::Token(renew) => match app.auth.refresher.fresh(store, &app.auth.sessions, &app.auth.base, now, renew, self.id) {
                Ask::Now(_) => self.resume(app, store, now, Got::Access(access_token(store))),
                Ask::Start(flight, request) => {
                    self.wait = Wait::Token(flight);
                    Want::Send(request)
                }
                Ask::Wait => {
                    self.wait = Wait::TokenJoin;
                    Want::Hold
                }
            },
            Need::ExpoToken(_) if mock::enabled() => self.resume(app, store, now, Got::Token(Ok("ExponentPushToken[mock]".into()))),
            Need::ExpoToken(subscription) => match expo::request(&subscription, &app.expo) {
                Ok(request) => {
                    self.wait = Wait::Expo;
                    Want::Send(request)
                }
                Err(message) => self.resume(app, store, now, Got::Token(Err(network_failure(&message)))),
            },
            Need::Freeze if app.auth.refresher.freeze(&app.auth.sessions, self.id) => self.resume(app, store, now, Got::Settled),
            hold => {
                let wait = match &hold {
                    Need::Retry => STORE_RETRY_MS,
                    Need::Turn(_) => TURN_TIMEOUT_MS,
                    Need::After(ms) => *ms,
                    _ => SETTLE_TIMEOUT_MS,
                };
                self.wait = Wait::Hold(hold, now + wait);
                if self.ready(app, now) {
                    self.resume(app, store, now, Got::Settled)
                } else {
                    Want::Hold
                }
            }
        }
    }

    fn exchanged(&mut self, app: &mut App, store: &mut Store, now: f64, mut exchange: Exchange, step: Step) -> Want {
        match app.library.intents.answered(&mut exchange, step) {
            Step::Send(request) => {
                self.wait = Wait::Call(exchange);
                Want::Send(request)
            }
            Step::Done(result) => kept_views::done(self, app, store, now, &exchange, result),
            Step::Wait(ms) => {
                self.wait = Wait::Retry(exchange, now + ms as f64);
                Want::Hold
            }
            Step::Refresh(sent) => match app.auth.refresher.refresh(store, &app.auth.sessions, &app.auth.base, Some(&sent), self.id) {
                Ask::Now(renewed) => {
                    let step = exchange.refreshed(&app.auth.base, renewed, access_token(store).as_deref());
                    self.exchanged(app, store, now, exchange, step)
                }
                Ask::Start(flight, request) => {
                    self.wait = Wait::Flight(flight, exchange);
                    Want::Send(request)
                }
                Ask::Wait => {
                    self.wait = Wait::Join(exchange);
                    Want::Hold
                }
            },
        }
    }

    fn stream_fetch(&self) -> u64 {
        fetch_of(self.id, STREAM_FETCHES + (self.streams % STREAM_FETCHES))
    }

    pub fn streaming(&self) -> bool {
        matches!(self.wait, Wait::Stream)
    }

    pub fn awaits_api(&self) -> bool {
        matches!(self.wait, Wait::Call(_) | Wait::Flight(..) | Wait::Stream | Wait::Token(_) | Wait::All(_))
    }

    pub fn awaits_storage(&self) -> bool {
        matches!(self.wait, Wait::Storage)
    }

    pub fn owns(&self, fetch: u64) -> bool {
        fetch == self.id || batch_of(fetch).is_some_and(|(task, _)| task == self.id)
    }

    pub fn landed_fetch(&mut self, app: &mut App, store: &mut Store, now: f64, fetch: Option<u64>, outcome: Outcome) -> (Want, Landed) {
        if fetch.is_some_and(stream_fetch) && (!self.streaming() || fetch != Some(self.stream_fetch())) {
            return (Want::Pending, Landed::default());
        }
        let index = fetch.and_then(batch_of).filter(|(task, _)| *task == self.id).map(|(_, index)| index);
        match (&mut self.wait, index) {
            (Wait::All(slots), Some(index)) if index < slots.len() => {
                if let Slot::Out(exchange) = std::mem::replace(&mut slots[index], Slot::Done(Err(crate::shared::api::errors::network_failure("")))) {
                    let mut exchange = exchange;
                    slots[index] = match exchange.landed(outcome) {
                        Step::Refresh(sent) => Slot::Retry(exchange, sent),
                        Step::Wait(ms) => Slot::Wait(exchange, now + ms as f64),
                        Step::Done(result) => Slot::Done(kept_views::answered(app, &exchange, result, now)),
                        Step::Send(_) => Slot::Out(exchange),
                    };
                }
                if slots.iter().any(|s| matches!(s, Slot::Out(_))) {
                    return (Want::Pending, Landed::default());
                }
                let Wait::All(slots) = std::mem::replace(&mut self.wait, Wait::Idle) else {
                    unreachable!()
                };
                let mut rest = Rest {
                    results: vec![],
                    retries: VecDeque::new(),
                    current: 0,
                };
                for (at, slot) in slots.into_iter().enumerate() {
                    match slot {
                        Slot::Done(result) => rest.results.push(Some(result)),
                        Slot::Retry(exchange, sent) => {
                            rest.results.push(None);
                            rest.retries.push_back((at, Again::Refresh(exchange, sent)));
                        }
                        Slot::Wait(exchange, until) => {
                            rest.results.push(None);
                            rest.retries.push_back((at, Again::At(exchange, until)));
                        }
                        Slot::Out(_) => rest.results.push(None),
                    }
                }
                self.rest = Some(rest);
                (self.retry(app, store, now), Landed::default())
            }
            _ => self.landed(app, store, now, outcome),
        }
    }

    fn retry(&mut self, app: &mut App, store: &mut Store, now: f64) -> Want {
        let Some(rest) = self.rest.as_mut() else { return Want::Pending };
        match rest.retries.pop_front() {
            Some((at, Again::Refresh(exchange, sent))) => {
                rest.current = at;
                self.exchanged(app, store, now, exchange, Step::Refresh(sent))
            }
            Some((at, Again::At(mut exchange, until))) => {
                rest.current = at;
                if now < until {
                    rest.retries.push_front((at, Again::At(exchange, until)));
                    self.wait = Wait::RetryAll(until);
                    return Want::Hold;
                }
                let request = exchange.send(&app.auth.base, access_token(store).as_deref());
                self.exchanged(app, store, now, exchange, Step::Send(request))
            }
            None => {
                let results = self.rest.take().map(|r| r.results).unwrap_or_default();
                let results = results
                    .into_iter()
                    .map(|r| r.unwrap_or_else(|| Err(crate::shared::api::errors::network_failure(""))))
                    .collect();
                self.resume(app, store, now, Got::All(results))
            }
        }
    }

    pub fn landed(&mut self, app: &mut App, store: &mut Store, now: f64, outcome: Outcome) -> (Want, Landed) {
        match std::mem::replace(&mut self.wait, Wait::Idle) {
            Wait::Call(mut exchange) => {
                let step = exchange.landed(outcome);
                (self.exchanged(app, store, now, exchange, step), Landed::default())
            }
            Wait::Flight(flight, mut exchange) => {
                let landed = app.auth.refresher.landed(store, &mut app.auth.sessions, flight, outcome, now);
                let step = exchange.refreshed_with(&app.auth.base, landed.renewed, access_token(store).as_deref(), landed.failure.clone());
                let others = Landed {
                    renewed: landed.renewed,
                    waiters: landed.waiters.into_iter().filter(|w| *w != self.id).collect(),
                    failure: landed.failure,
                };
                (self.exchanged(app, store, now, exchange, step), others)
            }
            Wait::Storage => (self.resume(app, store, now, Got::Storage(storage::response(outcome))), Landed::default()),
            Wait::Expo => (self.resume(app, store, now, Got::Token(expo::token_of(outcome))), Landed::default()),
            Wait::Native => (self.resume(app, store, now, Got::Native(outcome)), Landed::default()),
            Wait::Stream => match outcome {
                Outcome::Message(message) => (self.resume(app, store, now, Got::Message(message)), Landed::default()),
                end => (self.resume(app, store, now, Got::Ended(end)), Landed::default()),
            },
            Wait::Token(flight) => {
                let landed = app.auth.refresher.landed(store, &mut app.auth.sessions, flight, outcome, now);
                let others = Landed {
                    renewed: landed.renewed,
                    waiters: landed.waiters.into_iter().filter(|w| *w != self.id).collect(),
                    failure: landed.failure,
                };
                (self.resume(app, store, now, Got::Access(access_token(store))), others)
            }
            wait => {
                self.wait = wait;
                (Want::Hold, Landed::default())
            }
        }
    }

    pub fn release(&mut self, renewed: bool, failure: Option<ApiFailure>) {
        self.wait = match std::mem::replace(&mut self.wait, Wait::Idle) {
            Wait::Join(exchange) => Wait::Joined(exchange, renewed, failure),
            Wait::TokenJoin => Wait::TokenJoined,
            Wait::Hold(Need::Freeze, _) => Wait::Hold(Need::Freeze, f64::NEG_INFINITY),
            wait => wait,
        };
    }

    pub fn ready(&self, app: &App, now: f64) -> bool {
        match &self.wait {
            Wait::Joined(..) | Wait::TokenJoined => true,
            Wait::Hold(Need::Turn(id), until) => app.auth.push.turn(*id) || now >= *until,
            Wait::Hold(Need::Await(run), _) => app.billing.purchases.finished(*run),
            Wait::Hold(Need::Read(read), until) => app.chat.read_settled(*read) || now >= *until,
            Wait::Hold(Need::Drained(before), until) => app.auth.push.drained(*before) || now >= *until,
            Wait::Stream => self.stream_deadline.is_some_and(|until| now >= until),
            Wait::Hold(_, until) => now >= *until,
            Wait::Retry(_, until) | Wait::RetryAll(until) => now >= *until,
            _ => false,
        }
    }

    pub fn again(&mut self, app: &mut App, store: &mut Store, now: f64) -> Want {
        if !self.ready(app, now) {
            return Want::Hold;
        }
        match std::mem::replace(&mut self.wait, Wait::Idle) {
            Wait::Joined(mut exchange, renewed, failure) => {
                let step = exchange.refreshed_with(&app.auth.base, renewed, access_token(store).as_deref(), failure);
                self.exchanged(app, store, now, exchange, step)
            }
            Wait::TokenJoined => self.resume(app, store, now, Got::Access(access_token(store))),
            Wait::Retry(mut exchange, _) => {
                let request = exchange.send(&app.auth.base, access_token(store).as_deref());
                self.exchanged(app, store, now, exchange, Step::Send(request))
            }
            Wait::RetryAll(_) => self.retry(app, store, now),
            Wait::Stream => {
                self.stream_deadline = None;
                self.stream_timeout = None;
                self.resume(app, store, now, Got::Silent)
            }
            _ => self.resume(app, store, now, Got::Settled),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn holding(&self) -> bool {
        matches!(
            self.wait,
            Wait::Hold(..) | Wait::Retry(..) | Wait::RetryAll(_) | Wait::Join(_) | Wait::Joined(..) | Wait::TokenJoin | Wait::TokenJoined
        )
    }

    pub fn cancel(&mut self, app: &mut App) -> Vec<u64> {
        self.flow.cancel(app);
        match std::mem::replace(&mut self.wait, Wait::Idle) {
            Wait::Flight(flight, _) | Wait::Token(flight) => app.auth.refresher.abandon(flight, self.id),
            Wait::Join(_) | Wait::TokenJoin | Wait::Hold(Need::Freeze, _) => {
                app.auth.refresher.leave(self.id);
                vec![]
            }
            _ => vec![],
        }
    }

    pub fn deadline(&self) -> Option<f64> {
        match &self.wait {
            Wait::Hold(Need::Turn(_), until) => Some(*until),
            Wait::Hold(Need::Await(_), _) => None,
            Wait::Hold(_, until) => Some(*until),
            Wait::Retry(_, until) | Wait::RetryAll(until) => Some(*until),
            Wait::Stream => self.stream_deadline,
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_replies_are_checked_like_network_responses() {
        let query = [("query".to_string(), "__github_not_connected".to_string())];
        let options = Options {
            query: query.to_vec(),
            ..Options::default()
        };
        let failure = mock_reply(Method::Get, "code/sessions/s1/files", &options, 0.0).unwrap_err();
        assert_eq!((failure.code.as_str(), failure.status), ("GITHUB_NOT_CONNECTED", 409));
        assert_eq!(mock_reply(Method::Get, "code/sessions", &Options::default(), 0.0).unwrap().status, 200);
    }
}
