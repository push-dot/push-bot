use exact_runner::response_body::{BodyDelivery, BodyPull, PullMode, ResponseBody};
use exact_runner::{FailureKind, Outcome, Request, Response};

use crate::shared::infra::constants::NETWORK_ERROR_MESSAGE;

pub const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const MODE: PullMode = PullMode::Collect;

/// The host streams a plain GET that carries a fetch id: its answer is the head plus a reader.
/// This gathers the pulled chunks back into one `Response`.
pub struct BodyCollector {
    head: Response,
    reader: ResponseBody,
    bytes: Vec<u8>,
    token: u64,
}

pub enum Collected {
    More(Request),
    Done(Response),
    Failed(Outcome),
}

pub fn failed_read(message: &str) -> Outcome {
    let message = if message.is_empty() { NETWORK_ERROR_MESSAGE } else { message };
    Outcome::Failed {
        kind: FailureKind::Network,
        message: message.into(),
    }
}

impl BodyCollector {
    pub fn token(&self) -> u64 {
        self.token
    }

    pub fn cancel(&self) {
        self.reader.cancel();
    }

    pub fn pull(&self) -> (ResponseBody, PullMode) {
        (self.reader.clone(), MODE)
    }

    fn request<W: exact_runner::HostWork + ?Sized>(&self, fetch: Option<u64>) -> Request {
        let mut request = Request::continuation::<W>(self.token).independent(MODE.max_bytes());
        request.fetch_body_pull = Some(BodyPull {
            body: self.reader.clone(),
            mode: MODE,
        });
        request.fetch = fetch;
        request
    }

    /// `Ok` is the first pull's request; `Err` is an outcome that is not a streamed head.
    pub fn open<W: exact_runner::HostWork + ?Sized>(outcome: Outcome, token: u64, fetch: Option<u64>) -> Result<(BodyCollector, Request), Outcome> {
        match outcome {
            Outcome::FetchBody(BodyDelivery::Head(head, reader)) => {
                let collector = BodyCollector {
                    head,
                    reader,
                    bytes: Vec::new(),
                    token,
                };
                let request = collector.request::<W>(fetch);
                Ok((collector, request))
            }
            other => Err(other),
        }
    }

    /// Each pull is a fresh continuation `token`. An empty chunk is EOF; an error, a stray outcome or too many bytes cancels the reader.
    pub fn feed<W: exact_runner::HostWork + ?Sized>(&mut self, outcome: Outcome, fetch: Option<u64>, token: u64) -> Collected {
        self.token = token;
        match outcome {
            Outcome::FetchBody(BodyDelivery::Chunk(chunk)) if chunk.is_empty() => Collected::Done(Response {
                body: std::mem::take(&mut self.bytes),
                ..self.head.clone()
            }),
            Outcome::FetchBody(BodyDelivery::Chunk(chunk)) => {
                if self.bytes.len() + chunk.len() > MAX_BODY_BYTES {
                    self.cancel();
                    return Collected::Failed(failed_read("the response body is too large"));
                }
                self.bytes.extend_from_slice(&chunk);
                Collected::More(self.request::<W>(fetch))
            }
            Outcome::Failed { kind, message } => {
                self.cancel();
                Collected::Failed(Outcome::Failed { kind, message })
            }
            _ => {
                self.cancel();
                Collected::Failed(failed_read(""))
            }
        }
    }
}

#[cfg(test)]
mod tests;
