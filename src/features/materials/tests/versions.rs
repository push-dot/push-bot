use std::cell::Cell;
use std::rc::Rc;

use serde_json::{json, Value as Json};

use crate::app::kit::{ask, error, json as reply, s, world};
use crate::app::world::World;
use crate::shapes;

fn data(v: Json) -> exact_runner::Outcome {
    reply(200, json!({ "data": v }))
}

fn base(path: &str) -> &str {
    path.split('?').next().unwrap_or(path)
}

#[test]
fn versions_are_newest_first_and_mark_the_latest() {
    let mut w = world(|_, _, _| {
        data(json!([
            { "id": "v1", "number": 1, "changeNote": "첫 버전", "createdAt": "2026-12-01T00:00:00Z" },
            { "id": "v3", "number": 3, "changeNote": "세 번째", "createdAt": "2026-12-03T00:00:00Z" },
            { "id": "v2", "number": 2, "changeNote": "", "createdAt": "2026-12-02T00:00:00Z" }
        ]))
    });
    let v: shapes::DocVersionList = ask(&mut w, "docVersions", &[s("d1")]);
    assert_eq!(v.state, "list");
    assert_eq!(v.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["v3", "v2", "v1"]);
    assert_eq!(v.rows.iter().map(|r| r.latest).collect::<Vec<_>>(), [true, false, false]);
    assert_eq!(w.paths(), ["GET /documents/d1/versions"]);
}

fn diff_world() -> World {
    world(|_, path, _| match base(path) {
        "/documents/d1" => data(json!({ "id": "d1", "revision": 4, "latestVersionId": "v3" })),
        "/documents/d1/versions/v3/diff" => data(json!({
            "from": "v1",
            "to": "v3",
            "fromNumber": 1,
            "toNumber": 3,
            "unified": "@@ -1,2 +1,2 @@\n-old\n+new\n same",
            "added": 1,
            "removed": 1
        })),
        _ => error(404, "NOT_FOUND"),
    })
}

#[test]
fn a_diff_compares_the_selected_version_against_the_latest() {
    let mut w = diff_world();
    let v: shapes::VersionDiffView = ask(&mut w, "docVersionDiff", &[s("d1"), s("v1")]);
    assert_eq!((v.from_number, v.to_number, v.added, v.removed), (1.0, 3.0, 1.0, 1.0));
    assert_eq!(
        v.lines.iter().map(|l| (l.sign.as_str(), l.text.as_str())).collect::<Vec<_>>(),
        [("-", "old"), ("+", "new"), (" ", "same")]
    );
    assert_eq!(w.paths(), ["GET /documents/d1", "GET /documents/d1/versions/v3/diff?against=v1"]);
}

#[test]
fn restore_reads_the_revision_and_posts_once() {
    let mut w = world(|_, path, _| match base(path) {
        "/documents/d1" => data(json!({ "id": "d1", "revision": 4 })),
        "/documents/d1/versions/v1/restore" => data(json!({ "document": {}, "version": {} })),
        _ => error(404, "NOT_FOUND"),
    });
    let r: shapes::RestoreReply = ask(&mut w, "restoreVersion", &[s("d1"), s("v1")]);
    assert!(r.ok);
    assert_eq!(w.paths(), ["GET /documents/d1", "POST /documents/d1/versions/v1/restore"]);
    assert_eq!(w.calls[1].body, json!({ "expectedRevision": 4 }));
}

#[test]
fn a_revision_conflict_retries_once_with_the_current_revision() {
    let posts = Rc::new(Cell::new(0));
    let seen = posts.clone();
    let mut w = world(move |_, path, _| match base(path) {
        "/documents/d1" => data(json!({ "id": "d1", "revision": 4 })),
        "/documents/d1/versions/v1/restore" => {
            seen.set(seen.get() + 1);
            if seen.get() == 1 {
                reply(
                    409,
                    json!({ "error": { "code": "REVISION_CONFLICT", "message": "conflict", "details": { "currentRevision": 5 } } }),
                )
            } else {
                data(json!({ "document": {}, "version": {} }))
            }
        }
        _ => error(404, "NOT_FOUND"),
    });
    let r: shapes::RestoreReply = ask(&mut w, "restoreVersion", &[s("d1"), s("v1")]);
    assert!(r.ok);
    assert_eq!(posts.get(), 2);
    assert_eq!(
        w.calls.iter().filter(|c| c.method == "POST").map(|c| c.body.clone()).collect::<Vec<_>>(),
        [json!({ "expectedRevision": 4 }), json!({ "expectedRevision": 5 })]
    );
}

#[test]
fn a_failed_restore_shows_the_server_user_message() {
    let mut w = world(|_, path, _| match base(path) {
        "/documents/d1" => data(json!({ "id": "d1", "revision": 4 })),
        "/documents/d1/versions/v1/restore" => reply(
            409,
            json!({ "error": { "code": "REVISION_CONFLICT", "message": "conflict", "userMessage": "지금은 되돌릴 수 없어요", "details": { "currentRevision": 4 } } }),
        ),
        _ => error(404, "NOT_FOUND"),
    });
    let r: shapes::RestoreReply = ask(&mut w, "restoreVersion", &[s("d1"), s("v1")]);
    assert!(!r.ok);
    assert_eq!(r.error, "지금은 되돌릴 수 없어요");
    assert_eq!(w.paths(), ["GET /documents/d1", "POST /documents/d1/versions/v1/restore"]);
}
