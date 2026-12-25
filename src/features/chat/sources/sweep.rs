use exact_runner::{Request, Store};
use serde_json::json;

use super::owned::ChatFlow;
use crate::app::flow::{Got, Need, Next};
use crate::app::App;

pub fn next_delete(app: &mut App) -> Option<Next> {
    let path = app.library().stage.leftover.pop().or_else(|| app.chat().sessions.take_orphan())?;
    Some(Next::Need(Need::Native(Request::native(
        json!({ "op": "deleteTemp", "path": path }).to_string().into_bytes(),
    ))))
}

pub struct Sweep<F> {
    flow: F,
    swept: bool,
}

impl<F: ChatFlow> Sweep<F> {
    pub fn before(flow: F) -> Sweep<F> {
        Sweep { flow, swept: false }
    }
}

impl<F: ChatFlow> ChatFlow for Sweep<F> {
    fn bot(&self) -> Option<&str> {
        self.flow.bot()
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        self.flow.stale(app, now)
    }

    fn again(&mut self, app: &mut App, now: f64) -> Option<Next> {
        self.flow.again(app, now)
    }

    fn cancel(&mut self, app: &mut App) {
        self.flow.cancel(app)
    }

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if self.swept {
            return self.flow.step(app, store, now, got);
        }
        next_delete(app).unwrap_or_else(|| {
            self.swept = true;
            self.flow.step(app, store, now, Got::Start)
        })
    }
}
