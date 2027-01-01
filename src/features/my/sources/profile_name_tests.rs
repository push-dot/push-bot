use exact_runner::Store;
use serde_json::json;

use crate::app::flow::Reply;
use crate::app::kit::json as reply;
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World, BASE};
use crate::features::auth::{AccessFlow, SignOut};
use crate::shared::infra::constants::ADMITTED_SECRET;
use crate::shared::infra::secret::{kept, Sessions};

fn server(profile_status: u16, profile_id: &'static str) -> World {
    World::new(&signed_in(), move |request: &exact_runner::Request| {
        let data = match request.url.replace(BASE, "").as_str() {
            "/me/profile" => {
                return Some(reply(
                    profile_status,
                    json!({ "data": { "userId": profile_id }, "error": { "code": "X", "message": "down" } }),
                ))
            }
            "/me/consents" => json!({ "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } }),
            "/me/bot-access" => json!({ "status": "ADMITTED" }),
            _ => json!(null),
        };
        Some(reply(200, json!({ "data": data })))
    })
}

fn spawn_profile(world: &mut World) -> u64 {
    let Some(Ok(Start::Flow(flow))) = crate::features::my::start(&mut world.app, &mut world.store, "meProfile", &[]) else {
        panic!("meProfile is a flow")
    };
    world.spawn_boxed(flow)
}

fn admit(world: &mut World) -> bool {
    match world.run(AccessFlow::default()) {
        Reply::Access(Ok(access)) => access.unconfirmed,
        other => panic!("{other:?}"),
    }
}

fn user(store: &Store) -> String {
    Sessions::load(store).map(|s| s.user_id).unwrap_or_default()
}

#[test]
fn the_profile_answer_names_the_session_so_the_next_run_is_admitted_at_once() {
    let mut world = server(200, "u1");
    admit(&mut world);
    assert_eq!(kept(&world.store, ADMITTED_SECRET), None);
    spawn_profile(&mut world);
    world.settle();
    assert_eq!(user(&world.store), "u1");
    assert!(kept(&world.store, ADMITTED_SECRET).is_some());

    let mut second = server(200, "u1");
    second.store = world.store;
    second.hold = Box::new(|_| true);
    assert!(admit(&mut second), "answered from the kept record");
    assert!(second.calls.is_empty());

    second.hold = Box::new(|_| false);
    second.run(SignOut::default());
    assert_eq!(kept(&second.store, ADMITTED_SECRET), None);
}

#[test]
fn another_users_profile_neither_renames_the_session_nor_writes_an_admission() {
    let mut world = server(200, "u2");
    assert!(Sessions::name_user(&mut world.store, "u1"));
    admit(&mut world);
    let _ = world.store.forget(ADMITTED_SECRET);
    spawn_profile(&mut world);
    world.settle();
    assert_eq!(user(&world.store), "u1");
    assert_eq!(kept(&world.store, ADMITTED_SECRET), None);
}

#[test]
fn a_profile_answer_that_lands_after_another_sign_in_names_nobody() {
    let mut world = server(200, "u1");
    world.hold = Box::new(|_| true);
    spawn_profile(&mut world);
    world.settle();
    let session = Sessions::load(&world.store).expect("signed in");
    world.app.auth.sessions.clear(&mut world.store).unwrap();
    world.app.auth.sessions.save(&mut world.store, &session).unwrap();
    world.hold = Box::new(|_| false);
    world.settle();
    assert_eq!(user(&world.store), "");
}

#[test]
fn a_failed_profile_answer_names_nobody_even_when_the_app_knows_an_id() {
    let mut world = server(500, "u1");
    world.app.user_id = "u9".into();
    spawn_profile(&mut world);
    world.settle();
    assert_eq!(user(&world.store), "");
}
