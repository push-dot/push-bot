use std::collections::HashSet;

use exact_runner::{Answer, Changed, DataError, Dispatch, FailureKind, HostWork, InFlight, Outcome, Request, Store, Target, Value};

use super::flow::{Flow, Reply};
use super::task::{Task, Want};
use crate::app::{App, UPLOAD_TOPIC};
use crate::features::chat::{keep_upload, take_aborted_uploads, upload_landed, upload_leaving, Upload};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::http::body::{BodyCollector, Collected};
use exact_runner::Work;

pub enum Start {
    Flow(Box<dyn Flow>),
    Now(Value),
}

enum Collecting {
    Ask(Request),
    Dropped,
    Ready(Outcome),
}

pub struct Holds;

pub struct Pulls;

impl HostWork for Pulls {}

const PULL: u64 = 1 << 62;

impl HostWork for Holds {}

struct Running {
    target: Target,
    task: Task,
    source: String,
    call: Option<u64>,
    held: Option<bool>,
    more: Vec<Request>,
    stream_fetch: Option<u64>,
}

pub struct Runtime {
    pub app: App,
    running: Vec<Running>,
    next: u64,
    pulls: Vec<(Target, Option<u64>, BodyCollector)>,
    cancelled_streams: HashSet<u64>,
    letting: Vec<(Target, u64, Upload)>,
}

pub const UNTARGETED: usize = usize::MAX;

pub fn untargeted(source: &str, args: &[Value]) -> Target {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    format!("{args:?}").hash(&mut hasher);
    Target::Sent(UNTARGETED, hasher.finish())
}

pub fn survives(target: &Target, source: &str) -> bool {
    matches!(target, Target::Sent(UNTARGETED, _))
        || matches!(
            source,
            "codeDelete" | "codeKeyDelete" | "codeKeySave" | "codeKeyAgree" | "codeUpload" | "codeStop"
        )
}

pub fn now(store: &Store) -> f64 {
    store.epoch_at_zero() + store.clock_ms()
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.pulls.iter().for_each(|(_, _, c)| c.cancel());
    }
}

impl Runtime {
    pub fn new(app: App) -> Runtime {
        Runtime {
            app,
            running: vec![],
            next: 0,
            pulls: vec![],
            cancelled_streams: HashSet::new(),
            letting: vec![],
        }
    }

    #[cfg(test)]
    pub fn on_the_web_host(mut self) -> Runtime {
        self.app.web = true;
        self
    }

    #[cfg(test)]
    pub fn running_count(&self) -> usize {
        self.running.len()
    }

    fn cancel_where(&mut self, gone: impl Fn(&Running) -> bool) -> Vec<u64> {
        let (cancelled, kept): (Vec<Running>, Vec<Running>) = std::mem::take(&mut self.running).into_iter().partition(|r| gone(r));
        self.running = kept;
        let mut fetches = vec![];
        for mut running in cancelled {
            if let Some(fetch) = running.stream_fetch {
                fetches.push(fetch);
            }
            for waiter in running.task.cancel(&mut self.app) {
                self.release(waiter, false, None);
            }
            if let Some(upload) = upload_leaving(&mut self.app) {
                self.letting.push((running.target, running.task.id(), upload));
            }
        }
        fetches
    }

    fn release(&mut self, id: u64, renewed: bool, failure: Option<ApiFailure>) {
        if let Some(running) = self.running.iter_mut().find(|r| r.task.id() == id) {
            running.task.release(renewed, failure);
        }
    }

    pub fn keep_sent(&mut self, store: &Store, let_go: &[InFlight<'_>]) -> Vec<Option<u64>> {
        let mut letting = std::mem::take(&mut self.letting);
        let_go
            .iter()
            .map(|request| {
                let at = letting
                    .iter()
                    .position(|(target, id, _)| *target == request.target && request.fetch == Some(*id))?;
                let (_, id, upload) = letting.remove(at);
                keep_upload(&mut self.app, id, upload, now(store)).then_some(id)
            })
            .collect()
    }

    pub fn take_aborted(&mut self) -> Vec<u64> {
        take_aborted_uploads(&mut self.app)
    }

    pub fn landed(&mut self, store: &Store, token: u64, outcome: Outcome, changed: &Changed) {
        self.app.take_user(store);
        if upload_landed(&mut self.app, token, now(store), outcome) {
            changed.topic(UPLOAD_TOPIC);
        }
    }

    pub fn start(
        &mut self,
        target: Target,
        store: &mut Store,
        source: &str,
        start: Start,
        shape: impl Fn(&str, Reply) -> Result<Value, DataError>,
    ) -> Result<Answer, DataError> {
        match start {
            Start::Now(value) => Ok(Answer::Now(value)),
            Start::Flow(flow) => {
                let id = self.next;
                self.next += 1;
                let call = store.call();
                for older in self.running.iter().filter(|r| r.target == target) {
                    older.task.unlist(&mut self.app);
                }
                let mut task = Task::boxed(id, flow);
                let want = task.start(&mut self.app, store, now(store));
                if matches!(&target, Target::Resource(_)) {
                    let cancel_target = target.clone();
                    let cancelled = self.cancel_where(move |running| running.target == cancel_target && running.task.streaming());
                    self.cancelled_streams.extend(cancelled);
                }
                self.running.push(Running {
                    target,
                    task,
                    source: source.into(),
                    call,
                    held: None,
                    more: vec![],
                    stream_fetch: None,
                });
                self.answer(id, store, want, shape)?
                    .ok_or_else(|| DataError::Unavailable("a call with nothing to ask".into()))
            }
        }
    }

    fn answer(&mut self, id: u64, store: &Store, want: Want, shape: impl Fn(&str, Reply) -> Result<Value, DataError>) -> Result<Option<Answer>, DataError> {
        let Some(at) = self.running.iter().position(|r| r.task.id() == id) else {
            return Err(DataError::Unavailable("no call in flight".into()));
        };
        let running = &mut self.running[at];
        match want {
            Want::Send(request) => {
                running.held = None;
                Ok(Some(Answer::Later(Request { fetch: Some(id), ..request })))
            }
            Want::Stream(request) => {
                running.held = None;
                running.stream_fetch = request.fetch;
                Ok(Some(Answer::stream(request)))
            }
            Want::Emit(reply) => {
                let source = running.source.clone();
                shape(&source, reply).map(|v| Some(Answer::Now(v)))
            }
            Want::Many(mut requests) => {
                running.held = None;
                let first = requests.remove(0);
                running.more = requests;
                Ok(Some(Answer::Later(first)))
            }
            Want::Pending => Ok(None),
            Want::Hold => {
                running.held = Some(false);
                let request = Request::continuation::<Holds>(id);
                Ok(Some(Answer::Later(match running.task.deadline() {
                    Some(until) => request.wake((until - store.epoch_at_zero()).max(0.0) as u64),
                    None => request,
                })))
            }
            Want::Done(reply) => {
                let running = self.running.remove(at);
                shape(&running.source, reply).map(|v| Some(Answer::Now(v)))
            }
        }
    }

    pub fn more(&mut self, target: Target) -> Vec<Request> {
        self.running
            .iter_mut()
            .find(|r| r.target == target && !r.more.is_empty())
            .map(|r| std::mem::take(&mut r.more))
            .unwrap_or_default()
    }

    pub fn parse(
        &mut self,
        target: Target,
        fetch: Option<u64>,
        store: &mut Store,
        outcome: Outcome,
        shape: impl Fn(&str, Reply) -> Result<Value, DataError>,
    ) -> Result<Option<Answer>, DataError> {
        if fetch.is_some_and(|fetch| self.cancelled_streams.contains(&fetch)) {
            return Ok(None);
        }
        let outcome = match self.collect(target, fetch, outcome) {
            Collecting::Ask(request) => return Ok(Some(Answer::Later(request))),
            Collecting::Dropped => return Ok(None),
            Collecting::Ready(outcome) => outcome,
        };
        let call = store.call();
        let other = |r: &Running| call.is_some() && r.call.is_some() && r.call != call;
        let owner = |r: &Running| r.target == target && !other(r) && fetch.map_or(r.held.is_some(), |f| r.task.owns(f));
        let named = fetch
            .and_then(|f| self.running.iter().position(|r| r.target == target && r.task.owns(f)))
            .or_else(|| {
                (fetch.is_none() && call.is_some())
                    .then(|| self.running.iter().position(|r| r.target == target && r.call == call))
                    .flatten()
            });
        let stored = fetch.is_none() && matches!(outcome, Outcome::Storage(_) | Outcome::Failed { .. });
        let reader = stored
            .then(|| self.running.iter().rposition(|r| r.target == target && !other(r) && r.task.awaits_storage()))
            .flatten();
        let found = named.or(reader).or_else(|| self.running.iter().position(|r| owner(r))).or_else(|| {
            fetch
                .is_none()
                .then(|| {
                    self.running
                        .iter()
                        .position(|r| r.target == target && !other(r) && (self.app.web || !r.task.streaming()))
                })
                .flatten()
        });
        let Some(running) = found.map(|at| &mut self.running[at]) else {
            if matches!(
                outcome,
                Outcome::Failed {
                    kind: FailureKind::Aborted,
                    ..
                }
            ) {
                return Ok(None);
            }
            return Err(DataError::Unavailable("no call in flight".into()));
        };
        let id = running.task.id();
        let now = now(store);
        let want = if running.held.take().is_some() {
            running.task.again(&mut self.app, store, now)
        } else {
            if running.task.awaits_api() {
                if let Outcome::Response(response) = &outcome {
                    self.app.update.observe(response);
                    self.app.gate.observe(response);
                }
            }
            let (want, landed) = running.task.landed_fetch(&mut self.app, store, now, fetch, outcome);
            for waiter in landed.waiters {
                self.release(waiter, landed.renewed, landed.failure.clone());
            }
            want
        };
        self.answer(id, store, want, shape)
    }

    fn collect(&mut self, target: Target, fetch: Option<u64>, outcome: Outcome) -> Collecting {
        let at = self.pulls.iter().position(|(t, f, _)| *t == target && *f == fetch);
        let Some(at) = at else {
            let token = PULL | self.next;
            self.next += 1;
            return match BodyCollector::open::<Pulls>(outcome, token, fetch) {
                Ok((collector, request)) => {
                    self.pulls.push((target, fetch, collector));
                    Collecting::Ask(request)
                }
                Err(outcome) => Collecting::Ready(outcome),
            };
        };
        let owned = self
            .running
            .iter()
            .any(|r| r.target == target && fetch.map_or(r.held.is_some(), |f| r.task.owns(f)));
        if !owned {
            self.pulls.remove(at).2.cancel();
            return Collecting::Dropped;
        }
        let token = PULL | self.next;
        self.next += 1;
        match self.pulls[at].2.feed::<Pulls>(outcome, fetch, token) {
            Collected::More(request) => Collecting::Ask(request),
            Collected::Done(response) => {
                self.pulls.remove(at);
                Collecting::Ready(Outcome::Response(response))
            }
            Collected::Failed(outcome) => {
                self.pulls.remove(at);
                Collecting::Ready(outcome)
            }
        }
    }

    pub fn dispatch(&mut self, token: u64) -> Dispatch {
        if let Some((_, _, collector)) = self.pulls.iter().find(|(_, _, c)| c.token() == token) {
            let (body, mode) = collector.pull();
            return Dispatch::Run(Work::Later(Box::new(move |reply| body.pull(mode, reply))));
        }
        match self.running.iter().find(|r| r.task.id() == token) {
            Some(running) if running.held.is_some() => Dispatch::Held,
            _ => Dispatch::Missing,
        }
    }

    pub fn released(&mut self, store: &Store) -> Vec<(u64, Dispatch)> {
        let now = now(store);
        let app = &self.app;
        self.running
            .iter_mut()
            .filter(|r| r.held == Some(false) && r.task.ready(app, now))
            .map(|r| {
                r.held = Some(true);
                (r.task.id(), Dispatch::Again)
            })
            .collect()
    }

    pub fn discard(&mut self, token: u64) {
        if let Some(at) = self.pulls.iter().position(|(_, _, c)| c.token() == token) {
            self.pulls.remove(at).2.cancel();
            return;
        }
        self.cancel_where(|r| r.task.id() == token);
    }

    pub fn forgotten(&mut self, in_flight: &[InFlight<'_>], kept: impl Fn(&Target) -> bool) {
        self.forgotten_where(in_flight, |target, _| kept(target));
    }

    pub fn forgotten_where(&mut self, in_flight: &[InFlight<'_>], keep: impl Fn(&Target, &str) -> bool) {
        let asked = |r: &Running, f: &InFlight<'_>| {
            f.target == r.target && (f.fetch.is_some_and(|x| r.task.owns(x)) || f.continuation == Some(r.task.id()) || (r.call.is_some() && r.call == f.call))
        };
        let mut unnamed = HashSet::new();
        for flight in in_flight.iter().filter(|f| f.fetch.is_none() && f.continuation.is_none()) {
            if flight.call.is_some() && self.running.iter().any(|r| r.target == flight.target && r.call == flight.call) {
                continue;
            }
            let newest = self.running.iter().rev().find(|r| {
                r.target == flight.target
                    && r.call.is_none()
                    && (r.held == Some(true) || r.task.awaits_storage() || r.task.awaits_api())
                    && !unnamed.contains(&r.task.id())
                    && !in_flight.iter().any(|f| asked(r, f))
            });
            if let Some(running) = newest {
                unnamed.insert(running.task.id());
            }
        }
        let live = |r: &Running| keep(&r.target, &r.source) || unnamed.contains(&r.task.id()) || in_flight.iter().any(|f| asked(r, f));
        let gone: Vec<u64> = self.running.iter().filter(|r| !live(r)).map(|r| r.task.id()).collect();
        self.cancel_where(|r| gone.contains(&r.task.id()));
    }
}
