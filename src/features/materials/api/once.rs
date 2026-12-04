use exact_runner::Store;
use serde_json::Value;

use super::fetchers::Request;
use crate::app::App;
use crate::shared::api::errors::ApiFailure;
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::shapes::ContractValue;

type Then = Box<dyn FnOnce(&mut App, &Store, f64, Result<Option<Value>, ApiFailure>) -> Reply + Send>;

pub struct Once {
    ask: Option<Need>,
    then: Option<Then>,
}

pub fn answer(v: impl ContractValue) -> Reply {
    Reply::Answer(Ok(v.to_value()))
}

pub fn now(v: impl ContractValue + Send + 'static) -> Once {
    Once {
        ask: None,
        then: Some(Box::new(move |_, _, _, _| answer(v))),
    }
}

impl Once {
    pub fn with(then: impl FnOnce(&mut App) -> Reply + Send + 'static) -> Once {
        Once {
            ask: None,
            then: Some(Box::new(move |app, _, _, _| then(app))),
        }
    }

    pub fn refused(failure: ApiFailure) -> Once {
        Once {
            ask: None,
            then: Some(Box::new(move |_, _, _, _| Reply::Answer(Err(failure)))),
        }
    }
}

pub fn call((method, path, options): Request, then: impl FnOnce(&mut App, &Store, f64, Result<Option<Value>, ApiFailure>) -> Reply + Send + 'static) -> Once {
    Once {
        ask: Some(Need::Api(method, path, options)),
        then: Some(Box::new(then)),
    }
}

pub fn send(request: Request, then: impl FnOnce(Result<Option<Value>, ApiFailure>) -> Reply + Send + 'static) -> Once {
    call(request, move |_, _, _, got| then(got))
}

impl Flow for Once {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            if let Some(ask) = self.ask.take() {
                return Next::Need(ask);
            }
            return Next::Done((self.then.take().expect("answered once"))(app, store, now, Ok(None)));
        }
        Next::Done((self.then.take().expect("answered once"))(app, store, now, data_of(got)))
    }
}
