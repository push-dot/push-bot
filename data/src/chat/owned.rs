use exact_runner::Store;

use crate::app::App;
use crate::infra::flow::{Flow, Got, Next};

pub trait SessionFlow: Send {
    fn bot(&self) -> &str;

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next;

    fn stale(&mut self, app: &mut App, now: f64) -> Next;

    fn cancel(&mut self, _app: &mut App) {}
}

pub struct Owned<F> {
    epoch: u64,
    flow: F,
}

impl<F: SessionFlow> Owned<F> {
    pub fn new(flow: F) -> Owned<F> {
        Owned { epoch: 0, flow }
    }
}

impl<F: SessionFlow> Flow for Owned<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let sessions = &mut app.chat().sessions;
        if got == Got::Start {
            self.epoch = sessions.of(self.flow.bot()).epoch;
        } else if !sessions.is(self.flow.bot(), self.epoch) {
            return self.flow.stale(app, now);
        }
        self.flow.step(app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        self.flow.cancel(app)
    }
}
