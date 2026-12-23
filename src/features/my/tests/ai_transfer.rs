use exact_runner::Value;
use serde_json::json;

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{World, NOW};
use crate::features::my::start;
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

fn run(w: &mut World, source: &str, args: &[Value]) -> Reply {
    match start(&mut w.app, &mut w.store, source, args).unwrap().unwrap() {
        Start::Flow(flow) => {
            let id = w.spawn_boxed(flow);
            w.settle();
            w.done.remove(&id).expect("the flow finished")
        }
        Start::Now(value) => Reply::Answer(Ok(value)),
    }
}

fn answer(reply: Reply) -> Value {
    match reply {
        Reply::Answer(Ok(value)) => value,
        other => panic!("unexpected reply {other:?}"),
    }
}

#[test]
fn taking_back_the_transfer_sends_only_ai_transfer_false() {
    let mut w = World::new(&[], |_| Some(reply(200, json!({ "data": {} }))));
    let value = answer(run(&mut w, "meSetAiTransfer", &[Value::Bool(false)]));
    let reply = shapes::AiTransferReply::from_value(&value).unwrap();
    assert!(reply.ok);
    assert_eq!(w.calls.len(), 1);
    assert_eq!(w.calls[0].method, "PUT");
    assert_eq!(w.calls[0].path, "/me/consents");
    assert_eq!(w.calls[0].body, json!({ "aiTransfer": false }));
}

#[test]
fn agreeing_again_sends_only_the_current_transfer_version() {
    let mut w = World::new(&[], |_| Some(reply(200, json!({ "data": {} }))));
    let value = answer(run(&mut w, "meAgreeAiTransfer", &[]));
    let reply = shapes::ReplyShapes::from_value(&value).unwrap();
    assert!(reply.ok);
    assert_eq!(w.calls.len(), 1);
    assert_eq!(w.calls[0].method, "PUT");
    assert_eq!(w.calls[0].path, "/me/consents");
    assert_eq!(w.calls[0].body, json!({ "aiTransfer": true, "aiTransferVersion": "2.0" }));
}

#[test]
fn a_second_switch_off_while_the_first_is_running_sends_nothing() {
    let mut w = World::new(&[], |_| Some(reply(200, json!({ "data": {} }))));
    w.app.ai_transfer_off_at = NOW;
    let Start::Now(value) = start(&mut w.app, &mut w.store, "meSetAiTransfer", &[Value::Bool(false)]).unwrap().unwrap() else {
        panic!("the second switch-off should not start a request");
    };
    let reply = shapes::AiTransferReply::from_value(&value).unwrap();
    assert!(reply.pending);
    w.settle();
    assert!(w.calls.is_empty());
}

#[test]
fn the_account_row_reads_the_version_date_and_validity_of_the_transfer() {
    let mut w = World::new(&[], |request| {
        if request.url.ends_with("/me/consents") {
            return Some(reply(
                200,
                json!({ "data": { "aiTransfer": { "version": "2.0", "at": "2026-12-21T00:00:00Z", "aiTransferValid": true } } }),
            ));
        }
        None
    });
    let value = answer(run(&mut w, "meAiTransfer", &[]));
    let state = shapes::AiTransferState::from_value(&value).unwrap();
    assert!(state.loaded);
    assert!(state.on);
    assert!(state.valid);
    assert_eq!(state.date, "2026년 12월 21일");

    let mut old = World::new(&[], |request| {
        if request.url.ends_with("/me/consents") {
            return Some(reply(
                200,
                json!({ "data": { "aiTransfer": { "version": "1.0", "at": "2026-10-21T00:00:00Z", "aiTransferValid": false } } }),
            ));
        }
        None
    });
    let value = answer(run(&mut old, "meAiTransfer", &[]));
    let state = shapes::AiTransferState::from_value(&value).unwrap();
    assert!(state.on);
    assert!(!state.valid);
    assert_eq!(state.date, "2026년 10월 21일");

    let mut never = World::new(&[], |request| {
        if request.url.ends_with("/me/consents") {
            return Some(reply(
                200,
                json!({ "data": { "aiTransfer": { "version": null, "at": null, "aiTransferValid": false } } }),
            ));
        }
        None
    });
    let value = answer(run(&mut never, "meAiTransfer", &[]));
    let state = shapes::AiTransferState::from_value(&value).unwrap();
    assert!(!state.on);
    assert_eq!(state.date, "");
}
