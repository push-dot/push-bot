use super::{make_dir, write, Park, ValuePark, FILE};
use crate::app::flow::{Flow, Got, Need, Next};
use crate::app::App;
use exact_runner::Store;
use serde_json::json;

pub struct DropLog<F> {
    inner: F,
    phase: DropPhase,
    parked: Option<ValuePark>,
    wiped: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropPhase {
    Run,
    Load,
    MakeDir,
    Write,
}

impl<F> DropLog<F> {
    pub fn new(inner: F) -> DropLog<F> {
        DropLog {
            inner,
            phase: DropPhase::Run,
            parked: None,
            wiped: None,
        }
    }

    fn flush(app: &mut App) -> Next {
        let text = app.startup.to_json().to_string();
        app.startup.dirty = false;
        write(FILE, text)
    }
}

impl<F: Flow> Flow for DropLog<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, DropPhase::Load | DropPhase::MakeDir) && wiped != app.startup.wiped {
            return Next::Done(self.parked.take().expect("a reply waits for the drop log write").rebuild());
        }
        match self.phase {
            DropPhase::Run => match self.inner.step(app, store, now, got) {
                Next::Done(reply) => {
                    if !app.startup.dirty || app.startup.drops.is_empty() || wiped != app.startup.wiped {
                        return Next::Done(reply);
                    }
                    let Some(parked) = ValuePark::park(&reply) else {
                        return Next::Done(reply);
                    };
                    self.parked = Some(parked);
                    if app.startup.loaded {
                        self.phase = DropPhase::MakeDir;
                        make_dir()
                    } else {
                        self.phase = DropPhase::Load;
                        Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
                    }
                }
                next => next,
            },
            DropPhase::Load => {
                if let Got::Storage(stored) = got {
                    app.startup.load_stored(stored);
                }
                self.phase = DropPhase::MakeDir;
                make_dir()
            }
            DropPhase::MakeDir => {
                self.phase = DropPhase::Write;
                Self::flush(app)
            }
            DropPhase::Write => {
                if let Got::Storage(Err(_)) = got {
                    app.startup.dirty = true;
                }
                Next::Done(self.parked.take().expect("a reply waits for the drop log write").rebuild())
            }
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}

struct SendPark {
    park: ValuePark,
    emit: bool,
}

pub struct SendLog<F> {
    inner: F,
    phase: SendPhase,
    parked: Option<SendPark>,
    wiped: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SendPhase {
    Run,
    Load,
    MakeDir,
    Write,
}

impl<F> SendLog<F> {
    pub fn new(inner: F) -> SendLog<F> {
        SendLog {
            inner,
            phase: SendPhase::Run,
            parked: None,
            wiped: None,
        }
    }

    fn write_need(app: &mut App) -> Next {
        let text = app.startup.to_json().to_string();
        app.startup.send_dirty = false;
        write(FILE, text)
    }

    fn answer(&mut self) -> Next {
        self.phase = SendPhase::Run;
        let parked = self.parked.take().expect("a reply waits for the send log write");
        let reply = parked.park.rebuild();
        if parked.emit {
            Next::Emit(reply)
        } else {
            Next::Done(reply)
        }
    }
}

impl<F: Flow> Flow for SendLog<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let wiped = *self.wiped.get_or_insert(app.startup.wiped);
        if matches!(self.phase, SendPhase::Load | SendPhase::MakeDir) && wiped != app.startup.wiped {
            return self.answer();
        }
        match self.phase {
            SendPhase::Run => {
                let streaming = matches!(got, Got::Message(_));
                let next = self.inner.step(app, store, now, got);
                if streaming || !app.startup.send_dirty || wiped != app.startup.wiped {
                    return next;
                }
                let (reply, emit) = match next {
                    Next::Need(_) => return next,
                    Next::Emit(reply) => (reply, true),
                    Next::Done(reply) | Next::Halt(reply) => (reply, false),
                };
                let Some(park) = ValuePark::park(&reply) else {
                    return Next::Done(reply);
                };
                self.parked = Some(SendPark { park, emit });
                if app.startup.loaded {
                    self.phase = SendPhase::MakeDir;
                    make_dir()
                } else {
                    self.phase = SendPhase::Load;
                    Next::Need(Need::Storage("fs.readFile", json!({ "path": FILE })))
                }
            }
            SendPhase::Load => {
                if let Got::Storage(stored) = got {
                    app.startup.load_stored(stored);
                }
                self.phase = SendPhase::MakeDir;
                make_dir()
            }
            SendPhase::MakeDir => {
                self.phase = SendPhase::Write;
                Self::write_need(app)
            }
            SendPhase::Write => {
                if let Got::Storage(Err(_)) = got {
                    app.startup.send_dirty = true;
                }
                self.answer()
            }
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}
