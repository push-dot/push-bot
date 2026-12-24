use exact_runner::Value;
use serde_json::json;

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

fn topic(id: &str, bot_id: serde_json::Value) -> serde_json::Value {
    json!({
        "id": id,
        "title": "이직 조건",
        "body": "서울 근무",
        "botId": bot_id,
        "createdAt": "2026-12-03T00:00:00Z",
        "updatedAt": "2026-12-03T00:00:00Z"
    })
}

#[test]
fn the_topic_list_reads_the_endpoint_and_keeps_a_null_bot_as_every_bot() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(200, json!({"data": [topic("t1", serde_json::Value::Null), topic("t2", json!("b1"))]})))
    });
    let Reply::Answer(Ok(value)) = run(&mut world, "meMemoryTopics", &[]) else {
        panic!("meMemoryTopics answered");
    };
    let topics = shapes::MyMemoryTopics::from_value(&value).unwrap();
    assert_eq!(topics.items.len(), 2);
    assert_eq!(topics.items[0].bot_id, None);
    assert_eq!(topics.items[1].bot_id.as_deref(), Some("b1"));
    assert_eq!(world.calls[0].method, "GET");
    assert_eq!(world.calls[0].path, "/me/memory-topics");
}

#[test]
fn a_topic_delete_uses_the_id_path_and_treats_404_as_gone() {
    let mut world = World::new(&signed_in(), |_| Some(reply(404, json!({"error": {"code": "NOT_FOUND", "message": "gone"}}))));
    let Reply::Answer(Ok(value)) = run(&mut world, "meRemoveMemoryTopic", &[Value::str("t/1")]) else {
        panic!("meRemoveMemoryTopic answered");
    };
    let reply = shapes::ReplyShapes::from_value(&value).unwrap();
    assert!(reply.ok);
    assert_eq!(world.calls[0].method, "DELETE");
    assert_eq!(world.calls[0].path, "/me/memory-topics/t%2F1");
}

#[test]
fn a_topic_delete_204_is_ok() {
    let mut world = World::new(&signed_in(), |_| Some(reply(204, serde_json::Value::Null)));
    let Reply::Answer(Ok(value)) = run(&mut world, "meRemoveMemoryTopic", &[Value::str("t1")]) else {
        panic!("meRemoveMemoryTopic answered");
    };
    let reply = shapes::ReplyShapes::from_value(&value).unwrap();
    assert!(reply.ok);
    assert_eq!(world.calls[0].method, "DELETE");
    assert_eq!(world.calls[0].path, "/me/memory-topics/t1");
}

#[test]
fn a_failed_topic_delete_keeps_the_usual_error() {
    let mut world = World::new(&signed_in(), |_| Some(reply(500, json!({"error": {"code": "INTERNAL", "message": "x"}}))));
    let Reply::Answer(Ok(value)) = run(&mut world, "meRemoveMemoryTopic", &[Value::str("t1")]) else {
        panic!("meRemoveMemoryTopic answered");
    };
    let reply = shapes::ReplyShapes::from_value(&value).unwrap();
    assert!(!reply.ok);
    assert!(reply.error.contains("기억을 지우지 못했어요"), "{}", reply.error);
}
