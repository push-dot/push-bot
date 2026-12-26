use super::{failure_code, make_dir, write, Action, Park, StepKind, FILE};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::Access;
use exact_runner::Store;
use serde_json::json;

pub struct Tracked<F, P> {
    inner: F,
    kind: StepKind,
    started: bool,
    tracking: bool,
    phase: Phase,
    parked: Option<P>,
    wiped: Option<u64>,
}

#[derive(Debug)]
enum Phase {
    Run,
    FlushLoad,
    FlushDir,
    FlushWrite,
    Clear,
}

impl<F, P: Park> Tracked<F, P> {
    pub fn new(inner: F, kind: StepKind) -> Tracked<F, P> {
        Tracked {
            inner,
            kind,
            started: false,
            tracking: false,
            phase: Phase::Run,
            parked: None,
            wiped: None,
        }
    }
}

impl<F: Flow, P: Park> Tracked<F, P> {
    fn write_need(&mut self, app: &mut App) -> Next {
        let text = app.startup.to_json().to_string();
        app.startup.dirty = false;
        write(FILE, text)
    }

    fn open(&mut self, app: &mut App, now: f64) {
        let version = app.version.clone();
        let build = app.build.clone();
        app.startup.begin(&version, &build, now);
        self.tracking = app.startup.start_step(self.kind.name(), now);
    }

    fn start_flush(&mut self, app: &mut App) -> Next {
        if app.startup.loaded {
            self.phase = Phase::FlushDir;
            make_dir()
        } else {
            self.phase = Phase::FlushLoad;
            Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
        }
    }

    fn follow(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let at_once = matches!(got, Got::Start);
        match self.inner.step(app, store, now, got) {
            Next::Done(reply @ Reply::Access(Ok(Access { unconfirmed: true, .. }))) if at_once => Next::Done(reply),
            Next::Done(reply) if self.tracking => {
                let coded = match self.kind {
                    StepKind::Access => {
                        let code = match &reply {
                            Reply::Access(Ok(access)) => {
                                app.startup.access_kind = Some(access.kind);
                                access.unconfirmed.then(|| "network".into())
                            }
                            Reply::Access(Err(failure)) => Some(failure_code(failure)),
                            _ => Some("error".into()),
                        };
                        let coded = code.is_some();
                        app.startup.end_step("access", now, code);
                        coded
                    }
                    StepKind::Me => {
                        let code = match &reply {
                            Reply::Answer(Ok(_)) => None,
                            Reply::Answer(Err(failure)) => Some(failure_code(failure)),
                            _ => Some("error".into()),
                        };
                        let coded = code.is_some();
                        app.startup.end_step("me", now, code);
                        coded
                    }
                    StepKind::Push => {
                        let code = app.startup.push_error.take();
                        let coded = code.is_some();
                        app.startup.end_step("push", now, code);
                        coded
                    }
                };
                let action = app.startup.action();
                self.after(app, reply, action, coded)
            }
            next => next,
        }
    }

    fn after(&mut self, app: &mut App, reply: Reply, action: Action, coded: bool) -> Next {
        if action == Action::Write && coded {
            if let Some(parked) = P::park(&reply) {
                self.parked = Some(parked);
                return self.start_flush(app);
            }
        }
        if action == Action::Write {
            app.startup.owed = Some(Action::Write);
            return Next::Done(reply);
        }
        if action != Action::Clear {
            return Next::Done(reply);
        }
        let Some(parked) = P::park(&reply) else {
            return Next::Done(reply);
        };
        self.parked = Some(parked);
        app.startup.clear_memory();
        self.phase = Phase::Clear;
        Next::Need(Need::Storage("fs.rm", json!({ "path": FILE })))
    }
}

impl<F: Flow, P: Park> Flow for Tracked<F, P> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, Phase::FlushLoad | Phase::FlushDir) && wiped != app.startup.wiped {
            self.phase = Phase::Run;
            self.open(app, now);
            return self.follow(app, store, now, Got::Start);
        }
        match &mut self.phase {
            Phase::Run => {
                if !self.started {
                    self.started = true;
                    if app.startup.owed.take() == Some(Action::Write) {
                        return self.start_flush(app);
                    }
                    self.open(app, now);
                }
                self.follow(app, store, now, got)
            }
            Phase::FlushLoad => {
                if let Got::Storage(stored) = got {
                    app.startup.load_stored(stored);
                }
                self.phase = Phase::FlushDir;
                make_dir()
            }
            Phase::FlushDir => {
                self.phase = Phase::FlushWrite;
                self.write_need(app)
            }
            Phase::FlushWrite => {
                self.phase = Phase::Run;
                if let Some(parked) = self.parked.take() {
                    return Next::Done(parked.rebuild());
                }
                self.open(app, now);
                self.follow(app, store, now, Got::Start)
            }
            Phase::Clear => {
                let parked = self.parked.take().expect("a reply waits for the diagnostics write");
                Next::Done(parked.rebuild())
            }
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}
