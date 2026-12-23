use exact_runner::{DataError, Store, Value};

use crate::app::diagnostics::SendLog;
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::runtime::Start;
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::chat::constants::ACCOUNT_CHANGED;
use crate::shared::api::errors::failure_from;

pub trait ChatFlow: Send {
    fn bot(&self) -> Option<&str> {
        None
    }

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next;

    fn stale(&mut self, _app: &mut App, _now: f64) -> Next {
        Next::Done(Reply::Answer(Err(failure_from(401, None, ACCOUNT_CHANGED))))
    }

    fn cancel(&mut self, _app: &mut App) {}
}

impl ChatFlow for Steps {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        Flow::step(self, app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        Flow::cancel(self, app)
    }
}

struct Owned<F> {
    sign_in: u64,
    epoch: Option<u64>,
    flow: F,
}

impl<F: ChatFlow> Owned<F> {
    fn current(&self, app: &mut App) -> bool {
        let sign_in = app.auth.sessions.sign_in();
        let chat = app.chat();
        sign_in == self.sign_in && self.epoch.zip(self.flow.bot()).is_none_or(|(epoch, bot)| chat.sessions.is(bot, epoch))
    }
}

impl<F: ChatFlow> Flow for Owned<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            self.sign_in = app.auth.sessions.sign_in();
            let chat = app.chat();
            self.epoch = self.flow.bot().map(|bot| chat.sessions.of(bot).epoch);
        } else if !self.current(app) {
            return self.flow.stale(app, now);
        }
        self.flow.step(app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        self.flow.cancel(app)
    }
}

pub struct Started(Start);

impl From<Started> for Start {
    fn from(started: Started) -> Start {
        started.0
    }
}

pub fn owned(flow: impl ChatFlow + 'static) -> Option<Result<Started, DataError>> {
    Some(Ok(Started(Start::Flow(Box::new(Owned { sign_in: 0, epoch: None, flow })))))
}

pub fn logged(flow: impl ChatFlow + 'static) -> Option<Result<Started, DataError>> {
    Some(Ok(Started(Start::Flow(Box::new(SendLog::new(Owned { sign_in: 0, epoch: None, flow }))))))
}

pub fn plain(flow: impl ChatFlow + 'static) -> Option<Result<Started, DataError>> {
    owned(flow)
}

pub fn now(value: Value) -> Option<Result<Started, DataError>> {
    Some(Ok(Started(Start::Now(value))))
}
