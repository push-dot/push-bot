use exact_runner::Response;
use serde_json::Value;

use crate::app::App;
use crate::features::auth::Access;
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::http::{Method, Options};

#[derive(Debug, Clone, PartialEq)]
pub enum Got {
    Start,
    Api(Result<Response, ApiFailure>),
    All(Vec<Result<Response, ApiFailure>>),
    Storage(Result<Value, String>),
    Token(Result<String, ApiFailure>),
    Native(exact_runner::Outcome),
    Access(Option<String>),
    Message(exact_runner::Message),
    Ended(exact_runner::Outcome),
    Silent,
    Settled,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Need {
    Api(Method, String, Options),
    All(Vec<(Method, String, Options)>),
    Storage(&'static str, Value),
    ExpoToken(Value),
    Native(exact_runner::Request),
    Token(bool),
    Stream(exact_runner::Request),
    StreamTimed(exact_runner::Request, f64),
    Await(u64),
    Read(u64),
    Freeze,
    Retry,
    Turn(u64),
    Drained(u64),
    After(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhoneReply {
    pub ok: bool,
    pub kind: &'static str,
    pub message: String,
    pub retry_after_sec: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Access(Result<Access, ApiFailure>),
    Phone(PhoneReply),
    Agreed { ok: bool, message: String, retry: bool },
    SignedOut,
    Registered(Result<String, ApiFailure>),
    Released(Option<String>),
    Granted(Result<Option<Value>, ApiFailure>),
    Answer(Result<exact_runner::Value, ApiFailure>),
    Settled(Result<crate::features::billing::Settled, String>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Need(Need),
    Emit(Reply),
    Done(Reply),
    Halt(Reply),
}

pub trait Flow: Send {
    fn step(&mut self, app: &mut App, store: &mut exact_runner::Store, now: f64, got: Got) -> Next;

    fn cancel(&mut self, _app: &mut App) {}
}

pub fn api(method: Method, path: impl Into<String>, body: Option<Value>) -> Next {
    Next::Need(Need::Api(method, path.into(), Options { body, ..Options::default() }))
}

pub fn data_of(got: Got) -> Result<Option<Value>, ApiFailure> {
    match got {
        Got::Api(result) => result.and_then(|r| crate::shared::infra::http::data(&r)),
        _ => Ok(None),
    }
}
