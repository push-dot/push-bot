use exact_runner::Value;
use serde_json::json;

use super::*;
use crate::app::world::{signed_in, World};
use crate::shared::testing::reply;

const FILE: &str = "app:/data/drafts/u1.forms.json";

fn opened() -> World {
    let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
    world.app.user_id = "u1".into();
    world.now = 1_798_000_000_000.0;
    world
}

fn list(texts: &[&str]) -> Value {
    Value::List(texts.iter().map(|text| Value::str(*text)).collect())
}

fn run(world: &mut World, source: &str, args: &[Value]) -> Value {
    let flow = start(source, args).expect("a form draft source");
    match world.run(flow) {
        Reply::Answer(Ok(value)) => value,
        other => panic!("expected an answer, got {other:?}"),
    }
}

fn keep(world: &mut World, key: &str, value: &str, base: &str) {
    run(world, "formKeepDraft", &[Value::str(key), list(&[value]), list(&[base])]);
}

fn read(world: &mut World, key: &str, base: &str) -> shapes::FormDraft {
    let value = run(world, "formDraft", &[Value::str(key), list(&[base])]);
    shapes::FormDraft::from_value(&value).expect("a draft")
}

fn on_disk(world: &World) -> String {
    world.stored.values().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect()
}

#[test]
fn an_unchanged_page_keeps_nothing() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "저장한 소개", "저장한 소개");
    assert!(!world.stored.contains_key(FILE), "{:?}", world.stored.keys());
}

#[test]
fn typed_text_comes_back_and_the_saved_text_is_not_written() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "저장한 소개");
    let draft = read(&mut world, "profile:intro", "저장한 소개");
    assert_eq!((draft.found, draft.stale, draft.fields), (true, false, vec!["새 소개".to_string()]));
    assert!(!on_disk(&world).contains("저장한 소개"), "{}", on_disk(&world));
    assert!(world.calls.is_empty(), "{:?}", world.paths());
}

#[test]
fn a_newer_saved_entry_marks_the_draft_stale() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "저장한 소개");
    assert!(read(&mut world, "profile:intro", "서버에서 고친 소개").stale);
}

#[test]
fn saving_or_discarding_removes_the_draft() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "");
    keep(&mut world, "profile:intro", "", "");
    assert!(!on_disk(&world).contains("새 소개"));
    keep(&mut world, "profile:intro", "새 소개", "");
    assert!(!read(&mut world, "profile:intro", "새 소개").found);
}

#[test]
fn a_resident_number_is_masked_before_it_is_written() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "번호는 900101-1234567 이에요", "");
    assert!(!on_disk(&world).contains("1234567"), "{}", on_disk(&world));
}

#[test]
fn a_draft_is_gone_after_seven_days() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "");
    world.now += KEEP_MS - 1.0;
    assert!(read(&mut world, "profile:intro", "").found);
    world.now += 2.0;
    assert!(!read(&mut world, "profile:intro", "").found);
    assert!(!on_disk(&world).contains("새 소개"), "{}", on_disk(&world));
}

#[test]
fn another_account_reads_nothing_and_the_file_is_removed() {
    let mut first = opened();
    keep(&mut first, "profile:intro", "새 소개", "");
    let mut other = opened();
    other.app.user_id = "u2".into();
    other.stored = first.stored.clone();
    assert!(!read(&mut other, "profile:intro", "").found);
    assert!(!other.stored.contains_key(FILE), "{:?}", other.stored.keys());
}

#[test]
fn signing_out_removes_the_draft() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "");
    assert_eq!(world.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
    assert!(!on_disk(&world).contains("새 소개"));
}

#[test]
fn a_deleted_memory_drops_its_draft_and_other_drafts_stay() {
    let mut world = opened();
    keep(&mut world, "memory:m1", "첫 기억", "");
    keep(&mut world, "memory:m2", "둘째 기억", "");
    keep(&mut world, "profile:intro", "새 소개", "");
    run(&mut world, "formPruneDrafts", &[list(&["memory:m2"])]);
    assert!(!read(&mut world, "memory:m1", "").found);
    assert!(read(&mut world, "memory:m2", "").found);
    assert!(read(&mut world, "profile:intro", "").found);
}

#[test]
fn deleting_the_account_removes_the_draft() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "");
    assert_eq!(world.run(crate::features::auth::AccountDeleted::default()), Reply::SignedOut);
    assert!(!on_disk(&world).contains("새 소개"), "{}", on_disk(&world));
}

#[test]
fn a_401_removes_the_draft() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(
            401,
            json!({ "error": { "code": "UNAUTHORIZED", "message": "UNAUTHORIZED", "details": null } }),
        ))
    });
    world.app.user_id = "u1".into();
    keep(&mut world, "profile:intro", "새 소개", "");
    assert!(on_disk(&world).contains("새 소개"));
    assert!(matches!(world.run(crate::features::auth::AccessFlow::default()), Reply::Access(Ok(_))));
    assert!(!on_disk(&world).contains("새 소개"), "{}", on_disk(&world));
}

#[test]
fn a_restart_with_the_saved_account_reads_the_draft_and_an_unknown_person_keeps_nothing() {
    let mut world = opened();
    keep(&mut world, "profile:intro", "새 소개", "");
    world.app.user_id.clear();
    let session = crate::shared::api::session::Session {
        access_token: "a".into(),
        refresh_token: "r".into(),
        access_expires_at: world.now + 600_000.0,
        user_id: "u1".into(),
    };
    world.store.set("session", &crate::shared::api::session::session_json(&session)).unwrap();
    world.app.take_user(&world.store);
    assert_eq!(world.app.user_id, "u1");
    assert!(read(&mut world, "profile:intro", "").found);
    assert!(world.calls.is_empty(), "{:?}", world.paths());

    let mut unknown = opened();
    unknown.app.user_id.clear();
    unknown.app.take_user(&unknown.store);
    assert!(unknown.app.user_id.is_empty());
    keep(&mut unknown, "profile:intro", "새 소개", "");
    assert!(!unknown.stored.contains_key(FILE), "{:?}", unknown.stored.keys());
}

#[test]
fn the_typed_text_is_only_in_the_draft_file() {
    let mut world = opened();
    let text = "결제서버초안고유문장";
    keep(&mut world, "profile:intro", text, "저장된소개");
    let hits: Vec<_> = world
        .stored
        .iter()
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(text))
        .map(|(path, _)| path.clone())
        .collect();
    assert_eq!(hits, vec![FILE.to_string()], "{hits:?}");
    assert!(!format!("{:?}", world.app.logs).contains(text));
    assert!(!format!("{:?}", world.app.startup).contains(text));
    for name in ["session", "invite", "push-token", "notice", "transfer-notice", "legal", "terms-seen"] {
        assert!(world.store.read(name).ok().flatten().is_none_or(|kept| !kept.contains(text)), "{name}");
    }
    assert!(world.calls.is_empty(), "{:?}", world.paths());
}

#[test]
fn a_career_list_comes_back_as_it_was_typed() {
    let mut world = opened();
    let one = shapes::MyCareerDraft {
        key: "new-0".into(),
        company: "모아페이".into(),
        role: "백엔드".into(),
        start: "2021.03".into(),
        end: String::new(),
        current: true,
        description: "결제".into(),
    };
    let typed = Value::List(vec![one.to_value()].into());
    let none = Value::List(Vec::new().into());
    run(&mut world, "careerKeepDraft", &[typed, none.clone()]);
    let value = run(&mut world, "careerDraft", &[none]);
    let draft = shapes::CareerFormDraft::from_value(&value).expect("a draft");
    assert_eq!(draft.items, vec![one]);
}
