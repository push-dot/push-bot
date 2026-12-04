use std::collections::VecDeque;

use serde_json::Value;

use crate::shared::api::errors::ApiFailure;
use crate::app::flow::{data_of, Got, Need, Next};
use crate::shared::infra::http::{envelope, Method, Options};

pub type Read = Result<Option<Value>, ApiFailure>;

pub struct Ask {
    path: String,
    query: Vec<(String, String)>,
    whole: bool,
}

pub fn get(path: impl Into<String>) -> Ask {
    Ask {
        path: path.into(),
        query: vec![],
        whole: false,
    }
}

pub fn first_version(path: impl Into<String>) -> Ask {
    Ask {
        path: path.into(),
        query: vec![("limit".into(), "1".into())],
        whole: true,
    }
}

pub fn read(got: Got, whole: bool) -> Read {
    match got {
        Got::Api(Ok(response)) if whole => envelope(&response).map(|body| body.get("data").and_then(|d| d.get(0)).cloned()),
        got => data_of(got),
    }
}

pub struct Reads {
    asks: VecDeque<Ask>,
    whole: bool,
    parallel: bool,
    pub got: Vec<Read>,
}

impl Reads {
    pub fn new(asks: Vec<Ask>) -> Reads {
        Reads {
            asks: asks.into(),
            whole: false,
            parallel: false,
            got: vec![],
        }
    }

    pub fn parallel(mut self) -> Reads {
        self.parallel = true;
        self
    }

    pub fn step(&mut self, got: Option<Got>) -> Option<Next> {
        if self.parallel {
            return match got {
                Some(Got::All(results)) => {
                    self.got = self.asks.drain(..).zip(results).map(|(ask, r)| read(Got::Api(r), ask.whole)).collect();
                    None
                }
                _ => Some(Next::Need(Need::All(
                    self.asks.iter().map(|ask| (Method::Get, ask.path.clone(), options(ask))).collect(),
                ))),
            };
        }
        if let Some(got) = got {
            self.got.push(read(got, self.whole));
        }
        let ask = self.asks.pop_front()?;
        self.whole = ask.whole;
        Some(Next::Need(Need::Api(Method::Get, ask.path.clone(), options(&ask))))
    }
}

fn options(ask: &Ask) -> Options {
    Options {
        query: ask.query.clone(),
        ..Options::default()
    }
}
