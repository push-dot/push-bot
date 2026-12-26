use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{json, Value as Json};

use crate::app::kit::{ask, calls, error, fails, json as reply, n, offline, s, start, world};
use crate::app::world::World;
use crate::shapes;
use crate::shapes::ContractValue;
use crate::shared::api::errors::ErrorKind;

fn file(id: &str) -> Json {
    json!({
        "kind": "file", "id": id, "title": id, "mimeType": "x", "size": 1, "pageCount": null,
        "origin": "UPLOAD", "createdBy": null, "updatedAt": "2026-11-02T00:00:00Z"
    })
}

fn docs(ids: &[&str], next: Option<&str>) -> Json {
    json!({
        "counts": { "doc": 3, "bookmark": 0, "link": 0 },
        "sections": [{ "section": "doc", "items": ids.iter().map(|id| file(id)).collect::<Vec<_>>(), "nextCursor": next }]
    })
}

fn data(v: Json) -> exact_runner::Outcome {
    reply(200, json!({ "data": v }))
}

fn query(path: &str, key: &str) -> Option<String> {
    let url = url::Url::parse(&format!("https://x{path}")).ok()?;
    url.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.into_owned())
}

fn ids(v: &shapes::MaterialsView) -> Vec<String> {
    v.rows.iter().filter(|r| r.r#type == "material").map(|r| r.id.clone()).collect()
}

fn load(w: &mut World, tab: &str, q: &str, epoch: f64) -> shapes::MaterialsView {
    ask(w, "materials", &[s(tab), s(q), n(epoch)])
}

fn more(w: &mut World, tab: &str, q: &str, epoch: f64) -> bool {
    ask::<shapes::MoreDone>(w, "moreMaterials", &[s(tab), s(q), n(epoch)]).ok
}

fn cursors(w: &World) -> Vec<Option<String>> {
    w.calls.iter().map(|c| query(&c.path, "cursor")).collect()
}

#[test]
fn chat_materials_asks_only_for_that_bots_chat() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    let v: shapes::MaterialsView = ask(&mut w, "chatMaterials", &[s("b1")]);
    assert_eq!(ids(&v), ["a"]);
    assert_eq!(w.paths(), ["GET /materials?bot=b1"]);
}

#[test]
fn career_evidence_maps_pending_to_the_review_label() {
    let mut w = world(|_, _, _| {
        data(json!([
            {
                "id": "e1", "revision": 1, "kind": "PROJECT", "title": "프로젝트",
                "sourceText": "Code 세션에서 로그인 흐름을 고쳤어요. 저장소: ada/app PR: https://github.com/ada/app/pull/7 바뀐 파일 2개: src/a.ts, src/b.ts", "sourceUrl": "https://github.com/ada/app/pull/7",
                "skills": ["Rust"], "verificationStatus": "PENDING",
                "provenance": { "codeSessionId": "cs1", "prUrl": "https://github.com/ada/app/pull/7" },
                "supersedesId": null, "archived": false,
                "createdAt": "2026-12-01T00:00:00Z", "updatedAt": "2026-12-01T00:00:00Z"
            },
            {
                "id": "e2", "revision": 1, "kind": "PROJECT", "title": "다른 프로젝트",
                "sourceText": "요약", "sourceUrl": null, "skills": [],
                "verificationStatus": "USER_PROVIDED", "provenance": {},
                "supersedesId": null, "archived": false,
                "createdAt": "2026-12-01T00:00:00Z", "updatedAt": "2026-12-01T00:00:00Z"
            }
        ]))
    });
    let v: shapes::CareerEvidenceList = ask(&mut w, "careerEvidence", &[n(1.0)]);
    assert_eq!(v.items.len(), 2);
    assert_eq!(v.items[0].status_label, "확인 필요");
    assert!(v.items[0].needs_review);
    assert_eq!(v.items[0].source_url, "https://github.com/ada/app/pull/7");
    assert_eq!(
        v.items[0].summary_lines,
        "Code 세션에서 로그인 흐름을 고쳤어요.\n저장소 ada/app\nPR #7\n바뀐 파일 2개"
    );
    assert_eq!(v.items[1].summary_lines, "요약");
    assert_eq!(v.items[1].status_label, "");
    assert!(!v.items[1].needs_review);
}

#[test]
fn saving_an_edit_creates_a_replacement_then_archives_the_draft() {
    let mut w = world(|_, _, _| data(json!({ "id": "new" })));
    let saved: shapes::EvidenceSaveReply = ask(
        &mut w,
        "saveCareerEvidence",
        &[
            s("e1"),
            n(1.0),
            s("PROJECT"),
            s("제목"),
            s("내용"),
            s("https://github.com/ada/app"),
            Vec::<String>::new().to_value(),
        ],
    );
    assert!(saved.ok);
    assert!(saved.created);
    assert_eq!(w.paths(), ["POST /career-evidence", "POST /career-evidence/e1/archive"]);
}

#[test]
fn more_fetches_only_the_next_page_and_appends_it() {
    let mut w = world(|_, path, _| {
        if query(path, "cursor").as_deref() == Some("c1") {
            data(docs(&["c"], None))
        } else {
            data(docs(&["a", "b"], Some("c1")))
        }
    });
    assert_eq!(ids(&load(&mut w, "doc", "", 1.0)), ["a", "b"]);
    assert!(more(&mut w, "doc", "", 1.0));
    assert_eq!(ids(&load(&mut w, "doc", "", 1.0)), ["a", "b", "c"]);
    assert_eq!(cursors(&w), [None, Some("c1".into())]);
}

#[test]
fn a_failed_more_keeps_the_list_and_reports_it_and_can_be_tried_again() {
    let fail = Rc::new(Cell::new(true));
    let failing = fail.clone();
    let mut w = world(move |_, path, _| match query(path, "cursor") {
        Some(_) if failing.get() => offline("net"),
        Some(_) => data(docs(&["c"], None)),
        None => data(docs(&["a"], Some("c1"))),
    });
    load(&mut w, "doc", "", 1.0);
    assert!(!more(&mut w, "doc", "", 1.0));
    assert_eq!(ids(&load(&mut w, "doc", "", 1.0)), ["a"]);
    fail.set(false);
    assert!(more(&mut w, "doc", "", 1.0));
    assert_eq!(ids(&load(&mut w, "doc", "", 1.0)), ["a", "c"]);
}

#[test]
fn a_new_epoch_or_query_starts_over_and_the_same_ones_read_the_cache() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    load(&mut w, "doc", "", 1.0);
    load(&mut w, "doc", "", 1.0);
    assert_eq!(w.calls.len(), 1);
    load(&mut w, "doc", "", 2.0);
    load(&mut w, "doc", "토스", 2.0);
    assert_eq!(
        w.calls.iter().map(|c| query(&c.path, "q")).collect::<Vec<_>>(),
        [None, None, Some("토스".into())]
    );
}

#[test]
fn a_failed_load_throws_so_the_screen_keeps_what_it_shows() {
    let mut w = world(|_, _, _| offline("net"));
    assert_eq!(fails(&mut w, "materials", &[s("all"), s(""), n(1.0)]).kind, ErrorKind::Network);
}

#[test]
fn the_all_tab_has_no_next_page_and_clear_drops_the_list() {
    let mut w = world(|_, _, _| data(docs(&["a"], Some("c1"))));
    load(&mut w, "all", "", 1.0);
    assert!(more(&mut w, "all", "", 1.0));
    assert_eq!(w.calls.len(), 1);
    w.app.library().materials.clear();
    load(&mut w, "all", "", 1.0);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_sign_in_or_out_drops_the_list_and_the_staged_materials() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    load(&mut w, "doc", "", 1.0);
    ask::<shapes::StageReply>(&mut w, "stageAttachment", &[s("push"), s("file"), s("f1"), s("이력서")]);
    assert_eq!(w.app.library().stage.peek("push").len(), 1);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    assert!(w.app.library().stage.peek("push").is_empty());
    load(&mut w, "doc", "", 1.0);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn the_empty_bookmark_tab_opens_the_posting_list() {
    let mut w = world(|_, _, _| data(json!({ "counts": { "doc": 0, "bookmark": 0, "link": 0 }, "sections": [] })));
    let v = load(&mut w, "bookmark", "", 1.0);
    assert_eq!(
        (v.state.as_str(), v.action_label.as_str(), v.app_url.as_str()),
        ("empty", "공고 둘러보기", "push://postings")
    );
}

fn gated() -> (World, Rc<RefCell<HashSet<usize>>>) {
    let mut w = world(|_, path, _| {
        let tab = query(path, "tab").unwrap_or_default();
        match query(path, "cursor") {
            Some(_) => data(docs(&["next"], None)),
            None => data(docs(&[&format!("{tab}-1")], Some("c1"))),
        }
    });
    let held = Rc::new(RefCell::new(HashSet::new()));
    let gate = held.clone();
    w.hold = Box::new(move |call| gate.borrow().contains(&call));
    (w, held)
}

#[test]
fn a_slower_read_of_the_tab_left_does_not_replace_the_list_of_the_tab_shown() {
    let (mut w, held) = gated();
    held.borrow_mut().extend([0, 1]);
    let first = w.spawn(start("materials", &[s("doc"), s(""), n(1.0)]));
    let second = w.spawn(start("materials", &[s("link"), s(""), n(1.0)]));
    w.settle();
    held.borrow_mut().remove(&1);
    w.settle();
    assert!(w.done.contains_key(&second));
    held.borrow_mut().remove(&0);
    w.settle();
    assert!(w.done.contains_key(&first));
    assert_eq!(ids(&load(&mut w, "link", "", 1.0)), ["link-1"]);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_next_page_that_arrives_after_the_list_was_replaced_is_dropped() {
    let (mut w, held) = gated();
    load(&mut w, "doc", "", 1.0);
    held.borrow_mut().insert(1);
    let pending = w.spawn(start("moreMaterials", &[s("doc"), s(""), n(1.0)]));
    w.settle();
    load(&mut w, "link", "", 1.0);
    held.borrow_mut().clear();
    w.settle();
    assert!(w.done.contains_key(&pending));
    assert_eq!(ids(&load(&mut w, "link", "", 1.0)), ["link-1"]);
}

#[test]
fn a_read_that_started_before_a_sign_out_asks_again_for_the_next_person() {
    let (mut w, held) = gated();
    held.borrow_mut().insert(0);
    let pending = w.spawn(start("materials", &[s("doc"), s(""), n(1.0)]));
    w.settle();
    w.app.library().materials.clear();
    held.borrow_mut().clear();
    w.settle();
    let v: shapes::MaterialsView = crate::app::kit::answer(w.done.remove(&pending).unwrap());
    assert_eq!(ids(&v), ["doc-1"]);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn list_sends_tab_q_and_cursor_as_the_query() {
    let mut w = world(|_, path, _| {
        if query(path, "cursor").is_some() {
            data(docs(&[], None))
        } else {
            data(docs(&["a"], Some("c1")))
        }
    });
    load(&mut w, "doc", " 토스 ", 1.0);
    more(&mut w, "doc", " 토스 ", 1.0);
    let url = url::Url::parse(&format!("https://x{}", w.calls[1].path)).unwrap();
    assert_eq!(w.calls[1].method, "GET");
    assert_eq!(url.path(), "/materials");
    assert_eq!(
        url.query_pairs().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(),
        ["tab=doc", "q=토스", "cursor=c1"]
    );
}

#[test]
fn get_remove_and_restore_address_materials_kind_id() {
    let mut w = world(|_, _, _| data(json!("ok")));
    ask::<shapes::MaterialDetailView>(&mut w, "materialDetail", &[s("file"), s("f 1")]);
    ask::<shapes::ReplyHome>(&mut w, "removeMaterial", &[s("link"), s("l1"), s("블로그")]);
    ask::<shapes::ReplyHome>(&mut w, "restoreMaterial", &[s("posting"), s("p1")]);
    assert_eq!(
        w.paths(),
        ["GET /materials/file/f%201", "DELETE /materials/link/l1", "POST /materials/posting/p1/restore"]
    );
}

#[test]
fn add_link_posts_the_url_kind_and_ai_read_to_me_links() {
    let mut w = world(|_, _, _| data(json!({})));
    let r: shapes::LinkReply = ask(&mut w, "addLink", &[s("https://seojun.dev"), s("blog")]);
    assert!(r.ok);
    ask::<shapes::LinkReply>(&mut w, "addLink", &[s("https://seojun.dev"), s("")]);
    assert_eq!(
        calls(&w),
        [
            (
                "POST".into(),
                "/me/links".into(),
                json!({ "url": "https://seojun.dev", "kind": "blog", "aiRead": true })
            ),
            ("POST".into(), "/me/links".into(), json!({ "url": "https://seojun.dev", "aiRead": true })),
        ]
    );
    let r: shapes::LinkReply = ask(&mut world(|_, _, _| error(500, "X")), "addLink", &[s("https://x.dev"), s("")]);
    assert_eq!((r.ok, r.error.as_str()), (false, "링크를 추가하지 못했어요"));
}

#[test]
fn a_cited_material_answers_the_cited_words_and_other_failures_the_delete_copy() {
    let r: shapes::ReplyHome = ask(&mut world(|_, _, _| error(409, "CITED")), "removeMaterial", &[s("file"), s("f1"), s("이력서")]);
    assert_eq!((r.ok, r.error.as_str()), (false, "경력 기록에서 쓰고 있어 지울 수 없어요"));
    let r: shapes::ReplyHome = ask(&mut world(|_, _, _| error(500, "X")), "removeMaterial", &[s("file"), s("f1"), s("이력서")]);
    assert_eq!(
        r.error,
        crate::features::materials::delete_copy("ko", crate::shared::api::contract::MaterialKind::File, "이력서").failed
    );
    let r: shapes::ReplyHome = ask(&mut world(|_, _, _| error(500, "X")), "restoreMaterial", &[s("file"), s("f1")]);
    assert_eq!((r.ok, r.error.as_str()), (false, "되돌리지 못했어요"));
}

#[test]
fn a_posting_detail_opens_in_the_push_app_and_a_link_at_its_address_and_a_failed_read_is_not_found() {
    let posting = json!({
        "kind": "posting", "id": "p1", "title": "백엔드", "company": "토스", "deadline": null, "closed": false,
        "careerMin": null, "careerMax": null, "employmentType": null, "location": null, "bookmarkedAt": "2026-11-01T00:00:00Z", "usedBy": []
    });
    let v: shapes::MaterialDetailView = ask(&mut world(move |_, _, _| data(posting.clone())), "materialDetail", &[s("posting"), s("p1")]);
    assert_eq!((v.found, v.open_app_url.as_str()), (true, "push://postings/p1"));
    assert_eq!(v.open_url, "https://personal.push.devcyjoon.tech/postings/p1");
    let link = json!({
        "kind": "link", "id": "l1", "title": "블로그", "url": "https://seojun.dev/a", "host": "seojun.dev", "linkKind": "blog",
        "addedAt": "2026-11-01T00:00:00Z", "lastCheckedAt": null, "lastCheckOk": null, "usedBy": []
    });
    let v: shapes::MaterialDetailView = ask(&mut world(move |_, _, _| data(link.clone())), "materialDetail", &[s("link"), s("l1")]);
    assert_eq!((v.open_url.as_str(), v.open_app_url.as_str()), ("https://seojun.dev/a", ""));
    let v: shapes::MaterialDetailView = ask(&mut world(|_, _, _| error(404, "NOT_FOUND")), "materialDetail", &[s("file"), s("f1")]);
    assert_eq!((v.found, v.kind.as_str(), v.id.as_str()), (false, "file", "f1"));
}

#[test]
fn bot_choices_name_each_bot_with_its_palette_and_push_by_its_alias() {
    let mut w = world(|_, _, _| {
        reply(
            200,
            json!({ "data": [
                { "id": "b0", "kind": "push", "displayName": "Push", "color": null },
                { "id": "b1", "kind": "company", "displayName": "토스 Bot", "color": "blue" },
            ], "page": { "hasMore": false, "nextCursor": null } }),
        )
    });
    let list: Vec<shapes::BotChoice> = ask(&mut w, "botChoices", &[]);
    assert_eq!(
        list.iter()
            .map(|b| (b.id.as_str(), b.name.as_str(), b.kind.as_str(), b.color.as_str()))
            .collect::<Vec<_>>(),
        [("push", "Push", "push", ""), ("b1", "토스 Bot", "company", "blue"),]
    );
    assert_eq!(list[0].body, "push.botBody");
    assert_ne!(list[1].body, list[0].body);
    assert_eq!(w.paths(), ["GET /bots"]);
    assert_eq!(fails(&mut world(|_, _, _| error(500, "X")), "botChoices", &[]).status, 500);
}

#[test]
fn link_draft_and_title_info_answer_without_a_request() {
    let mut w = world(|_, _, _| panic!("no request"));
    let d: shapes::LinkDraft = ask(&mut w, "linkDraft", &[s("github.com/octocat"), s("")]);
    assert_eq!((d.full.as_str(), d.kind.as_str(), d.valid), ("https://github.com/octocat", "github", true));
    let d: shapes::LinkDraft = ask(&mut w, "linkDraft", &[s(""), s("")]);
    assert_eq!(d.kind, "");
    let d: shapes::LinkDraft = ask(&mut w, "linkDraft", &[s("seojun.dev"), s("blog")]);
    assert_eq!(d.kind, "blog");
    let t: shapes::TitleInfo = ask(&mut w, "titleInfo", &[s(&"가".repeat(41))]);
    assert_eq!((t.count, t.over), (41.0, true));
    let r: shapes::StageReply = ask(&mut w, "stageAttachment", &[s("b1"), s("link"), s("l1"), s("블로그")]);
    assert!(r.ok);
    assert_eq!(w.app.library().stage.peek("b1")[0].title, "블로그");
}

#[test]
fn an_unknown_kind_or_tab_is_refused_without_a_request() {
    let mut w = world(|_, _, _| panic!("no request"));
    assert_eq!(fails(&mut w, "materials", &[s("nope"), s(""), n(1.0)]).code, "INVALID_RESPONSE");
    assert_eq!(fails(&mut w, "materialDetail", &[s("nope"), s("x")]).code, "INVALID_RESPONSE");
}

#[test]
fn a_document_share_link_reads_its_expiry_and_can_be_revoked() {
    let mut w = world(|_, path, _| {
        assert!(path.starts_with("/documents/d1/share"), "{path}");
        data(json!({
            "token": "t",
            "path": "/api/v1/documents/shared/t",
            "versionId": "v1",
            "createdAt": "2026-12-21T06:00:00Z",
            "expiresAt": "2026-12-28T06:00:00Z"
        }))
    });
    let link: shapes::DocShareLink = ask(&mut w, "docShareLink", &[s("d1")]);
    assert!(link.ok);
    assert_eq!(link.path, "/api/v1/documents/shared/t");
    assert_eq!(link.expires_at, "12월 28일 오후 3:00");

    let mut w = world(|_, _, _| data(json!({ "revoked": true })));
    let revoked: shapes::DocShareRevoke = ask(&mut w, "docShareRevoke", &[s("d1")]);
    assert!(revoked.ok);
    assert!(revoked.revoked);
}

#[test]
fn dated_rows_and_facts_read_the_device_zone_and_korea_when_it_is_unknown() {
    let at = "2026-11-09T03:00:00Z";
    let mut item = file("f1");
    item["updatedAt"] = json!(at);
    let page = json!({ "counts": { "doc": 1, "bookmark": 0, "link": 0 }, "sections": [{ "section": "doc", "items": [item.clone()], "nextCursor": null }] });
    let mut detail = item;
    detail["usedBy"] = json!([]);
    let mut w = world(move |_, path, _| {
        if path.starts_with("/materials?") {
            data(page.clone())
        } else {
            data(detail.clone())
        }
    });
    w.now = 1_794_000_000_000.0;
    let sub = |w: &mut World| load(w, "doc", "", 1.0).rows[1].sub.clone();
    let edited = |w: &mut World| {
        let v: shapes::MaterialDetailView = ask(w, "materialDetail", &[s("file"), s("f1")]);
        v.facts.iter().find(|f| f.label == "수정").unwrap().value.clone()
    };
    assert!(sub(&mut w).starts_with("11월 9일"));
    assert_eq!(edited(&mut w), "11월 9일 오후 12:00");
    w.app.zone = crate::shared::utils::time::Zone::new(-300);
    assert!(sub(&mut w).starts_with("11월 8일"));
    assert_eq!(edited(&mut w), "11월 8일 오후 10:00");
}

fn cache_keys(w: &World) -> Vec<String> {
    w.stored.keys().filter(|k| k.starts_with(crate::app::cache::DIR)).cloned().collect()
}

#[test]
fn offline_shows_the_last_list_and_when_it_was_saved() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, _, _| if flag.get() { data(docs(&["a"], None)) } else { offline("net") });
    w.app.user_id = "u1".into();
    let first = load(&mut w, "doc", "", 1.0);
    assert_eq!(ids(&first), ["a"]);
    assert_eq!(first.updated_at, "");
    assert!(!cache_keys(&w).is_empty());

    w.app.library().materials.clear();
    w.app.user_id.clear();
    online.set(false);
    let cached = load(&mut w, "doc", "", 1.0);
    assert_eq!(ids(&cached), ["a"]);
    assert_eq!(
        cached.updated_at,
        crate::app::cache::updated_line_in("ko", w.now, crate::shared::utils::time::KOREA)
    );
}

#[test]
fn a_cache_older_than_seven_days_or_from_another_version_is_not_used() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, _, _| if flag.get() { data(docs(&["a"], None)) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);

    w.app.library().materials.clear();
    online.set(false);
    w.advance(8.0 * crate::shared::utils::constants::DAY_MS);
    assert_eq!(fails(&mut w, "materials", &[s("doc"), s(""), n(1.0)]).kind, ErrorKind::Network);

    let online_again = Rc::new(Cell::new(true));
    let flag_again = online_again.clone();
    let mut w = world(move |_, _, _| if flag_again.get() { data(docs(&["a"], None)) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    w.app.version = "2.0.0".into();
    w.app.library().materials.clear();
    online_again.set(false);
    assert_eq!(fails(&mut w, "materials", &[s("doc"), s(""), n(1.0)]).kind, ErrorKind::Network);
}

#[test]
fn signing_out_clears_the_saved_lists() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    assert!(!cache_keys(&w).is_empty());
    w.run(crate::features::auth::SignOut::default());
    assert!(cache_keys(&w).is_empty());
}

#[test]
fn a_session_ending_clears_the_saved_lists_before_the_next_read() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, _, _| if flag.get() { data(docs(&["a"], None)) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    w.app.library().materials.clear();
    online.set(false);
    assert_eq!(fails(&mut w, "materials", &[s("doc"), s(""), n(1.0)]).kind, ErrorKind::Network);
    assert!(cache_keys(&w).is_empty());
}

#[test]
fn another_user_signing_in_drops_the_previous_users_cache() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    assert!(cache_keys(&w).iter().any(|k| k.contains("u1")));

    w.app.user_id = "u2".into();
    w.app.library().materials.clear();
    load(&mut w, "doc", "", 2.0);
    let keys = cache_keys(&w);
    assert!(!keys.iter().any(|k| k.contains("u1")), "{keys:?}");
    assert!(keys.iter().any(|k| k.contains("u2")), "{keys:?}");
}

#[test]
fn deleting_the_account_clears_the_saved_lists() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    assert!(!cache_keys(&w).is_empty());
    w.run(crate::features::auth::AccountDeleted::default());
    assert!(cache_keys(&w).is_empty());
}

#[test]
fn a_second_account_sees_nothing_of_the_first_when_its_first_request_fails() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, _, _| if flag.get() { data(docs(&["a"], None)) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    w.run(crate::features::auth::SignOut::default());
    online.set(false);
    w.app.user_id = "u2".into();
    assert_eq!(fails(&mut w, "materials", &[s("doc"), s(""), n(2.0)]).kind, ErrorKind::Network);
    assert!(cache_keys(&w).is_empty());
}

#[test]
fn a_broken_saved_list_is_ignored() {
    let mut w = world(|_, _, _| offline("net"));
    w.app.user_id = "u1".into();
    w.stored.insert(format!("{}/u1.json", crate::app::cache::DIR), b"{not json".to_vec());
    assert_eq!(fails(&mut w, "materials", &[s("doc"), s(""), n(1.0)]).kind, ErrorKind::Network);
}

#[test]
fn a_resident_number_in_a_title_is_masked_in_the_saved_list() {
    let mut w = world(|_, _, _| data(docs(&["주민번호 600101-1234567"], None)));
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    let saved: String = w.stored.values().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect();
    assert!(saved.contains("600101-1") && !saved.contains("1234567"), "{saved}");
}

#[test]
fn a_search_for_a_resident_number_leaves_no_trace_in_the_saved_list() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "600101-1234567", 1.0);
    assert!(w.stored.values().all(|bytes| !String::from_utf8_lossy(bytes).contains("600101")));
}

#[test]
fn a_refused_read_takes_the_kept_materials_from_the_phone() {
    for status in [401, 403] {
        let refuse = std::rc::Rc::new(std::cell::Cell::new(false));
        let flag = refuse.clone();
        let mut w = world(move |_, _, _| if flag.get() { error(status, "X") } else { data(docs(&["a"], None)) });
        w.app.user_id = "u1".into();
        load(&mut w, "all", "", 1.0);
        let kept = |w: &World| w.stored.values().any(|text| String::from_utf8_lossy(text).contains("\"all|\""));
        assert!(kept(&w));
        refuse.set(true);
        assert_eq!(fails(&mut w, "materials", &[s("all"), s(""), n(2.0)]).status, status);
        assert!(!kept(&w), "{status}");
    }
}

fn kept(w: &mut World, tab: &str) -> shapes::MaterialsView {
    ask(w, "materialsKept", &[s(tab), s("")])
}

fn after_a_read_as_u1() -> World {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    w.app.user_id = "u1".into();
    load(&mut w, "doc", "", 1.0);
    w.app.library().materials.clear();
    w
}

#[test]
fn the_kept_list_answers_without_asking_the_server_and_only_for_its_own_tab() {
    let mut w = after_a_read_as_u1();
    w.app.user_id.clear();
    let asked = w.calls.len();
    let view = kept(&mut w, "doc");
    assert_eq!((ids(&view), view.tab.as_str(), view.updated_at.as_str()), (vec!["a".to_string()], "doc", ""));
    assert_eq!(kept(&mut w, "link").state, "");
    assert_eq!(w.calls.len(), asked);
}

#[test]
fn a_phone_with_nothing_kept_answers_no_list() {
    let mut w = world(|_, _, _| data(docs(&["a"], None)));
    w.app.user_id = "u1".into();
    assert_eq!(kept(&mut w, "doc").state, "");
    assert!(w.calls.is_empty());
}

#[test]
fn the_list_kept_for_another_account_is_not_shown_and_is_removed() {
    let mut w = after_a_read_as_u1();
    w.app.user_id = "u2".into();
    assert_eq!(kept(&mut w, "doc").state, "");
    assert_eq!(cache_keys(&w), Vec::<String>::new());
}

#[test]
fn the_kept_list_is_gone_after_sign_out() {
    let mut w = after_a_read_as_u1();
    w.run(crate::features::auth::SignOut::default());
    w.app.user_id.clear();
    assert_eq!(kept(&mut w, "doc").state, "");
    assert_eq!(cache_keys(&w), Vec::<String>::new());
}
