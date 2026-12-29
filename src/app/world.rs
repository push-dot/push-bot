use std::collections::{BTreeMap, BTreeSet, VecDeque};

use exact_runner::{Outcome, Request, Store};
use serde_json::{json, Value};

use super::flow::{Flow, Reply};
use super::task::{Task, Want};
use crate::app::server_paths::assert_served;
use crate::app::App;
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::constants::EXPO_TOKEN_URL;
use crate::shared::testing::{body_of, reply, store};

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

#[derive(Clone)]
enum Work {
    Http(Request),
    Stream(Request),
    Hold,
    Again,
}

pub struct Call {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

fn removed_pick(request: &Request) -> Option<String> {
    let call: Value = serde_json::from_slice(&request.body).ok()?;
    let path = call["path"].as_str()?;
    let name = path.strip_prefix("app:/tmp/picked/")?;
    let ours = name.starts_with("upload-") || name.starts_with("cover-");
    (call["op"] == "deleteTemp" && !ours).then(|| path.to_string())
}

const ROOTS: [&str; 3] = ["app:/data", "app:/cache", "app:/tmp"];

fn above(path: &str) -> impl Iterator<Item = String> + '_ {
    path.match_indices('/').skip(1).map(|(at, _)| path[..at].to_string())
}

pub fn keep_folders<'a>(folders: &mut BTreeSet<String>, files: impl Iterator<Item = &'a String>) {
    folders.extend(ROOTS.map(String::from));
    for file in files {
        folders.extend(above(file));
    }
}

pub fn folder_op(folders: &mut BTreeSet<String>, op: &Value) -> Option<Value> {
    let path = op["args"]["path"].as_str().unwrap_or_default();
    let target = match op["op"].as_str() {
        Some("fs.mkdir") => {
            folders.extend(above(path));
            folders.insert(path.into());
            return None;
        }
        Some("fs.rm") => {
            folders.retain(|folder| ROOTS.contains(&folder.as_str()) || (folder != path && !folder.starts_with(&format!("{path}/"))));
            return None;
        }
        Some("fs.atomicWriteFile" | "fs.writeFile" | "fs.appendFile") => path,
        Some("fs.copyFile") => op["args"]["destination"].as_str().unwrap_or_default(),
        _ => return None,
    };
    let parent = target.rsplit_once('/').map_or("", |(parent, _)| parent);
    (!folders.contains(parent)).then(|| json!({ "error": "ENOENT" }))
}

pub struct World {
    pub app: App,
    pub store: Store,
    pub files: BTreeMap<String, ()>,
    folders: BTreeSet<String>,
    pub stored: BTreeMap<String, Vec<u8>>,
    pub calls: Vec<Call>,
    pub now: f64,
    pub route: Route,
    pub expo: Expo,
    pub hold: Box<dyn FnMut(usize) -> bool>,
    pub native: Box<dyn FnMut(&Request) -> Option<Outcome>>,
    pub lane: Lane,
    tasks: Vec<Option<Task>>,
    sent: Vec<(u64, Work, Option<usize>)>,
    pub done: BTreeMap<u64, Reply>,
    pub emitted: BTreeMap<u64, Vec<Reply>>,
    streams: BTreeMap<u64, VecDeque<Outcome>>,
    pub removed_picks: Vec<String>,
}

pub fn no_store(request: &Request) -> Option<Outcome> {
    let call: Value = serde_json::from_slice(&request.body).unwrap_or_default();
    let reply = match call["source"].as_str() {
        Some("purchasesStatus") => json!({ "android": null, "apple": null, "available": false, "canMakePayments": false, "store": "none", "storefront": null }),
        _ => json!({ "error": "NotSupportedError" }),
    };
    Some(reply_value(reply))
}

fn reply_value(body: Value) -> Outcome {
    Outcome::Response(exact_runner::Response {
        status: 200,
        headers: vec![],
        body: body.to_string().into_bytes(),
    })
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
        let mut app = App::new(
            BASE,
            move |_| {
                keys += 1;
                format!("key-{keys}")
            },
            crate::shared::infra::expo::Expo {
                project_id: "p1".into(),
                development: true,
            },
        );
        app.set_language("ko");
        World {
            app,
            store: store(&kept),
            files: BTreeMap::new(),
            folders: BTreeSet::new(),
            stored: BTreeMap::new(),
            calls: vec![],
            now: NOW,
            route: Box::new(route),
            expo: Box::new(|s| Some(Ok(format!("ExponentPushToken[{}]", s["apple"]["deviceToken"].as_str().unwrap_or_default())))),
            hold: Box::new(|_| false),
            native: Box::new(no_store),
            tasks: vec![],
            lane: Lane::Free,
            sent: vec![],
            done: BTreeMap::new(),
            emitted: BTreeMap::new(),
            streams: BTreeMap::new(),
            removed_picks: vec![],
        }
    }

    pub fn paths(&self) -> Vec<String> {
        self.calls.iter().map(|c| format!("{} {}", c.method, c.path)).collect()
    }

    pub fn spawn(&mut self, flow: impl Flow + 'static) -> u64 {
        self.spawn_boxed(Box::new(flow))
    }

    pub fn spawn_boxed(&mut self, flow: Box<dyn Flow>) -> u64 {
        self.spawn_task(|id| Task::boxed(id, flow))
    }

    pub fn spawn_task(&mut self, task: impl FnOnce(u64) -> Task) -> u64 {
        let id = self.tasks.len() as u64;
        self.tasks.push(Some(task(id)));
        self.with(id, |task, app, store, now| task.start(app, store, now));
        id
    }

    pub fn run(&mut self, flow: impl Flow + 'static) -> Reply {
        let id = self.spawn(flow);
        self.settle();
        self.done.remove(&id).expect("the flow finished")
    }

    fn want(&mut self, id: u64, want: Want) {
        match &want {
            Want::Send(request) | Want::Stream(request) => assert_served(request),
            Want::Many(requests) => requests.iter().for_each(assert_served),
            _ => {}
        }
        match want {
            Want::Send(request) => self.sent.push((id, Work::Http(request), None)),
            Want::Stream(request) => {
                self.calls.push(Call {
                    method: request.method.clone(),
                    path: request.url.replace(BASE, ""),
                    headers: request.headers.clone(),
                    body: body_of(&request),
                });
                self.sent.push((id, Work::Stream(request), Some(self.calls.len() - 1)));
            }
            Want::Emit(reply) => self.emitted.entry(id).or_default().push(reply),
            Want::Many(requests) => self.sent.extend(requests.into_iter().map(|r| (id, Work::Http(r), None))),
            Want::Pending | Want::Hold => {}
            Want::Done(reply) => {
                self.tasks[id as usize] = None;
                self.done.insert(id, reply);
            }
        }
    }

    fn with(&mut self, id: u64, call: impl FnOnce(&mut Task, &mut App, &mut Store, f64) -> Want) {
        if let Some(mut task) = self.tasks[id as usize].take() {
            let want = call(&mut task, &mut self.app, &mut self.store, self.now);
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
        keep_folders(&mut self.folders, self.files.keys().chain(self.stored.keys()));
        if let Some(refused) = folder_op(&mut self.folders, &op) {
            return Outcome::Storage(refused.to_string().into_bytes());
        }
        let reply = match op["op"].as_str() {
            Some("fs.readdir") => {
                let mut names: Vec<String> = self
                    .files
                    .keys()
                    .chain(self.stored.keys())
                    .filter_map(|f| f.strip_prefix(&format!("{path}/")).and_then(|rest| rest.split('/').next()).map(str::to_string))
                    .collect();
                names.sort();
                names.dedup();
                json!(names)
            }
            Some("fs.stat") => match self.stored.get(&path) {
                Some(bytes) => json!({ "size": bytes.len(), "isFile": true }),
                None => json!({ "error": "filesystem: No such file or directory (os error 2)" }),
            },
            Some("fs.readFile") => match self.stored.get(&path) {
                Some(bytes) => json!({ "base64": exact_runner::agent::base64(bytes) }),
                None => json!({ "error": "ENOENT" }),
            },
            Some("fs.atomicWriteFile") | Some("fs.writeFile") | Some("fs.appendFile") => {
                let bytes = match op["args"]["bytes"].as_array() {
                    Some(bytes) => bytes.iter().filter_map(Value::as_u64).map(|byte| byte as u8).collect(),
                    None => op["args"]["text"].as_str().unwrap_or_default().as_bytes().to_vec(),
                };
                let entry = self.stored.entry(path.clone()).or_default();
                if op["op"].as_str() == Some("fs.appendFile") {
                    entry.extend(bytes);
                } else {
                    *entry = bytes;
                }
                Value::Null
            }
            Some("fs.mkdir") => Value::Null,
            Some("fs.rm") => {
                let prefix = format!("{path}/");
                self.files.retain(|name, _| name != &path && !name.starts_with(&prefix));
                self.stored.retain(|name, _| name != &path && !name.starts_with(&prefix));
                Value::Null
            }
            Some("fs.copyFile") => {
                let destination = op["args"]["destination"].as_str().unwrap_or_default().to_string();
                match self.stored.get(&path).cloned() {
                    Some(bytes) => {
                        self.stored.insert(destination, bytes);
                        Value::Null
                    }
                    None => json!({ "error": "ENOENT" }),
                }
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
            for waiter in task.cancel(&mut self.app) {
                self.release(waiter, false, None);
            }
        }
        self.sent.retain(|(t, _, _)| *t != id);
    }

    pub fn deliver(&mut self, id: u64, outcome: Outcome) {
        self.streams.entry(id).or_default().push_back(outcome);
    }

    pub fn streaming(&self, id: u64) -> bool {
        self.sent.iter().any(|(t, w, _)| *t == id && matches!(w, Work::Stream(_)))
    }

    fn release(&mut self, id: u64, renewed: bool, failure: Option<ApiFailure>) {
        if let Some(task) = self.tasks[id as usize].as_mut() {
            task.release(renewed, failure);
        }
    }

    fn outcome(&mut self, i: usize) -> Option<Outcome> {
        let (id, work, seen) = self.sent[i].clone();
        match work {
            Work::Hold => None,
            Work::Stream(_) => self.streams.get_mut(&id).and_then(VecDeque::pop_front),
            Work::Again => Some(exact_runner::Dispatch::again_outcome()),
            Work::Http(request) if request.storage.is_some() => Some(self.storage(&request)),
            Work::Http(request) if request.url == exact_runner::NATIVE_URL => match removed_pick(&request) {
                Some(path) => {
                    self.removed_picks.push(path);
                    Some(Outcome::Response(exact_runner::Response {
                        status: 200,
                        headers: vec![],
                        body: br#"{"ok":true}"#.to_vec(),
                    }))
                }
                None => (self.native)(&request),
            },
            Work::Http(request) if request.url == EXPO_TOKEN_URL => {
                let subscription = json!({ "apple": { "deviceToken": body_of(&request)["deviceToken"] } });
                (self.expo)(&subscription).map(|token| match token {
                    Ok(token) => reply(200, json!({ "data": { "expoPushToken": token } })),
                    Err(message) => reply(500, json!(message)),
                })
            }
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
                (self.route)(&request)
            }
        }
    }

    fn in_lane(work: &Work) -> bool {
        !matches!(work, Work::Stream(_)) && !matches!(work, Work::Http(r) if r.http != exact_runner::HttpScheduling::Ordered)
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
                Some(_) if matches!(work, Work::Again) => {
                    self.sent.remove(i);
                    self.with(id, |task, app, store, now| task.again(app, store, now));
                    return true;
                }
                Some(outcome) => {
                    let fetch = match &work {
                        Work::Http(request) | Work::Stream(request) => request.fetch,
                        _ => None,
                    };
                    if !(matches!(work, Work::Stream(_)) && matches!(outcome, Outcome::Message(_))) {
                        self.sent.remove(i);
                    }
                    let mut others = crate::features::auth::Landed::default();
                    self.with(id, |task, app, store, now| {
                        let (want, landed) = task.landed_fetch(app, store, now, fetch, outcome);
                        others = landed;
                        want
                    });
                    for other in others.waiters {
                        self.release(other, others.renewed, others.failure.clone());
                    }
                    return true;
                }
            }
        }
        let mut queued = false;
        for id in 0..self.tasks.len() as u64 {
            let ready = self.tasks[id as usize].as_ref().is_some_and(|t| t.ready(&self.app, self.now));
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
