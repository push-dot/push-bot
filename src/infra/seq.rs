use exact_runner::Store;

use super::flow::{Flow, Got, Next};
use crate::app::App;

pub struct Then {
    first: Option<Box<dyn Flow>>,
    then: Box<dyn Flow>,
}

impl Then {
    pub fn new(first: impl Flow + 'static, then: impl Flow + 'static) -> Then {
        Then {
            first: Some(Box::new(first)),
            then: Box::new(then),
        }
    }
}

impl Flow for Then {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if let Some(first) = self.first.as_mut() {
            match first.step(app, store, now, got) {
                Next::Done(_) => self.first = None,
                need => return need,
            }
            return self.then.step(app, store, now, Got::Start);
        }
        self.then.step(app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        if let Some(first) = self.first.as_mut() {
            first.cancel(app);
        }
        self.then.cancel(app);
    }
}
