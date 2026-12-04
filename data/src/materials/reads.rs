use std::collections::VecDeque;

use serde_json::Value;

use crate::domain::errors::ApiFailure;
use crate::infra::flow::{data_of, Got, Need, Next};
use crate::infra::http::{envelope, Method, Options};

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
    pub got: Vec<Read>,
}

impl Reads {
    pub fn new(asks: Vec<Ask>) -> Reads {
        Reads {
            asks: asks.into(),
            whole: false,
            got: vec![],
        }
    }

    pub fn step(&mut self, got: Option<Got>) -> Option<Next> {
        if let Some(got) = got {
            self.got.push(read(got, self.whole));
        }
        let ask = self.asks.pop_front()?;
        self.whole = ask.whole;
        Some(Next::Need(Need::Api(
            Method::Get,
            ask.path,
            Options {
                query: ask.query,
                ..Options::default()
            },
        )))
    }
}
