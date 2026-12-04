use exact_runner::Store;
use serde_json::Value;

use crate::app::App;
use crate::domain::errors::ApiFailure;
use crate::infra::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::infra::http::{Method, Options};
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

pub fn call(
    method: Method,
    path: String,
    options: Options,
    then: impl FnOnce(&mut App, &Store, f64, Result<Option<Value>, ApiFailure>) -> Reply + Send + 'static,
) -> Once {
    Once {
        ask: Some(Need::Api(method, path, options)),
        then: Some(Box::new(then)),
    }
}

pub fn send(method: Method, path: String, body: Option<Value>, then: impl FnOnce(Result<Option<Value>, ApiFailure>) -> Reply + Send + 'static) -> Once {
    call(method, path, Options { body, ..Options::default() }, move |_, _, _, got| then(got))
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
