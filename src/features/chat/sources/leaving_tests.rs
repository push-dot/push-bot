use exact_runner::{Answer, DataSource, InFlight, Outcome, Request, Store, Target, Value};
use serde_json::json;

use super::session_tests::{ask, empty, page, picked, s, send, stage_file, streams, thread, turn};
use crate::app::world::{World, NOW};
use crate::features::chat::{keep_upload, upload_landed, upload_leaving};
use crate::features::materials::Staged;
use crate::shared::testing::reply;
use crate::PushBot;

fn session() -> [(&'static str, String); 1] {
    let session = json!({ "accessToken": "old", "refreshToken": "r1", "accessExpiresAt": NOW + 600_000.0 });
    [("session", session.to_string())]
}

fn held_upload() -> World {
    World::new(&session(), |r| (!r.url.contains("/sources")).then(empty))
}

fn uploads(w: &World) -> usize {
    w.calls.iter().filter(|c| c.path.contains("sources")).count()
}

#[test]
fn a_chat_left_and_opened_again_twice_uploads_its_file_once() {
    let mut w = held_upload();
    thread(&mut w, "b1", 0.0);
    stage_file(&mut w, "b1");
    send(&mut w, "b1", "봐 줘");
    let first = thread(&mut w, "b1", 1.0);
    w.abandon(first);
    let token = keep(&mut w, first);
    let second = thread(&mut w, "b1", 0.0);
    w.abandon(second);
    thread(&mut w, "b1", 0.0);
    assert_eq!(uploads(&w), 1, "{token} {:?}", w.paths());
}

fn keep(w: &mut World, id: u64) -> u64 {
    let upload = upload_leaving(&mut w.app).expect("an upload was let go");
    assert!(keep_upload(&mut w.app, id, upload, w.now));
    id
}

fn uploading(bot: &mut PushBot, store: &mut Store) -> Request {
    let file = picked();
    let staged = Staged {
        kind: "picked".into(),
        id: "file".into(),
        title: file.name.clone(),
        file: Some(file),
        scan: None,
    };
    bot.0.app.library().stage.stage("b1", staged);
    let target = Target::Resource(0);
    let args = [Value::str("b1"), Value::Number(1.0)];
    let opened = [Value::str("b1"), Value::Number(0.0)];
    until_done_or_upload(bot, store, target, &opened);
    bot.answer_for(Target::Resource(1), store, "chatSend", &[Value::str("b1"), Value::str("봐 줘")])
        .unwrap();
    until_done_or_upload(bot, store, target, &args).expect("the upload")
}

fn kept(bot: &mut PushBot, store: &Store, fetch: Option<u64>) -> Vec<Option<u64>> {
    let args = [Value::str("b1"), Value::Number(1.0)];
    let let_go = InFlight {
        target: Target::Resource(0),
        source: "chatThread",
        args: &args,
        fetch,
        continuation: None,
        call: None,
    };
    bot.forgotten(store, &[]);
    bot.keep_sent(store, &[let_go], false)
}

fn until_done_or_upload(bot: &mut PushBot, store: &mut Store, target: Target, args: &[Value]) -> Option<Request> {
    let mut asked = bot.answer_for(target, store, "chatThread", args).unwrap();
    while let Answer::Later(request) = asked {
        if request.url.contains("/sources") {
            return Some(request);
        }
        let outcome = match request.storage {
            Some(_) => Outcome::Storage(b"null".to_vec()),
            None => empty(),
        };
        asked = bot.parse_fetch_for(target, request.fetch, store, "chatThread", args, outcome).unwrap()?;
    }
    None
}

#[test]
fn the_upload_of_a_chat_that_was_left_is_the_only_request_kept() {
    let mut store = World::new(&session(), |_| None).store;
    let mut bot = PushBot::default();
    bot.0.app.user_id = "u1".into();
    let request = uploading(&mut bot, &mut store);
    let held = kept(&mut bot, &store, request.fetch);
    assert!(matches!(held[..], [Some(_)]), "{held:?}");
    let kept = held;
    bot.module_landed(&mut store, kept[0].expect("kept"), reply(201, json!({ "data": { "id": "s9" } })))
        .unwrap();
    let session = bot.0.app.chat().sessions.of("b1");
    let sending = session.sending.as_ref().expect("still to be posted");
    assert!(sending.file.is_none());
    assert_eq!(sending.attachments, vec![("file".to_string(), "s9".to_string())]);
}

fn open_world() -> World {
    World::new(&session(), |r| if r.url.contains("/sources") { None } else { Some(empty()) })
}

fn left_while_uploading(w: &mut World, bot: &str) -> u64 {
    thread(w, bot, 0.0);
    stage_file(w, bot);
    send(w, bot, "봐 줘");
    let flow = thread(w, bot, 1.0);
    w.abandon(flow);
    keep(w, flow)
}

fn land(w: &mut World, token: u64, outcome: Outcome) -> bool {
    upload_landed(&mut w.app, token, w.now, outcome)
}

fn made() -> Outcome {
    reply(201, json!({ "data": { "id": "s9" } }))
}

fn posted(w: &World) -> Vec<serde_json::Value> {
    streams(w).iter().map(|c| c.body.clone()).collect()
}

fn with_file() -> serde_json::Value {
    json!({ "text": "봐 줘", "attachments": [{ "kind": "file", "id": "s9" }] })
}

#[test]
fn an_upload_that_ends_while_its_chat_is_closed_is_posted_once_when_it_opens_again() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    assert!(land(&mut w, token, made()));
    assert!(posted(&w).is_empty());
    assert_eq!(w.app.chat().sessions.take_orphan(), Some(picked().path));
    thread(&mut w, "b1", 0.0);
    assert_eq!(posted(&w), [with_file()]);
    assert_eq!(uploads(&w), 1);
}

#[test]
fn a_chat_that_is_open_again_posts_when_the_kept_upload_ends() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    thread(&mut w, "b1", 0.0);
    assert!(posted(&w).is_empty());
    assert!(land(&mut w, token, made()));
    thread(&mut w, "b1", 0.0);
    assert_eq!(posted(&w), [with_file()]);
    assert_eq!(uploads(&w), 1);
}

#[test]
fn a_kept_upload_that_fails_shows_a_failed_message_and_is_not_sent_up_again() {
    for outcome in [reply(413, json!({})), reply(500, json!({})), Outcome::Storage(vec![])] {
        let mut w = open_world();
        let token = left_while_uploading(&mut w, "b1");
        assert!(land(&mut w, token, outcome));
        thread(&mut w, "b1", 0.0);
        assert_eq!(uploads(&w), 1);
        assert!(posted(&w).is_empty());
        assert!(w.app.chat().sessions.of("b1").sending.is_none());
    }
}

#[test]
fn a_kept_upload_that_met_a_server_error_can_be_tried_again() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    assert!(land(&mut w, token, reply(500, json!({}))));
    let failed = &w.app.chat().sessions.of("b1").failed_sends;
    assert!(matches!(failed.as_slice(), [send] if send.retryable), "{failed:?}");
}

#[test]
fn a_send_stopped_while_its_kept_upload_runs_stays_stopped() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    thread(&mut w, "b1", 0.0);
    ask::<crate::shapes::ChatView>(&mut w, "chatStop", &[s("b1")]);
    assert!(!land(&mut w, token, made()));
    thread(&mut w, "b1", 0.0);
    assert!(posted(&w).is_empty());
}

#[test]
fn a_kept_upload_refused_for_its_token_goes_up_once_more_on_return() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    assert!(land(&mut w, token, reply(401, json!({}))));
    thread(&mut w, "b1", 0.0);
    assert_eq!(uploads(&w), 2);
}

#[test]
fn a_kept_upload_that_ends_after_sign_out_changes_nothing() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    assert!(!land(&mut w, token, made()));
    assert!(w.app.chat().sessions.of("b1").sending.is_none());
}

#[test]
fn two_chats_each_keep_their_own_upload() {
    let mut w = open_world();
    let first = left_while_uploading(&mut w, "b1");
    let second = left_while_uploading(&mut w, "b2");
    assert!(land(&mut w, second, made()));
    thread(&mut w, "b1", 0.0);
    assert!(posted(&w).is_empty());
    thread(&mut w, "b2", 0.0);
    assert_eq!(posted(&w), [with_file()]);
    assert!(land(&mut w, first, made()));
    assert_eq!(uploads(&w), 2);
}

fn old_talk() -> World {
    World::new(&session(), |r| match r.url.as_str() {
        url if url.contains("/sources") => None,
        url if url.contains("messages/stream") => Some(empty()),
        _ => Some(page(vec![turn("t1", "봐 줘", "네", 1.0)], None, serde_json::Value::Null)),
    })
}

#[test]
fn a_return_before_or_after_the_upload_ends_posts_the_message_once() {
    for world in [open_world, old_talk] {
        for returns in [0, 1, 2] {
            let mut w = world();
            let token = left_while_uploading(&mut w, "b1");
            for _ in 0..returns {
                let open = thread(&mut w, "b1", 0.0);
                assert!(posted(&w).is_empty());
                w.abandon(open);
            }
            assert!(land(&mut w, token, made()));
            thread(&mut w, "b1", 0.0);
            thread(&mut w, "b1", 0.0);
            assert_eq!(posted(&w), [with_file()], "{returns}");
            assert_eq!(uploads(&w), 1);
        }
    }
}

#[test]
fn a_failed_upload_shows_retry_in_either_order() {
    for returns_first in [false, true] {
        let mut w = open_world();
        let token = left_while_uploading(&mut w, "b1");
        if returns_first {
            thread(&mut w, "b1", 0.0);
        }
        assert!(land(&mut w, token, reply(500, json!({}))));
        thread(&mut w, "b1", 0.0);
        assert!(posted(&w).is_empty());
        let failed = &w.app.chat().sessions.of("b1").failed_sends;
        assert!(matches!(failed.as_slice(), [send] if send.retryable), "{failed:?}");
    }
}

#[test]
fn a_read_that_was_let_go_is_not_kept() {
    let mut store = World::new(&session(), |_| None).store;
    let mut bot = PushBot::default();
    bot.0.app.user_id = "u1".into();
    let target = Target::Resource(0);
    let args = [Value::str("all"), Value::str(""), Value::Number(0.0)];
    let Answer::Later(request) = bot.answer_for(target, &mut store, "materials", &args).unwrap() else {
        panic!("materials asks");
    };
    let let_go = InFlight {
        target,
        source: "materials",
        args: &args,
        fetch: request.fetch,
        continuation: None,
        call: None,
    };
    bot.forgotten(&store, &[]);
    assert_eq!(bot.keep_sent(&store, &[let_go], false), [None]);
}

#[test]
fn a_sign_out_with_the_chat_open_keeps_no_upload() {
    let mut store = World::new(&session(), |_| None).store;
    let mut bot = PushBot::default();
    bot.0.app.user_id = "u1".into();
    let request = uploading(&mut bot, &mut store);
    bot.0.app.auth.sessions.clear(&mut store).unwrap();
    assert_eq!(kept(&mut bot, &store, request.fetch), [None]);
}

#[test]
fn a_sign_out_after_leaving_cancels_the_kept_upload() {
    let mut store = World::new(&session(), |_| None).store;
    let mut bot = PushBot::default();
    bot.0.app.user_id = "u1".into();
    let request = uploading(&mut bot, &mut store);
    assert_eq!(kept(&mut bot, &store, request.fetch), [request.fetch]);
    assert!(bot.take_aborted().is_empty());
    bot.0.app.auth.sessions.clear(&mut store).unwrap();
    assert_eq!(bot.take_aborted(), [request.fetch.expect("a fetch")]);
    assert!(bot.take_aborted().is_empty());
}

#[test]
fn a_kept_upload_that_never_answers_ends_the_send_with_a_failed_message() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    thread(&mut w, "b1", 0.0);
    w.now += 6.0 * 60_000.0;
    ask::<crate::shapes::ChatView>(&mut w, "chatReconnectTick", &[s("b1")]);
    assert_eq!(w.app.chat().sessions.of("b1").failed_sends.len(), 1);
    assert!(!land(&mut w, token, made()));
    assert_eq!(uploads(&w), 1);
}

#[test]
fn an_answered_kept_upload_is_posted_however_late_the_chat_opens() {
    let mut w = open_world();
    let token = left_while_uploading(&mut w, "b1");
    assert!(land(&mut w, token, made()));
    w.now += 60.0 * 60_000.0;
    ask::<crate::shapes::ChatView>(&mut w, "chatReconnectTick", &[s("b1")]);
    thread(&mut w, "b1", 0.0);
    assert_eq!(posted(&w), [with_file()]);
}
