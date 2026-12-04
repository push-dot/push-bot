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
    task: Task,
    source: String,
    held: Option<bool>,
    fresh: bool,
}

pub struct Runtime {
    pub app: App,
    running: HashMap<Target, Running>,
    targets: HashMap<u64, Target>,
    next: u64,
}

pub fn now(store: &Store) -> f64 {
    store.epoch_at_zero() + store.clock_ms()
}

impl Runtime {
    pub fn new(app: App) -> Runtime {
        Runtime {
            app,
            running: HashMap::new(),
            targets: HashMap::new(),
            next: 0,
        }
    }

    fn cancel(&mut self, target: Target) {
        let Some(mut running) = self.running.remove(&target) else { return };
        self.targets.retain(|_, t| *t != target);
        for waiter in running.task.cancel(&mut self.app) {
            self.release(waiter, false);
        }
    }

    fn release(&mut self, id: u64, renewed: bool) {
        if let Some(running) = self.targets.get(&id).and_then(|t| self.running.get_mut(t)) {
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
        self.cancel(target);
        match start {
            Start::Now(value) => Ok(Answer::Now(value)),
            Start::Flow(flow) => {
                let id = self.next;
                self.next += 1;
                let mut task = Task::boxed(id, flow);
                let want = task.start(&mut self.app, store, now(store));
                self.targets.insert(id, target);
                self.running.insert(
                    target,
                    Running {
                        task,
                        source: source.into(),
                        held: None,
                        fresh: true,
                    },
                );
                self.answer(target, store, want, shape)
            }
        }
    }

    fn answer(&mut self, target: Target, store: &Store, want: Want, shape: impl Fn(&str, Reply) -> Result<Value, DataError>) -> Result<Answer, DataError> {
        let Some(running) = self.running.get_mut(&target) else {
            return Err(DataError::Unavailable("no call in flight".into()));
        };
        match want {
            Want::Send(request) => {
                running.held = None;
                running.fresh = true;
                Ok(Answer::Later(request))
            }
            Want::Hold => {
                running.held = Some(false);
                running.fresh = true;
                let id = running.task.id();
                let request = Request::continuation::<Holds>(id);
                Ok(Answer::Later(match running.task.deadline() {
                    Some(until) => request.wake((until - store.epoch_at_zero()).max(0.0) as u64),
                    None => request,
                }))
            }
            Want::Done(reply) => {
                let running = self.running.remove(&target).expect("running");
                self.targets.remove(&running.task.id());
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
        let Some(running) = self.running.get_mut(&target) else {
            return Err(DataError::Unavailable("no call in flight".into()));
        };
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
        self.answer(target, store, want, shape)
    }

    pub fn dispatch(&mut self, token: u64) -> Dispatch {
        match self.targets.get(&token).and_then(|t| self.running.get(t)) {
            Some(running) if running.held.is_some() => Dispatch::Held,
            _ => Dispatch::Missing,
        }
    }

    pub fn released(&mut self, store: &Store) -> Vec<(u64, Dispatch)> {
        let now = now(store);
        let app = &self.app;
        self.running
            .values_mut()
            .filter(|r| r.held == Some(false) && r.task.ready(app, now))
            .map(|r| {
                r.held = Some(true);
                (r.task.id(), Dispatch::Again)
            })
            .collect()
    }

    pub fn discard(&mut self, token: u64) {
        if let Some(target) = self.targets.get(&token).copied() {
            self.cancel(target);
        }
    }

    pub fn forgotten(&mut self, in_flight: &[InFlight<'_>], kept: impl Fn(&Target) -> bool) {
        let gone: Vec<Target> = self
            .running
            .iter()
            .filter(|(t, r)| !r.fresh && !kept(t) && !in_flight.iter().any(|f| f.target == **t))
            .map(|(t, _)| *t)
            .collect();
        self.running.values_mut().for_each(|r| r.fresh = false);
        for target in gone {
            self.cancel(target);
        }
    }
}
