use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use exact_runner::response_body::{BodyDelivery, BodyReader, PullMode};
use exact_runner::{FailureKind, HostWork, Outcome, Reply, Response};

use super::*;

struct Probe;
impl HostWork for Probe {}

#[derive(Default)]
struct Reader(AtomicBool);

impl BodyReader for Reader {
    fn read(&self, _mode: PullMode) -> Outcome {
        Outcome::FetchBody(BodyDelivery::Chunk(vec![]))
    }
    fn pull(&self, _mode: PullMode, _reply: Reply) {}
    fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn opened() -> (BodyCollector, Arc<Reader>) {
    let reader = Arc::new(Reader::default());
    let head = Response {
        status: 200,
        headers: vec![],
        body: vec![],
    };
    let body: ResponseBody = reader.clone();
    let (collector, request) = BodyCollector::open::<Probe>(Outcome::FetchBody(BodyDelivery::Head(head, body)), 7, Some(3))
        .ok()
        .unwrap();
    assert_eq!(request.continuation, Some(7));
    assert_eq!(request.fetch, Some(3));
    assert!(request.fetch_body_pull.is_some());
    (collector, reader)
}

fn chunk(bytes: &[u8]) -> Outcome {
    Outcome::FetchBody(BodyDelivery::Chunk(bytes.to_vec()))
}

fn cancelled(reader: &Arc<Reader>) -> bool {
    let _: &dyn Any = &**reader;
    reader.0.load(Ordering::SeqCst)
}

#[test]
fn chunks_until_eof_become_one_response() {
    let (mut collector, reader) = opened();
    assert!(matches!(collector.feed::<Probe>(chunk(b"{\"da"), Some(3), 8), Collected::More(_)));
    assert!(matches!(collector.feed::<Probe>(chunk(b"ta\":1}"), Some(3), 8), Collected::More(_)));
    let Collected::Done(response) = collector.feed::<Probe>(chunk(b""), Some(3), 8) else {
        panic!("EOF should finish the body")
    };
    assert_eq!((response.status, response.body), (200, b"{\"data\":1}".to_vec()));
    assert!(!cancelled(&reader));
}

#[test]
fn a_failed_read_cancels_and_fails() {
    let (mut collector, reader) = opened();
    let failure = Outcome::Failed {
        kind: FailureKind::Timeout,
        message: "slow".into(),
    };
    assert!(matches!(
        collector.feed::<Probe>(failure, Some(3), 8),
        Collected::Failed(Outcome::Failed { .. })
    ));
    assert!(cancelled(&reader));
}

#[test]
fn a_body_over_the_cap_cancels() {
    let (mut collector, reader) = opened();
    let big = vec![0u8; MAX_BODY_BYTES];
    assert!(matches!(collector.feed::<Probe>(chunk(&big), None, 8), Collected::More(_)));
    assert!(matches!(collector.feed::<Probe>(chunk(b"x"), None, 8), Collected::Failed(_)));
    assert!(cancelled(&reader));
}
