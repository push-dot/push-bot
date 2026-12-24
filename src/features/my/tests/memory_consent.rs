use exact_runner::Value;
use serde_json::{json, Value as Json};

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World};
use crate::features::my::start;
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

fn run(world: &mut World, source: &str, args: &[Value]) -> Reply {
    match start(&mut world.app, &mut world.store, source, args).unwrap().unwrap() {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the flow finished")
        }
        Start::Now(value) => Reply::Answer(Ok(value)),
    }
}

fn world_with(consents: Json) -> World {
    World::new(&signed_in(), move |request| {
        let body = if request.url.ends_with("/me/settings") {
            json!({})
        } else if request.url.ends_with("/me/consents") {
            consents.clone()
        } else {
            json!(null)
        };
        Some(reply(200, json!({ "data": body })))
    })
}

fn settings(world: &mut World) -> shapes::MySettings {
    let Reply::Answer(Ok(value)) = run(world, "meSettings", &[]) else {
        panic!("meSettings answered");
    };
    shapes::MySettings::from_value(&value).unwrap()
}

#[test]
fn the_memory_text_version_follows_covers_saved_memories() {
    let full = settings(&mut world_with(json!({
        "conversationMemory": { "enabled": true, "version": "1.1", "consentVersion": "2.0", "coversSavedMemories": true }
    })));
    assert!(full.conversation_memory);
    assert!(full.memory_covers_saved);
    assert_eq!(full.memory_consent_version, "2.0");

    let short = settings(&mut world_with(json!({
        "conversationMemory": { "enabled": true, "version": "1.0", "consentVersion": "1.1", "coversSavedMemories": false }
    })));
    assert!(!short.memory_covers_saved);
    assert_eq!(short.memory_consent_version, "1.1");
}

#[test]
fn a_missing_covers_saved_memories_is_the_short_text_and_a_missing_version_is_empty() {
    let missing = settings(&mut world_with(json!({
        "conversationMemory": { "enabled": true }
    })));
    assert!(missing.conversation_memory);
    assert!(!missing.memory_covers_saved);
    assert_eq!(missing.memory_consent_version, "");

    let no_consent = settings(&mut world_with(json!({})));
    assert!(!no_consent.conversation_memory);
    assert!(!no_consent.memory_covers_saved);
    assert_eq!(no_consent.memory_consent_version, "");
}

#[test]
fn a_server_that_wants_2_0_turns_on_with_the_2_0_text() {
    let later = settings(&mut world_with(json!({
        "conversationMemory": { "enabled": false, "version": "1.1", "consentVersion": "2.0", "coversSavedMemories": true }
    })));
    assert!(!later.conversation_memory);
    assert!(later.memory_covers_saved);
    assert_eq!(later.memory_consent_version, "2.0");
}

#[test]
fn switching_off_sends_only_the_flag() {
    let mut world = world_with(json!({}));
    let reply = run(&mut world, "meSetConversationMemory", &[Value::Bool(false), Value::str("")]);
    let Reply::Answer(Ok(value)) = reply else {
        panic!("meSetConversationMemory answered");
    };
    assert!(shapes::ReplyShapes::from_value(&value).unwrap().ok);
    assert_eq!(world.calls[0].method, "PUT");
    assert_eq!(world.calls[0].path, "/me/consents");
    assert_eq!(world.calls[0].body, json!({ "conversationMemory": false }));
}

#[test]
fn switching_on_sends_the_shown_version_and_nothing_else() {
    let mut world = world_with(json!({}));
    let reply = run(&mut world, "meSetConversationMemory", &[Value::Bool(true), Value::str("2.0")]);
    let Reply::Answer(Ok(value)) = reply else {
        panic!("meSetConversationMemory answered");
    };
    assert!(shapes::ReplyShapes::from_value(&value).unwrap().ok);
    assert_eq!(world.calls[0].body, json!({ "conversationMemory": true, "conversationMemoryVersion": "2.0" }));

    let mut missing = world_with(json!({}));
    run(&mut missing, "meSetConversationMemory", &[Value::Bool(true), Value::str("")]);
    assert_eq!(missing.calls[0].body, json!({ "conversationMemory": true }));
}

#[test]
fn an_unknown_version_is_refused_with_the_usual_error() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(400, json!({ "error": { "code": "VALIDATION_ERROR", "message": "x" } })))
    });
    let Reply::Answer(Ok(value)) = run(&mut world, "meSetConversationMemory", &[Value::Bool(true), Value::str("2.0")]) else {
        panic!("meSetConversationMemory answered");
    };
    let refused = shapes::ReplyShapes::from_value(&value).unwrap();
    assert!(!refused.ok);
    assert_eq!(refused.error, "동의를 바꾸지 못했어요");
}
