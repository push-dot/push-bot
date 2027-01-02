use exact_runner::{Outcome, Value};
use serde_json::{json, Value as Json};

use super::open::only_session;
use super::{code_view, spawn_code};
use crate::app::world::{signed_in, World};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

fn idle() -> Json {
    json!({ "id": "s1", "title": "작업", "status": "idle", "messages": [], "events": [] })
}

fn send(world: &mut World) -> u64 {
    let send = spawn_code(world, "codeSend", &[Value::str("s1"), Value::str("안녕"), Value::str("")]);
    world.settle();
    code_view(world, send);
    let id = spawn_code(world, "codeThread", &[Value::str("s1")]);
    world.settle();
    assert!(world.streaming(id), "{:?}", world.paths());
    id
}

fn answered(language: &str, outcome: Outcome) -> (World, shapes::CodeSessionView) {
    let mut world = World::new(&signed_in(), only_session(idle()));
    world.app.set_language(language);
    let thread = spawn_code(&mut world, "codeThread", &[Value::str("s1")]);
    world.settle();
    code_view(&mut world, thread);
    let id = send(&mut world);
    world.deliver(id, outcome);
    world.settle();
    let view = code_view(&mut world, id);
    (world, view)
}

fn machines_off() -> Outcome {
    reply(403, json!({ "error": { "code": "CODE_MACHINES_OFF", "message": "machines are off" } }))
}

fn assert_left_with(language: &str, sentence: &str) {
    let (world, view) = answered(language, machines_off());
    assert_eq!(view.error, sentence);
    assert_eq!(view.error_code, "CODE_MACHINES_OFF");
    assert!(!view.running);
    assert_eq!(view.link, "");
    assert_eq!(world.paths().iter().filter(|path| *path == "GET /code/sessions/s1").count(), 1);
}

#[test]
fn a_refused_send_leaves_the_korean_sentence_and_loads_nothing_again() {
    assert_left_with("ko", "메시지를 보내지 못했어요.");
}

#[test]
fn a_refused_send_leaves_the_english_sentence_and_loads_nothing_again() {
    assert_left_with("en", "Couldn't send the message.");
}

#[test]
fn a_refused_send_shows_the_user_message_of_the_server() {
    let busy = json!({ "error": { "code": "SESSION_BUSY", "message": "busy", "userMessage": "아직 작업하고 있어요." } });
    let (_, view) = answered("ko", reply(409, busy));
    assert_eq!(view.error, "아직 작업하고 있어요.");
}

#[test]
fn a_server_failure_on_a_send_still_asks_for_a_reconnect() {
    let (_, view) = answered("ko", reply(500, json!({ "error": { "code": "INTERNAL", "message": "cut" } })));
    assert_eq!(view.link, "resume");
    assert_eq!(view.error, "");
}

#[test]
fn the_next_send_takes_the_refused_line_away() {
    let (mut world, refused) = answered("ko", machines_off());
    assert_eq!(refused.lines.len(), 1);
    let id = send(&mut world);
    world.deliver(
        id,
        Outcome::Message(exact_runner::Message {
            data: json!({ "type": "status", "phase": "plugins", "seq": 1 }).to_string(),
            ..Default::default()
        }),
    );
    world.settle();
    let view = match world.emitted.get_mut(&id).and_then(Vec::pop) {
        Some(reply) => shapes::CodeSessionView::from_value(&crate::features::code::shape(reply).unwrap()).unwrap(),
        None => panic!("no view"),
    };
    assert_eq!(view.error, "");
    assert_eq!(view.lines.len(), 1);
    assert_eq!(world.paths().iter().filter(|path| path.starts_with("POST ")).count(), 2);
}
