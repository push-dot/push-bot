use std::collections::BTreeMap;

use exact_runner::{Outcome, Request, Store};
use serde_json::{json, Value};

use super::flow::{Flow, Reply};
use super::task::{Task, Want};
use super::Auth;
use crate::testing::{body_of, store};

pub const BASE: &str = "https://api.test/api/v1";
pub const NOW: f64 = 1_000_000.0;

pub type Route = Box<dyn FnMut(&Request) -> Option<Outcome>>;
pub type Expo = Box<dyn FnMut(&Value) -> Option<Result<String, String>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Free,
    Ordered,
    HoldsInLane,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
enum Work {
    Http(Request),
    Expo(Value),
    Hold,
    Again,
}

pub struct Call {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

pub struct World {
    pub auth: Auth,
    pub store: Store,
    pub files: BTreeMap<String, ()>,
    pub calls: Vec<Call>,
    pub now: f64,
    pub route: Route,
    pub expo: Expo,
    pub hold: Box<dyn FnMut(usize) -> bool>,
    pub lane: Lane,
    tasks: Vec<Option<Task>>,
    sent: Vec<(u64, Work, Option<usize>)>,
    pub done: BTreeMap<u64, Reply>,
}

pub fn signed_in() -> Vec<(&'static str, String)> {
    vec![(
        "session",
        json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": NOW + 600_000.0 }).to_string(),
    )]
}

impl World {
    pub fn new(secrets: &[(&str, String)], route: impl FnMut(&Request) -> Option<Outcome> + 'static) -> World {
        let kept: Vec<(&str, &str)> = secrets.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let mut keys = 0;
        World {
            auth: Auth::new(BASE, move || {
                keys += 1;
                format!("key-{keys}")
            }),
            store: store(&kept),
            files: BTreeMap::new(),
            calls: vec![],
            now: NOW,
            route: Box::new(route),
            expo: Box::new(|s| Some(Ok(format!("ExponentPushToken[{}]", s["apple"]["deviceToken"].as_str().unwrap_or_default())))),
            hold: Box::new(|_| false),
            tasks: vec![],
            lane: Lane::Free,
            sent: vec![],
            done: BTreeMap::new(),
        }
    }

    pub fn paths(&self) -> Vec<String> {
        self.calls.iter().map(|c| format!("{} {}", c.method, c.path)).collect()
    }

    pub fn spawn(&mut self, flow: impl Flow + 'static) -> u64 {
        let id = self.tasks.len() as u64;
        self.tasks.push(Some(Task::new(id, flow)));
        self.with(id, |task, auth, store, now| task.start(auth, store, now));
        id
    }

    pub fn run(&mut self, flow: impl Flow + 'static) -> Reply {
        let id = self.spawn(flow);
        self.settle();
        self.done.remove(&id).expect("the flow finished")
    }

    fn want(&mut self, id: u64, want: Want) {
        match want {
            Want::Send(request) => self.sent.push((id, Work::Http(request), None)),
            Want::ExpoToken(subscription) => self.sent.push((id, Work::Expo(subscription), None)),
            Want::Hold => {}
            Want::Done(reply) => {
                self.tasks[id as usize] = None;
                self.done.insert(id, reply);
            }
        }
    }

    fn with(&mut self, id: u64, call: impl FnOnce(&mut Task, &mut Auth, &mut Store, f64) -> Want) {
        if let Some(mut task) = self.tasks[id as usize].take() {
            let want = call(&mut task, &mut self.auth, &mut self.store, self.now);
            if self.lane == Lane::HoldsInLane && task.holding() && !self.sent.iter().any(|(t, w, _)| *t == id && matches!(w, Work::Hold)) {
                self.sent.push((id, Work::Hold, None));
            }
            self.tasks[id as usize] = Some(task);
            self.want(id, want);
        }
    }

    fn storage(&mut self, request: &Request) -> Outcome {
        let op: Value = serde_json::from_slice(request.storage.as_deref().unwrap_or_default()).unwrap_or_default();
        let path = op["args"]["path"].as_str().unwrap_or_default().to_string();
        let reply = match op["op"].as_str() {
            Some("fs.readdir") => {
                let mut names: Vec<String> = self
                    .files
                    .keys()
                    .filter_map(|f| f.strip_prefix(&format!("{path}/")).and_then(|rest| rest.split('/').next()).map(str::to_string))
                    .collect();
                names.dedup();
                json!(names)
            }
            _ => {
                self.files.remove(&path);
                Value::Null
            }
        };
        Outcome::Storage(reply.to_string().into_bytes())
    }

    pub fn abandon(&mut self, id: u64) {
        if let Some(mut task) = self.tasks[id as usize].take() {
            for waiter in task.cancel(&mut self.auth) {
                self.release(waiter, false);
            }
        }
        self.sent.retain(|(t, _, _)| *t != id);
    }

    fn release(&mut self, id: u64, renewed: bool) {
        if let Some(task) = self.tasks[id as usize].as_mut() {
            task.release(renewed);
        }
    }

    fn outcome(&mut self, i: usize) -> Option<Result<Outcome, Result<String, String>>> {
        let (id, work, seen) = self.sent[i].clone();
        match work {
            Work::Hold => None,
            Work::Again => Some(Ok(exact_runner::Dispatch::again_outcome())),
            Work::Expo(subscription) => (self.expo)(&subscription).map(Err),
            Work::Http(request) if request.storage.is_some() => Some(Ok(self.storage(&request))),
            Work::Http(request) => {
                if seen.is_none() {
                    self.calls.push(Call {
                        method: request.method.clone(),
                        path: request.url.replace(BASE, ""),
                        headers: request.headers.clone(),
                        body: body_of(&request),
                    });
                    self.sent[i] = (id, Work::Http(request.clone()), Some(self.calls.len() - 1));
                }
                if self.sent[i].2.is_some_and(|call| (self.hold)(call)) {
                    return None;
                }
                (self.route)(&request).map(Ok)
            }
        }
    }

    fn in_lane(work: &Work) -> bool {
        !matches!(work, Work::Http(r) if r.http != exact_runner::HttpScheduling::Ordered)
    }

    fn open(&self) -> Vec<usize> {
        let mut open = vec![];
        let mut lane_taken = false;
        for (i, (_, work, _)) in self.sent.iter().enumerate() {
            if self.lane == Lane::Free || !World::in_lane(work) {
                open.push(i);
            } else if !lane_taken {
                open.push(i);
                lane_taken = true;
            }
        }
        open
    }

    fn step(&mut self) -> bool {
        self.sent
            .retain(|(id, work, _)| !matches!(work, Work::Hold) || self.tasks[*id as usize].as_ref().is_some_and(Task::holding));
        for i in self.open() {
            let (id, work, _) = self.sent[i].clone();
            match self.outcome(i) {
                None => {}
                Some(Err(token)) => {
                    self.sent.remove(i);
                    self.with(id, |task, auth, store, now| task.token(auth, store, now, token));
                    return true;
                }
                Some(Ok(_)) if matches!(work, Work::Again) => {
                    self.sent.remove(i);
                    self.with(id, |task, auth, store, now| task.again(auth, store, now));
                    return true;
                }
                Some(Ok(outcome)) => {
                    self.sent.remove(i);
                    let mut others = crate::auth::refresher::Landed::default();
                    self.with(id, |task, auth, store, now| {
                        let (want, landed) = task.landed(auth, store, now, outcome);
                        others = landed;
                        want
                    });
                    for other in others.waiters {
                        self.release(other, others.renewed);
                    }
                    return true;
                }
            }
        }
        let mut queued = false;
        for id in 0..self.tasks.len() as u64 {
            let ready = self.tasks[id as usize].as_ref().is_some_and(|t| t.ready(&self.auth, self.now));
            if ready && !self.sent.iter().any(|(t, w, _)| *t == id && matches!(w, Work::Again)) {
                self.sent.push((id, Work::Again, None));
                queued = true;
            }
        }
        queued
    }

    pub fn settle(&mut self) {
        for _ in 0..10_000 {
            if !self.step() {
                return;
            }
        }
        panic!("the world keeps stepping: {:?}", self.paths());
    }

    pub fn advance(&mut self, ms: f64) {
        self.now += ms;
        self.settle();
    }
}
