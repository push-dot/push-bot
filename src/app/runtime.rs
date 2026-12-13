use exact_runner::{Answer, DataError, Dispatch, FailureKind, HostWork, InFlight, Outcome, Request, Store, Target, Value};

use super::flow::{Flow, Reply};
use super::task::{Task, Want};
use crate::app::App;

pub enum Start {
    Flow(Box<dyn Flow>),
    Now(Value),
}

pub struct Holds;

impl HostWork for Holds {}

struct Running {
    target: Target,
    task: Task,
    source: String,
    held: Option<bool>,
    more: Vec<Request>,
}

pub struct Runtime {
    pub app: App,
    running: Vec<Running>,
    next: u64,
    untagged_reaches_streams: bool,
}

pub fn now(store: &Store) -> f64 {
    store.epoch_at_zero() + store.clock_ms()
}

impl Runtime {
    pub fn new(app: App) -> Runtime {
        Runtime {
            app,
            running: vec![],
            next: 0,
            untagged_reaches_streams: cfg!(target_arch = "wasm32"),
        }
    }

    #[cfg(test)]
    pub fn on_the_web_host(mut self) -> Runtime {
        self.untagged_reaches_streams = true;
        self
    }

    fn cancel_where(&mut self, gone: impl Fn(&Running) -> bool) {
        let (cancelled, kept): (Vec<Running>, Vec<Running>) = std::mem::take(&mut self.running).into_iter().partition(|r| gone(r));
        self.running = kept;
        for mut running in cancelled {
            for waiter in running.task.cancel(&mut self.app) {
                self.release(waiter, false);
            }
        }
    }

    fn release(&mut self, id: u64, renewed: bool) {
        if let Some(running) = self.running.iter_mut().find(|r| r.task.id() == id) {
            running.task.release(renewed);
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
                let mut task = Task::boxed(id, flow);
                let want = task.start(&mut self.app, store, now(store));
                self.running.push(Running {
                    target,
                    task,
                    source: source.into(),
                    held: None,
                    more: vec![],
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
        let owner = |r: &Running| r.target == target && fetch.map_or(r.held.is_some(), |f| r.task.owns(f));
        let found = self.running.iter_mut().position(|r| owner(r)).or_else(|| {
            fetch
                .is_none()
                .then(|| {
                    self.running
                        .iter()
                        .position(|r| r.target == target && (self.untagged_reaches_streams || !r.task.streaming()))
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
            let (want, landed) = running.task.landed_fetch(&mut self.app, store, now, fetch, outcome);
            for waiter in landed.waiters {
                self.release(waiter, landed.renewed);
            }
            want
        };
        self.answer(id, store, want, shape)
    }

    pub fn dispatch(&mut self, token: u64) -> Dispatch {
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
        self.cancel_where(|r| r.task.id() == token);
    }

    pub fn forgotten(&mut self, in_flight: &[InFlight<'_>], kept: impl Fn(&Target) -> bool) {
        let asked = |r: &Running, f: &InFlight<'_>| f.target == r.target && (f.fetch.is_some_and(|x| r.task.owns(x)) || f.continuation == Some(r.task.id()));
        let live = |r: &Running| kept(&r.target) || in_flight.iter().any(|f| asked(r, f));
        let gone: Vec<u64> = self.running.iter().filter(|r| !live(r)).map(|r| r.task.id()).collect();
        self.cancel_where(|r| gone.contains(&r.task.id()));
    }
}
