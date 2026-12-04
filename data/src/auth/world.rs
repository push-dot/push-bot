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
    tasks: Vec<Option<Task>>,
    sent: Vec<(u64, Request, Option<usize>)>,
    asking: Vec<(u64, Value)>,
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
            sent: vec![],
            asking: vec![],
            done: BTreeMap::new(),
        }
    }

    pub fn paths(&self) -> Vec<String> {
        self.calls.iter().map(|c| format!("{} {}", c.method, c.path)).collect()
    }

    pub fn spawn(&mut self, flow: impl Flow + 'static) -> u64 {
        let id = self.tasks.len() as u64;
        let mut task = Task::new(id, flow);
        let want = task.start(&mut self.auth, &mut self.store, self.now);
        self.tasks.push(Some(task));
        self.want(id, want);
        id
    }

    pub fn run(&mut self, flow: impl Flow + 'static) -> Reply {
        let id = self.spawn(flow);
        self.settle();
        self.done.remove(&id).expect("the flow finished")
    }

    fn want(&mut self, id: u64, want: Want) {
        match want {
            Want::Send(request) => self.sent.push((id, request, None)),
            Want::ExpoToken(subscription) => self.asking.push((id, subscription)),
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

    fn step(&mut self) -> bool {
        for i in 0..self.sent.len() {
            let (id, request, seen) = self.sent[i].clone();
            if seen.is_none() && request.storage.is_none() {
                self.calls.push(Call {
                    method: request.method.clone(),
                    path: request.url.replace(BASE, ""),
                    headers: request.headers.clone(),
                    body: body_of(&request),
                });
                self.sent[i].2 = Some(self.calls.len() - 1);
            }
            let held = self.sent[i].2.is_some_and(|call| (self.hold)(call));
            let outcome = match (held, request.storage.is_some()) {
                (true, _) => None,
                (false, true) => Some(self.storage(&request)),
                (false, false) => (self.route)(&request),
            };
            if let Some(outcome) = outcome {
                self.sent.remove(i);
                let mut others = crate::auth::refresher::Landed::default();
                self.with(id, |task, auth, store, now| {
                    let (want, landed) = task.landed(auth, store, now, outcome);
                    others = landed;
                    want
                });
                for other in others.waiters {
                    self.with(other, |task, auth, store, now| task.released(auth, store, now, others.renewed));
                }
                return true;
            }
        }
        for i in 0..self.asking.len() {
            let (id, subscription) = self.asking[i].clone();
            if let Some(token) = (self.expo)(&subscription) {
                self.asking.remove(i);
                self.with(id, |task, auth, store, now| task.token(auth, store, now, token));
                return true;
            }
        }
        let before = self.done.len() + self.sent.len() + self.asking.len();
        for id in 0..self.tasks.len() as u64 {
            self.with(id, |task, auth, store, now| task.poll(auth, store, now));
        }
        self.done.len() + self.sent.len() + self.asking.len() != before
    }

    pub fn settle(&mut self) {
        while self.step() {}
    }

    pub fn advance(&mut self, ms: f64) {
        self.now += ms;
        self.settle();
    }
}
