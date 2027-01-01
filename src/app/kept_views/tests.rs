use exact_runner::Response;
use serde_json::{json, Value as Json};

use super::*;
use crate::app::cache::DIR;
use crate::app::world::{signed_in, World, NOW};
use crate::shared::infra::http::Options;
use crate::shared::testing::reply;
use crate::shared::utils::constants::DAY_MS;

fn world(user: &str) -> World {
    let mut w = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": null }))));
    w.app.user_id = user.into();
    w
}

fn land(w: &mut World, path: &str, query: &[(&str, &str)], status: u16, data: Json) {
    let options = Options {
        query: query.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect(),
        ..Options::default()
    };
    let exchange = Exchange::new(Method::Get, path, options, || "k".into()).at(w.app.auth.sessions.sign_in());
    let response = Response {
        status,
        headers: vec![],
        body: json!({ "data": data }).to_string().into_bytes(),
    };
    let now = w.now;
    let _ = answered(&mut w.app, &exchange, checked(response), now);
}

fn write(w: &mut World) {
    let id = w.spawn(Writer::default());
    w.now += GATHER_MS + 1.0;
    w.settle();
    assert!(w.done.remove(&id).is_some(), "the writer finished");
}

fn file(w: &World) -> String {
    w.stored
        .iter()
        .filter(|(name, _)| name.starts_with(DIR))
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .collect()
}

fn profile(w: &mut World) -> shapes::MyProfile {
    let value = match start(&mut w.app, &mut w.store, "meProfileKept", &[]) {
        Some(Ok(Start::Now(value))) => value,
        _ => panic!("the kept source answers at once"),
    };
    shapes::MyProfile::from_value(&value).expect("the shape of the profile")
}

fn me() -> Json {
    json!({
        "id": "u-from-server",
        "displayName": "made-up name",
        "email": "made@short.example",
        "phone": "010-0000-0000",
        "contact": { "phoneNumber": "010-1111-1111" },
        "billing": [{ "card": "4111-0000", "receipt": "r-1" }],
    })
}

fn written() -> World {
    let mut w = world("u1");
    land(&mut w, "me/profile", &[], 200, me());
    write(&mut w);
    w
}

fn restarted(before: &World, user: &str, change: impl FnOnce(&mut World)) -> shapes::MyProfile {
    let mut w = world(user);
    w.stored = before.stored.clone();
    change(&mut w);
    write(&mut w);
    profile(&mut w)
}

#[test]
fn a_new_start_shows_what_was_kept_and_the_file_has_no_contact_or_card() {
    let w = written();
    let text = file(&w);
    assert!(text.contains("made-up name"));
    for hidden in ["made@short.example", "010-0000-0000", "010-1111-1111", "4111-0000", "r-1"] {
        assert!(!text.contains(hidden), "{hidden} in {text}");
    }
    let shown = restarted(&w, "u1", |_| {});
    assert!(shown.loaded);
    assert_eq!(shown.name, "made-up name");
}

#[test]
fn another_user_another_version_or_eight_days_give_nothing() {
    let w = written();
    assert!(!restarted(&w, "u2", |_| {}).loaded);
    assert!(!restarted(&w, "u1", |w| w.app.version = "9.9.9".into()).loaded);
    assert!(!restarted(&w, "u1", |w| w.now = NOW + 8.0 * DAY_MS).loaded);
}

#[test]
fn a_sign_out_or_a_refusal_gives_nothing() {
    let mut w = written();
    w.run(crate::features::auth::SignOut::default());
    assert!(!profile(&mut w).loaded);

    for status in [401, 403, 404] {
        let mut w = written();
        assert!(profile(&mut w).loaded);
        land(&mut w, "me/profile", &[], status, Json::Null);
        assert!(!profile(&mut w).loaded, "{status}");
    }
}

#[test]
fn a_removed_answer_leaves_the_file_too() {
    let mut w = written();
    land(&mut w, "me/profile", &[], 403, Json::Null);
    write(&mut w);
    assert!(!file(&w).contains("made-up name"));
}

#[test]
fn an_answer_to_the_sign_in_before_is_not_kept() {
    let mut w = world("u1");
    let exchange = Exchange::new(Method::Get, "me/profile", Options::default(), || "k".into()).at(w.app.auth.sessions.sign_in() + 1);
    let response = Response {
        status: 200,
        headers: vec![],
        body: json!({ "data": me() }).to_string().into_bytes(),
    };
    let _ = answered(&mut w.app, &exchange, Ok(response), NOW);
    assert!(!profile(&mut w).loaded);
}

#[test]
fn only_the_listed_addresses_are_kept_and_a_document_keeps_its_four_names() {
    for path in [
        "vault",
        "me/code-keys",
        "me/contact",
        "integrations/google",
        "invites",
        "code/sessions/s1",
        "chat/b1",
    ] {
        assert!(listed(path, &[]).is_none(), "{path}");
    }
    assert!(listed("materials", &[("tab".into(), "doc".into())]).is_some());
    assert!(listed("materials", &[("tab".into(), "all".into())]).is_none());
    let mut w = world("u1");
    land(
        &mut w,
        "documents/d1",
        &[],
        200,
        json!({ "id": "d1", "title": "t", "sections": ["the text of the document"] }),
    );
    write(&mut w);
    assert!(file(&w).contains("documents/d1"));
    assert!(!file(&w).contains("the text of the document"));
}

#[test]
fn a_replay_leaves_the_user_and_the_paid_plan_as_they_were() {
    let mut w = world("u1");
    land(&mut w, "me/profile", &[], 200, me());
    land(&mut w, "billing", &[], 200, json!({ "plan": "PRO" }));
    for source in ["meProfileRead", "meBillingRead"] {
        assert!(replayed(&mut w.app, &mut w.store, source, &[]).is_some(), "{source}");
    }
    assert_eq!(w.app.user_id, "u1");
    assert_eq!(w.app.billing.paid_plan_in, None);
    assert!(w.calls.is_empty());
}

#[test]
fn the_profiles_are_listed_from_the_profile_alone() {
    let mut w = world("u1");
    assert!(replayed(&mut w.app, &mut w.store, "meProfiles", &[]).is_none());
    land(&mut w, "me/profile", &[], 200, me());
    let value = replayed(&mut w.app, &mut w.store, "meProfiles", &[]).expect("a list");
    let list = shapes::MyProfileList::from_value(&value).expect("the shape of the list");
    assert_eq!(list.items.len(), 1);
}

#[test]
fn the_usage_kept_at_one_moment_is_found_at_the_next() {
    let asked = |to: &'static str| [("bucket", "month"), ("from", "2026-08-01"), ("to", to), ("tz", "UTC")];
    let text = |query: &[(&str, &str)]| query.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect::<Vec<_>>();
    let mut w = world("u1");
    land(&mut w, USAGE, &asked("2026-12-03T03:00:00.000Z"), 200, json!({ "buckets": [] }));
    let later = text(&asked("2026-12-04T09:30:00.000Z"));
    assert!(kept_response(&w.app, Method::Get, USAGE, &later).is_some());
    let other = text(&[("bucket", "day"), ("tz", "UTC")]);
    assert!(kept_response(&w.app, Method::Get, USAGE, &other).is_none());
}

fn kept_value(w: &mut World, source: &str, args: &[Value]) -> Value {
    match start(&mut w.app, &mut w.store, source, args) {
        Some(Ok(Start::Now(value))) => value,
        _ => panic!("the kept source answers at once"),
    }
}

#[test]
fn the_career_list_and_the_bot_choices_are_kept_without_the_written_text() {
    let mut w = world("u1");
    assert_eq!(kept_value(&mut w, "botChoicesKept", &[]), Value::list(vec![]));
    let evidence = json!([{ "id": "e1", "title": "made-up work", "sourceText": "made-up text" }]);
    land(&mut w, "career-evidence", &[], 200, evidence);
    land(
        &mut w,
        "bots",
        &[],
        200,
        json!([{ "id": "b1", "kind": "company", "displayName": "Made-up", "color": "violet" }]),
    );
    write(&mut w);
    assert!(!file(&w).contains("made-up text"), "{}", file(&w));

    let list = kept_value(&mut w, "careerEvidenceKept", &[Value::Number(1.0)]);
    let list = shapes::CareerEvidenceList::from_value(&list).expect("the shape of the list");
    assert_eq!(list.items.len(), 1);
    assert_eq!((list.items[0].title.as_str(), list.items[0].summary.as_str()), ("made-up work", ""));
    assert_ne!(kept_value(&mut w, "botChoicesKept", &[]), Value::list(vec![]));
}
