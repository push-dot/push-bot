use std::collections::HashMap;

use exact_runner::{Answer, DataError, Dispatch, HostWork, InFlight, Outcome, Request, Store, Target, Value};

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
    fresh: bool,
}

pub struct Runtime {
    pub app: App,
    running: Vec<Running>,
    next: u64,
}

pub fn now(store: &Store) -> f64 {
    store.epoch_at_zero() + store.clock_ms()
}

impl Runtime {
    pub fn new(app: App) -> Runtime {
        Runtime { app, running: vec![], next: 0 }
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
                    fresh: true,
                });
                self.answer(id, store, want, shape)
            }
        }
    }

    fn answer(&mut self, id: u64, store: &Store, want: Want, shape: impl Fn(&str, Reply) -> Result<Value, DataError>) -> Result<Answer, DataError> {
        let Some(at) = self.running.iter().position(|r| r.task.id() == id) else {
            return Err(DataError::Unavailable("no call in flight".into()));
        };
        let running = &mut self.running[at];
        match want {
            Want::Send(request) => {
                running.held = None;
                running.fresh = true;
                Ok(Answer::Later(Request { fetch: Some(id), ..request }))
            }
            Want::Hold => {
                running.held = Some(false);
                running.fresh = true;
                let request = Request::continuation::<Holds>(id);
                Ok(Answer::Later(match running.task.deadline() {
                    Some(until) => request.wake((until - store.epoch_at_zero()).max(0.0) as u64),
                    None => request,
                }))
            }
            Want::Done(reply) => {
                let running = self.running.remove(at);
                shape(&running.source, reply).map(Answer::Now)
            }
        }
    }

    pub fn parse(
        &mut self,
        target: Target,
        store: &mut Store,
        outcome: Outcome,
        shape: impl Fn(&str, Reply) -> Result<Value, DataError>,
    ) -> Result<Answer, DataError> {
        let Some(running) = self.running.iter_mut().find(|r| r.target == target) else {
            return Err(DataError::Unavailable("no call in flight".into()));
        };
        let id = running.task.id();
        let now = now(store);
        let want = if running.held.take().is_some() {
            running.task.again(&mut self.app, store, now)
        } else {
            let (want, landed) = running.task.landed(&mut self.app, store, now, outcome);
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
        let asked = |r: &Running, f: &InFlight<'_>| f.target == r.target && (f.fetch == Some(r.task.id()) || f.continuation == Some(r.task.id()));
        let live = |r: &Running| r.fresh || kept(&r.target) || in_flight.iter().any(|f| asked(r, f));
        let gone: Vec<u64> = self.running.iter().filter(|r| !live(r)).map(|r| r.task.id()).collect();
        self.running.iter_mut().for_each(|r| r.fresh = false);
        self.cancel_where(|r| gone.contains(&r.task.id()));
    }
}
