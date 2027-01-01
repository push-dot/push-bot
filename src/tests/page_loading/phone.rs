use super::*;

impl Phone {
    pub fn start(store: Saved, files: Saved) -> Phone {
        let snapshot = store.clone().into_iter().collect();
        let mut r = Runner::boot_stored(plan(), PushBot::default(), Kernel::with_monospace(), snapshot, Default::default(), "/").expect("the app boots");
        r.set_module_target("ios");
        r.data_ready().expect("the data module is ready");
        Phone {
            r,
            jobs: vec![],
            now: 0.0,
            log: vec![],
            files,
            store,
            silent: false,
            unknown: BTreeSet::new(),
            held_too_long: vec![],
        }
    }

    pub fn take(&mut self) {
        for write in self.r.take_store_writes() {
            match write.value {
                Some(value) => self.store.insert(write.name, value),
                None => self.store.remove(&write.name),
            };
        }
        for out in self.r.take_requests() {
            self.jobs.push(Job {
                out,
                state: State::Waiting,
                again: false,
                behind_phone_since: None,
            });
        }
        for (token, dispatch) in self.r.release_work() {
            if let Some(job) = self
                .jobs
                .iter_mut()
                .find(|j| j.state == State::Held && j.out.request.continuation == Some(token))
            {
                job.again = matches!(dispatch, Dispatch::Again);
                job.state = State::Waiting;
            }
        }
    }

    pub fn begin(&mut self) {
        loop {
            let busy = self
                .jobs
                .iter()
                .filter(|j| matches!(j.state, State::Running(_)) && j.out.request.is_plain_http())
                .count();
            let mut next = None;
            for at in 0..self.jobs.len() {
                if self.jobs[at].state != State::Waiting {
                    continue;
                }
                let own = class(&self.jobs[at].out);
                let blockers: Vec<bool> = self.jobs[..at]
                    .iter()
                    .filter(|b| !beside(&self.jobs[at]) && b.state != State::Held && !beside(b) && waits_for(own, class(&b.out)))
                    .map(is_http)
                    .collect();
                if !blockers.is_empty() {
                    if is_http(&self.jobs[at]) && blockers.iter().all(|http| !http) {
                        let now = self.now;
                        self.jobs[at].behind_phone_since.get_or_insert(now);
                    }
                } else if own != RequestClass::Read || busy < TOGETHER {
                    next = Some(at);
                    break;
                }
            }
            let Some(at) = next else { return };
            if let (Some(token), false) = (self.jobs[at].out.request.continuation, self.jobs[at].again) {
                match self.r.dispatch_work(token) {
                    Dispatch::Held => {
                        self.jobs[at].state = State::Held;
                        continue;
                    }
                    Dispatch::Again => self.jobs[at].again = true,
                    _ => {}
                }
            }
            let job = &self.jobs[at];
            let request = &job.out.request;
            let http = is_http(job);
            let what = if http {
                format!("{} {}", request.method, request.url.split("/api/v1").nth(1).unwrap_or(&request.url))
            } else if let Some(storage) = &request.storage {
                format!("file {}", String::from_utf8_lossy(storage).chars().take(90).collect::<String>())
            } else if request.continuation.is_some() {
                "again".into()
            } else {
                format!("phone {}", String::from_utf8_lossy(&request.body).chars().take(110).collect::<String>())
            };
            if job.behind_phone_since.is_some_and(|since| self.now - since > HELD_MS) {
                self.held_too_long.push(what.clone());
            }
            let takes = match (http, &request.storage) {
                (true, _) => READ_MS,
                (false, Some(_)) => FILE_MS,
                _ => PHONE_MS,
            };
            let end = if http && self.silent { f64::INFINITY } else { self.now + takes };
            self.log.push(Asked {
                ticket: format!("{:?}", job.out.ticket),
                start: self.now,
                end: f64::INFINITY,
                http,
                what,
            });
            self.jobs[at].state = State::Running(end);
        }
    }

    pub fn file(&mut self, body: &[u8]) -> Outcome {
        let op: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
        let path = op["args"]["path"].as_str().unwrap_or_default().to_string();
        let under = format!("{path}/");
        let reply = match op["op"].as_str() {
            Some("fs.readFile") => match self.files.get(&path) {
                Some(bytes) => json!({ "base64": exact_runner::agent::base64(bytes) }),
                None => json!({ "error": "ENOENT" }),
            },
            Some("fs.atomicWriteFile" | "fs.writeFile") => {
                self.files.insert(path, op["args"]["text"].as_str().unwrap_or_default().as_bytes().to_vec());
                serde_json::Value::Null
            }
            Some("fs.rm") => {
                self.files.retain(|name, _| name != &path && !name.starts_with(&under));
                serde_json::Value::Null
            }
            Some("fs.readdir") => {
                let names: BTreeSet<&str> = self.files.keys().filter_map(|name| name.strip_prefix(&under)?.split('/').next()).collect();
                json!(names)
            }
            _ => serde_json::Value::Null,
        };
        Outcome::Storage(reply.to_string().into_bytes())
    }

    pub fn land(&mut self) {
        while let Some(at) = self.jobs.iter().position(|j| matches!(j.state, State::Running(end) if end <= self.now)) {
            let job = self.jobs.remove(at);
            let ticket = format!("{:?}", job.out.ticket);
            if let Some(asked) = self.log.iter_mut().rev().find(|a| a.ticket == ticket && a.end.is_infinite()) {
                asked.end = self.now;
            }
            let request = &job.out.request;
            let outcome = if let Some(storage) = &request.storage {
                self.file(storage)
            } else if request.continuation.is_some() {
                Dispatch::again_outcome()
            } else if request.url.starts_with("http") {
                server::answered(&request.method, &request.url).unwrap_or_else(|| {
                    self.unknown.insert(format!("{} {}", request.method, request.url));
                    server::missing()
                })
            } else {
                Outcome::Response(Response {
                    status: 200,
                    headers: vec![],
                    body: br#"{"error":"NotSupportedError"}"#.to_vec(),
                })
            };
            let _ = self.r.fulfill(job.out.ticket, outcome);
            self.take();
        }
    }
    pub fn step(&mut self, until: f64) {
        self.take();
        self.begin();
        let job = self.jobs.iter().filter_map(|j| match j.state {
            State::Running(end) => Some(end),
            _ => None,
        });
        let next = job.chain(self.r.timer_due_ms()).fold(until, f64::min);
        self.now = next.max(self.now + 1.0).min(until);
        self.r.advance(self.now).expect("time passes");
        self.land();
    }

    pub fn run(&mut self, ms: f64) {
        let until = self.now + ms;
        while self.now < until {
            self.step(until);
        }
        self.take();
        self.begin();
    }

    pub fn settle(&mut self) {
        let limit = self.now + LIMIT_MS;
        let mut quiet_since = None;
        loop {
            self.take();
            self.begin();
            if self.jobs.iter().any(|j| j.state != State::Held) {
                quiet_since = None;
            } else if self.now - *quiet_since.get_or_insert(self.now) >= QUIET_MS {
                return;
            }
            if self.now >= limit {
                return;
            }
            self.step(quiet_since.map_or(limit, |since| limit.min(since + QUIET_MS)));
        }
    }

    pub fn shown(&self, id: &str) -> bool {
        !self.r.kernel().find_by_test_id(id).is_empty()
    }

    pub fn view(&self, id: &str) -> exact_kernel::ViewId {
        let key = self.r.kernel().find_by_test_id(id)[0];
        self.r.kernel().node_by_key(key).expect("a node").id
    }

    pub fn open(&mut self, path: &str) {
        let root = self.view("root");
        self.r.dispatch(root, Event::Navigate(path.into())).expect(A_PAGE_OPENS_BY);
    }

    pub fn tap(&mut self, id: &str) {
        let view = self.view(id);
        self.r.dispatch(view, Event::Press).expect("a press");
    }

    pub fn texts(&self) -> String {
        let kernel = self.r.kernel();
        let mut stack = kernel.roots();
        let mut texts = vec![];
        stack.reverse();
        while let Some(id) = stack.pop() {
            let Some(node) = kernel.node(id) else { continue };
            let text = node.read_runs().concat();
            if !text.is_empty() {
                texts.push(text);
            }
            stack.extend(node.children().into_iter().rev());
        }
        texts.join(" | ")
    }
}
