use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{json, Value as Json};

use crate::app::kit::{answer, ask, error, fails, json as reply, n, offline, s, start, world};
use crate::app::world::World;
use crate::shapes;
use crate::shared::api::errors::ErrorKind;
use crate::shared::utils::time::Zone;

fn app(id: &str, stage: &str, applied_at: Option<&str>) -> Json {
    json!({
        "id": id, "revision": 1, "jobId": format!("job-{id}"), "company": "푸시", "title": format!("공고 {id}"),
        "stage": stage, "appliedAt": applied_at, "createdAt": "2026-10-01T00:00:00Z"
    })
}

const APPLIED: Option<&str> = Some("2026-10-14T00:00:00Z");

fn list(items: Vec<Json>, next: Option<&str>, total: Option<f64>) -> exact_runner::Outcome {
    reply(
        200,
        json!({ "data": items, "page": { "nextCursor": next, "hasMore": next.is_some(), "total": total } }),
    )
}

fn pages(path: &str) -> exact_runner::Outcome {
    if path.contains("cursor=c1") {
        list(vec![app("3", "OFFER", APPLIED)], None, Some(3.0))
    } else {
        list(vec![app("1", "APPLIED", APPLIED), app("2", "READY", None)], Some("c1"), Some(3.0))
    }
}

fn load(w: &mut World, epoch: f64) -> shapes::ApplicationsView {
    ask(w, "applications", &[n(epoch)])
}

fn more(w: &mut World, epoch: f64) -> bool {
    ask::<shapes::DoneHome>(w, "moreApplications", &[n(epoch)]).ok
}

fn ids(v: &shapes::ApplicationsView) -> Vec<String> {
    v.rows.iter().map(|r| r.id.clone()).collect()
}

#[test]
fn asks_for_the_applied_list_and_drops_applications_that_were_never_sent() {
    let mut w = world(|_, path, _| pages(path));
    let v = load(&mut w, 0.0);
    assert_eq!(w.paths(), ["GET /applications?limit=50&applied=true"]);
    assert_eq!(ids(&v), ["1"]);
    assert_eq!((v.total, v.has_more), (3.0, true));
}

#[test]
fn a_row_carries_the_badge_the_meta_line_and_both_posting_links() {
    let mut w = world(|_, path, _| pages(path));
    let row = load(&mut w, 0.0).rows.remove(0);
    assert_eq!(
        (row.label.as_str(), row.meta.as_str(), row.badge.as_str(), row.solid, row.app_url.as_str()),
        ("푸시 공고 1 지원함", "푸시 · 10월 14일", "지원함", false, "push://postings/job-1")
    );
}

#[test]
fn more_appends_the_next_page_by_cursor_and_stops_at_the_last_page() {
    let mut w = world(|_, path, _| pages(path));
    load(&mut w, 0.0);
    more(&mut w, 0.0);
    let v = load(&mut w, 0.0);
    assert_eq!(ids(&v), ["1", "3"]);
    assert!(!v.has_more);
    more(&mut w, 0.0);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_next_page_that_fails_answers_not_ok_keeps_the_list_and_the_next_more_reads_that_page_again() {
    let fail = Rc::new(Cell::new(true));
    let failing = fail.clone();
    let mut w = world(move |_, path, _| {
        if failing.get() && path.contains("cursor=c1") {
            error(500, "X")
        } else {
            pages(path)
        }
    });
    load(&mut w, 0.0);
    assert!(!more(&mut w, 0.0));
    assert_eq!(ids(&load(&mut w, 0.0)), ["1"]);
    fail.set(false);
    assert!(more(&mut w, 0.0));
    assert_eq!(ids(&load(&mut w, 0.0)), ["1", "3"]);
    assert_eq!(w.calls.len(), 3);
}

#[test]
fn a_row_opens_the_posting_by_its_posting_id_and_the_jobs_row_id_only_when_the_server_sends_none() {
    let mut with_posting = app("1", "APPLIED", APPLIED);
    with_posting["postingId"] = json!("post-1");
    let mut w = world(move |_, _, _| list(vec![with_posting.clone(), app("2", "APPLIED", APPLIED)], None, Some(2.0)));
    let rows = load(&mut w, 0.0).rows;
    assert_eq!(
        rows.iter()
            .map(|r| (r.app_url.as_str(), r.web_url.split("/postings/").nth(1).unwrap_or_default()))
            .collect::<Vec<_>>(),
        [("push://postings/post-1", "post-1"), ("push://postings/job-2", "job-2")]
    );
}

#[test]
fn an_application_with_a_null_posting_id_has_no_posting_link() {
    let mut a = app("1", "APPLIED", APPLIED);
    a["postingId"] = Json::Null;
    let mut w = world(move |_, _, _| list(vec![a.clone()], None, Some(1.0)));
    let row = load(&mut w, 0.0).rows.remove(0);
    assert_eq!((row.source_url.as_str(), row.app_url.as_str(), row.web_url.as_str()), ("", "", ""));
}

#[test]
fn a_row_answers_the_original_link_the_list_gave_http_only_and_never_asks_for_the_job() {
    let with = |id: &str, source: Json| {
        let mut a = app(id, "APPLIED", APPLIED);
        a["postingId"] = Json::Null;
        a["sourceUrl"] = source;
        a
    };
    let items = vec![
        with("1", json!("https://careers.example.com/1")),
        with("2", json!("javascript:alert(1)")),
        with("3", Json::Null),
        with("4", json!("https://velog.io/@seojun/post")),
    ];
    let mut w = world(move |_, _, _| list(items.clone(), None, Some(4.0)));
    let rows = load(&mut w, 0.0).rows;
    assert_eq!(
        rows.iter().map(|r| r.source_url.as_str()).collect::<Vec<_>>(),
        ["https://careers.example.com/1", "", "", "https://velog.io/@seojun/post"]
    );
    assert_eq!(w.calls.len(), 1);
}

#[test]
fn reading_the_same_epoch_again_makes_no_request_and_a_new_epoch_reads_the_list_again() {
    let mut w = world(|_, path, _| pages(path));
    load(&mut w, 0.0);
    load(&mut w, 0.0);
    assert_eq!(w.calls.len(), 1);
    assert_eq!(ids(&load(&mut w, 1.0)), ["1"]);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_read_that_runs_into_its_time_limit_leaves_the_list_that_is_on_the_screen() {
    let silent = Rc::new(Cell::new(false));
    let on = silent.clone();
    let mut w = world(move |_, path, _| {
        if on.get() {
            exact_runner::Outcome::Failed {
                kind: exact_runner::FailureKind::Timeout,
                message: String::new(),
            }
        } else {
            pages(path)
        }
    });
    load(&mut w, 0.0);
    silent.set(true);
    assert_eq!(ids(&load(&mut w, 1.0)), ["1"]);
}

#[test]
fn a_new_epoch_reads_as_many_pages_as_had_been_scrolled() {
    let mut w = world(|_, path, _| pages(path));
    load(&mut w, 0.0);
    more(&mut w, 0.0);
    let v = load(&mut w, 1.0);
    assert_eq!(ids(&v), ["1", "3"]);
    assert!(!v.has_more);
    assert_eq!(w.calls.len(), 4);
}

#[test]
fn a_refresh_stops_when_the_server_repeats_a_cursor_or_sends_an_empty_page() {
    let looping = Rc::new(Cell::new(false));
    let on = looping.clone();
    let mut w = world(move |_, path, _| {
        if on.get() && path.contains("cursor=c1") {
            reply(200, json!({ "data": [], "page": { "nextCursor": "c1", "hasMore": true, "total": 9 } }))
        } else {
            pages(path)
        }
    });
    load(&mut w, 0.0);
    more(&mut w, 0.0);
    looping.set(true);
    assert_eq!(ids(&load(&mut w, 1.0)), ["1"]);
}

fn gated(route: impl Fn(&str) -> exact_runner::Outcome + 'static) -> (World, Rc<RefCell<HashSet<usize>>>) {
    let mut w = world(move |_, path, _| route(path));
    let held = Rc::new(RefCell::new(HashSet::new()));
    let gate = held.clone();
    w.hold = Box::new(move |call| gate.borrow().contains(&call));
    (w, held)
}

#[test]
fn a_next_page_read_before_the_list_was_read_again_is_not_added_to_the_new_list() {
    let (mut w, held) = gated(pages);
    load(&mut w, 0.0);
    held.borrow_mut().insert(1);
    let pending = w.spawn(start("moreApplications", &[n(0.0)]));
    w.settle();
    let v = load(&mut w, 1.0);
    held.borrow_mut().clear();
    w.settle();
    assert!(w.done.contains_key(&pending));
    assert_eq!(ids(&v), ["1"]);
    let after = load(&mut w, 1.0);
    assert_eq!(ids(&after), ["1"]);
    assert!(after.has_more);
}

#[test]
fn a_failed_first_read_keeps_the_old_list_and_the_next_read_retries() {
    let fail = Rc::new(Cell::new(true));
    let failing = fail.clone();
    let mut w = world(move |_, path, _| if failing.get() { error(500, "X") } else { pages(path) });
    assert_eq!(fails(&mut w, "applications", &[n(0.0)]).status, 500);
    fail.set(false);
    assert_eq!(load(&mut w, 0.0).rows.len(), 1);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn an_empty_list_has_no_rows_and_no_more_pages() {
    let mut w = world(|_, _, _| reply(200, json!({ "data": [], "page": { "nextCursor": null, "hasMore": false } })));
    let v = load(&mut w, 0.0);
    assert_eq!(
        (v.epoch, v.rows.len(), v.total, v.has_more, v.jobs_app_url.as_str()),
        (0.0, 0, 0.0, false, "push://jobs")
    );
}

#[test]
fn clear_drops_the_list_so_the_next_load_asks_the_server_again() {
    let mut w = world(|_, path, _| pages(path));
    load(&mut w, 1.0);
    w.app.library().applications.clear();
    load(&mut w, 1.0);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_sign_in_or_out_drops_the_list() {
    let mut w = world(|_, path, _| pages(path));
    load(&mut w, 1.0);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    load(&mut w, 1.0);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_reply_that_started_before_clear_is_not_kept_for_the_next_person() {
    let first = Rc::new(Cell::new(true));
    let (mut w, held) = gated(move |_| {
        let id = if first.replace(false) { "old" } else { "new" };
        list(vec![app(id, "APPLIED", APPLIED)], None, Some(1.0))
    });
    held.borrow_mut().insert(0);
    let pending = w.spawn(start("applications", &[n(1.0)]));
    w.settle();
    w.app.library().applications.clear();
    held.borrow_mut().clear();
    w.settle();
    let v: shapes::ApplicationsView = answer(w.done.remove(&pending).unwrap());
    assert_eq!(ids(&v), ["new"]);
    assert_eq!(ids(&load(&mut w, 1.0)), ["new"]);
    assert_eq!(w.calls.len(), 2);
}

#[test]
fn a_next_page_that_started_before_clear_is_dropped() {
    let (mut w, held) = gated(pages);
    load(&mut w, 1.0);
    held.borrow_mut().insert(1);
    w.spawn(start("moreApplications", &[n(1.0)]));
    w.settle();
    w.app.library().applications.clear();
    held.borrow_mut().clear();
    w.settle();
    assert_eq!(ids(&load(&mut w, 1.0)), ["1"]);
}

#[test]
fn every_applications_source_answers_and_asks_as_the_typescript_one_did() {
    crate::app::parity::replay(include_str!("fixtures/parity/sources.json"));
}

fn cache_keys(w: &World) -> Vec<String> {
    w.stored.keys().filter(|k| k.starts_with(crate::app::cache::DIR)).cloned().collect()
}

#[test]
fn offline_shows_the_last_application_list_and_when_it_was_saved() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, path, _| if flag.get() { pages(path) } else { offline("net") });
    w.app.user_id = "u1".into();
    let first = load(&mut w, 1.0);
    assert_eq!(ids(&first), ["1"]);
    assert_eq!(first.updated_at, "");
    assert!(!cache_keys(&w).is_empty());

    w.app.library().applications.clear();
    w.app.user_id.clear();
    online.set(false);
    let cached = load(&mut w, 1.0);
    assert_eq!(ids(&cached), ["1"]);
    assert_eq!(
        cached.updated_at,
        crate::app::cache::updated_line_in("ko", w.now, crate::shared::utils::time::KOREA)
    );
}

#[test]
fn a_cache_older_than_seven_days_or_from_another_version_is_not_used() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, path, _| if flag.get() { pages(path) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, 1.0);

    w.app.library().applications.clear();
    online.set(false);
    w.advance(8.0 * crate::shared::utils::constants::DAY_MS);
    assert_eq!(fails(&mut w, "applications", &[n(1.0)]).kind, ErrorKind::Network);

    let online_again = Rc::new(Cell::new(true));
    let flag_again = online_again.clone();
    let mut w = world(move |_, path, _| if flag_again.get() { pages(path) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, 1.0);
    w.app.version = "2.0.0".into();
    w.app.library().applications.clear();
    online_again.set(false);
    assert_eq!(fails(&mut w, "applications", &[n(1.0)]).kind, ErrorKind::Network);
}

fn one(stage: &str, sent: Option<bool>) -> exact_runner::Outcome {
    let mut body = app("a1", stage, APPLIED);
    body["revision"] = json!(4);
    body["postingId"] = json!("post-1");
    if let Some(sent) = sent {
        body["sentToCompany"] = json!(sent);
    }
    reply(200, json!({ "data": body }))
}

fn detail(w: &mut World) -> shapes::ApplicationDetail {
    ask(w, "application", &[exact_runner::Value::str("a1"), n(0.0)])
}

#[test]
fn the_page_reads_one_application_with_its_date_badge_revision_and_posting_links() {
    let mut w = world(|_, _, _| one("APPLIED", Some(true)));
    let d = detail(&mut w);
    assert_eq!(w.paths(), ["GET /applications/a1", "GET /applications/a1/sent"]);
    assert_eq!(
        (
            d.company.as_str(),
            d.title.as_str(),
            d.badge.as_str(),
            d.date.as_str(),
            d.revision,
            d.app_url.as_str()
        ),
        ("푸시", "공고 a1", "지원함", "10월 14일", 4.0, "push://postings/post-1")
    );
    assert!(d.sent && d.withdrawable);
}

#[test]
fn only_an_application_sent_through_push_and_not_final_can_be_withdrawn() {
    for (stage, sent, can) in [
        ("APPLIED", Some(true), true),
        ("SCREENING", Some(true), true),
        ("INTERVIEW", Some(true), true),
        ("OFFER", Some(true), true),
        ("ACCEPTED", Some(true), false),
        ("REJECTED", Some(true), false),
        ("WITHDRAWN", Some(true), false),
        ("APPLIED", Some(false), false),
        ("APPLIED", None, false),
    ] {
        let mut w = world(move |_, _, _| one(stage, sent));
        let d = detail(&mut w);
        assert_eq!((d.withdrawable, d.sent), (can, sent == Some(true)), "{stage} {sent:?}");
    }
}

#[test]
fn a_page_that_cannot_be_read_fails() {
    let mut w = world(|_, _, _| error(404, "NOT_FOUND"));
    assert_eq!(fails(&mut w, "application", &[exact_runner::Value::str("a1"), n(0.0)]).status, 404);
}

fn withdraw(w: &mut World) -> shapes::WithdrawResult {
    ask(
        w,
        "withdrawApplication",
        &[exact_runner::Value::str("a1"), n(4.0), exact_runner::Value::str("APPLIED")],
    )
}

const DONE: &str = "지원을 취소했어요.";
const FAILED: &str = "지원을 취소하지 못했어요. 잠시 후 다시 시도해 주세요.";
const CHANGED: &str = "그사이 전형 단계가 바뀌었어요. 확인하고 다시 시도해 주세요.";

#[test]
fn withdrawing_patches_once_with_the_revision_that_was_read() {
    let sent = Rc::new(RefCell::new(Json::Null));
    let seen = sent.clone();
    let mut w = world(move |_, _, body| {
        *seen.borrow_mut() = body.clone();
        one("WITHDRAWN", Some(true))
    });
    let r = withdraw(&mut w);
    assert_eq!((r.ok, r.message.as_str()), (true, DONE));
    assert_eq!(w.paths(), ["PATCH /applications/a1"]);
    assert_eq!(*sent.borrow(), json!({ "expectedRevision": 4, "stage": "WITHDRAWN" }));
}

#[test]
fn a_conflict_reads_again_and_never_patches_twice() {
    for code in ["REVISION_CONFLICT", "INVALID_TRANSITION"] {
        for (stage, ok, message) in [("WITHDRAWN", true, DONE), ("INTERVIEW", false, CHANGED), ("APPLIED", false, FAILED)] {
            let mut w = world(move |method, _, _| if method == "PATCH" { error(409, code) } else { one(stage, Some(true)) });
            let r = withdraw(&mut w);
            assert_eq!((r.ok, r.message.as_str()), (ok, message), "{code} {stage}");
            assert_eq!(w.paths(), ["PATCH /applications/a1", "GET /applications/a1"]);
        }
    }
}

#[test]
fn a_withdrawal_that_fails_says_so_in_one_sentence() {
    let mut w = world(|_, _, _| error(500, "INTERNAL"));
    assert_eq!(withdraw(&mut w).message, FAILED);
    assert_eq!(w.calls.len(), 1);

    let mut w = world(|method, _, _| error(if method == "PATCH" { 409 } else { 500 }, "REVISION_CONFLICT"));
    let r = withdraw(&mut w);
    assert_eq!((r.ok, r.message.as_str()), (false, FAILED));

    let mut w = world(|_, _, _| offline("offline"));
    assert_eq!(withdraw(&mut w).message, FAILED);
}

fn kept() -> Json {
    json!({ "data": {
        "copy": "KEPT", "sentAt": "2026-10-14T00:00:00Z",
        "documents": [
            { "id": "d1", "title": "이력서", "kind": null, "content": { "type": "doc", "content": [
                { "type": "heading", "content": [{ "type": "text", "text": "소개" }] },
                { "type": "paragraph", "content": [{ "type": "text", "text": "백엔드 개발자예요" }] }] } },
            { "id": "d2", "title": "자기소개서", "kind": "COVER", "content": "## 지원 동기\n**결제**를 만들었어요" }
        ],
        "files": [{ "id": "f1", "fileName": "포트폴리오.pdf", "mimeType": "application/pdf", "size": 2048, "pageCount": null }],
        "profile": { "headline": "서버 개발자", "jobCategory": "dev", "tenureYears": 3, "skills": ["Go", "Rust"], "capturedAt": "2026-10-14T00:00:00Z",
            "careers": [{ "company": "모아페이", "role": "백엔드", "startedOn": "2021-03-01", "endedOn": null, "description": "결제" }] },
        "contact": { "displayName": "김서준", "email": "seojun@example.com" }
    } })
}

fn sent_page(w: &mut World) -> shapes::SentCopy {
    ask(w, "applicationSent", &[exact_runner::Value::str("a1"), n(0.0)])
}

#[test]
fn the_detail_offers_the_sent_copy_only_when_one_is_kept() {
    for (status, body, copy) in [
        (200, kept(), "kept"),
        (200, json!({ "data": { "copy": "NONE" } }), ""),
        (200, json!({ "data": { "copy": "SOMETHING_NEW" } }), ""),
        (404, json!({ "error": { "code": "NOT_FOUND" } }), "failed"),
    ] {
        let mut w = world(move |_, path, _| {
            if path.ends_with("/sent") {
                reply(status, body.clone())
            } else {
                one("APPLIED", Some(true))
            }
        });
        let d = detail(&mut w);
        assert_eq!(d.copy, copy, "{status}");
        assert!(d.withdrawable);
        assert_eq!(w.paths(), ["GET /applications/a1", "GET /applications/a1/sent"]);
    }
    let mut w = world(|_, _, _| one("APPLIED", Some(false)));
    assert_eq!(detail(&mut w).copy, "");
    assert_eq!(w.paths(), ["GET /applications/a1"]);
}

#[test]
fn the_sent_copy_shows_documents_files_profile_and_the_present_contact() {
    let mut w = world(|_, _, _| reply(200, kept()));
    let c = sent_page(&mut w);
    let lines: Vec<Vec<(bool, &str)>> = c
        .documents
        .iter()
        .map(|d| d.lines.iter().map(|l| (l.heading, l.text.as_str())).collect())
        .collect();
    assert_eq!(
        lines,
        [
            vec![(true, "소개"), (false, "백엔드 개발자예요")],
            vec![(false, "지원 동기"), (false, "결제를 만들었어요")]
        ]
    );
    assert_eq!((c.files[0].name.as_str(), c.files[0].size.as_str()), ("포트폴리오.pdf", "2KB"));
    assert_eq!((c.headline.as_str(), c.skills.as_str()), ("서버 개발자", "Go, Rust"));
    assert_eq!(c.careers[0].title, "모아페이 · 백엔드");
    assert_eq!((c.name.as_str(), c.email.as_str()), ("김서준", "seojun@example.com"));
    assert!(c.profile);
}

#[test]
fn a_sent_copy_that_is_missing_fails() {
    let mut w = world(|_, _, _| error(404, "NOT_FOUND"));
    assert_eq!(fails(&mut w, "applicationSent", &[exact_runner::Value::str("a1"), n(0.0)]).status, 404);
}

#[test]
fn opening_the_sent_page_removes_a_file_left_in_the_preview_folder() {
    let mut w = world(|_, _, _| reply(200, kept()));
    w.files.insert("app:/cache/preview/1/이력서.pdf".into(), ());
    sent_page(&mut w);
    assert!(w.files.keys().all(|path| !path.starts_with("app:/cache/preview")));
}

const LATE_UTC: &str = "2026-12-25T22:40:00Z";

fn dates_in(offset_min: i32, applied_at: &'static str) -> (String, String) {
    let mut w = world(move |_, path, _| {
        if path.contains('?') {
            list(vec![app("a1", "APPLIED", Some(applied_at))], None, Some(1.0))
        } else {
            reply(200, json!({ "data": app("a1", "APPLIED", Some(applied_at)) }))
        }
    });
    w.app.zone = Zone::new(offset_min);
    let meta = load(&mut w, 0.0).rows.remove(0).meta;
    (meta, detail(&mut w).date)
}

fn both(day: &str) -> (String, String) {
    (format!("푸시 · {day}"), day.to_string())
}

#[test]
fn the_list_and_the_page_show_the_day_of_the_phone_s_time_zone() {
    assert_eq!(dates_in(540, LATE_UTC), both("12월 26일"));
    assert_eq!(dates_in(-300, "2026-12-26T02:00:00Z"), both("12월 25일"));
}

#[test]
fn a_date_without_a_time_stays_that_day_and_broken_text_shows_no_date() {
    assert_eq!(dates_in(-300, "2026-12-25"), both("12월 25일"));
    assert_eq!(dates_in(540, "2026-12-25"), both("12월 25일"));
    assert_eq!(dates_in(540, "2026-12-2x"), ("푸시 · ".to_string(), String::new()));
}

#[test]
fn a_sent_copy_with_an_empty_profile_has_no_profile_block() {
    for profile in [
        json!(null),
        json!({}),
        json!({ "headline": "", "jobCategory": null, "tenureYears": null, "skills": [], "careers": [], "capturedAt": "2026-10-14T00:00:00Z" }),
    ] {
        let mut body = kept();
        body["data"]["profile"] = profile.clone();
        let mut w = world(move |_, _, _| reply(200, body.clone()));
        assert!(!sent_page(&mut w).profile, "{profile}");
    }
}

#[test]
fn a_read_that_fails_keeps_every_loaded_row_and_says_when_they_were_saved() {
    let online = Rc::new(Cell::new(true));
    let flag = online.clone();
    let mut w = world(move |_, path, _| if flag.get() { pages(path) } else { offline("net") });
    w.app.user_id = "u1".into();
    load(&mut w, 1.0);
    let saved = w.now;
    more(&mut w, 1.0);
    online.set(false);
    w.advance(60_000.0);
    let line = crate::app::cache::updated_line_in("ko", saved, crate::shared::utils::time::KOREA);
    let v = load(&mut w, 2.0);
    assert_eq!((ids(&v), v.updated_at), (vec!["1".to_string(), "3".to_string()], line.clone()));
    assert_eq!(load(&mut w, 2.0).updated_at, line);
    online.set(true);
    assert_eq!(load(&mut w, 3.0).updated_at, "");
}

fn lists_on_disk(w: &World) -> String {
    w.stored
        .iter()
        .filter(|(path, _)| path.ends_with("/u1.json"))
        .map(|(_, text)| String::from_utf8_lossy(text).into_owned())
        .collect()
}

fn refused_after_a_kept_list(status: u16) -> (World, Rc<Cell<bool>>) {
    let refuse = Rc::new(Cell::new(false));
    let flag = refuse.clone();
    let mut w = world(move |_, path, _| match (flag.get(), path.starts_with("/applications")) {
        (true, true) => error(status, "X"),
        (_, true) => pages(path),
        _ => reply(200, json!({ "data": { "sections": [] } })),
    });
    w.app.user_id = "u1".into();
    ask::<shapes::MaterialsView>(&mut w, "materials", &[s("all"), s(""), n(1.0)]);
    load(&mut w, 1.0);
    assert!(lists_on_disk(&w).contains("\"applications\""));
    refuse.set(true);
    assert_eq!(fails(&mut w, "applications", &[n(2.0)]).status, status);
    (w, refuse)
}

#[test]
fn a_403_takes_away_the_kept_list_of_that_page_only() {
    let (w, _) = refused_after_a_kept_list(403);
    let left = lists_on_disk(&w);
    assert!(!left.contains("\"applications\""), "{left}");
    assert!(left.contains("\"materials\""), "{left}");
}

#[test]
fn a_401_deletes_every_kept_list_at_once() {
    let (w, _) = refused_after_a_kept_list(401);
    assert_eq!(cache_keys(&w), Vec::<String>::new());
}

#[test]
fn a_reading_that_began_before_a_refusal_does_not_write_the_refused_list_back() {
    for status in [403, 401] {
        let refuse = Rc::new(Cell::new(false));
        let flag = refuse.clone();
        let mut w = world(move |_, path, _| match (flag.get(), path.starts_with("/applications")) {
            (true, true) => error(status, "X"),
            (_, true) => pages(path),
            _ => reply(200, json!({ "data": { "sections": [] } })),
        });
        w.app.user_id = "u1".into();
        ask::<shapes::MaterialsView>(&mut w, "materials", &[s("all"), s(""), n(1.0)]);
        load(&mut w, 1.0);
        let held = Rc::new(RefCell::new(HashSet::from([w.calls.len()])));
        let gate = held.clone();
        w.hold = Box::new(move |call| gate.borrow().contains(&call));
        let pending = w.spawn(start("materials", &[s("all"), s(""), n(2.0)]));
        w.settle();
        refuse.set(true);
        assert_eq!(fails(&mut w, "applications", &[n(2.0)]).status, status);
        held.borrow_mut().clear();
        w.settle();
        assert!(w.done.contains_key(&pending));
        let left = lists_on_disk(&w);
        assert!(!left.contains("\"applications\""), "{status}: {left}");
        if status == 401 {
            assert_eq!(cache_keys(&w), Vec::<String>::new());
        }
    }
}

fn kept_list(w: &mut World) -> shapes::ApplicationsView {
    ask(w, "applicationsKept", &[])
}

fn after_a_read_as_u1() -> World {
    let mut w = world(|_, path, _| pages(path));
    w.app.user_id = "u1".into();
    load(&mut w, 1.0);
    w.app.library().applications.clear();
    w
}

#[test]
fn the_kept_list_answers_without_asking_the_server() {
    let mut w = after_a_read_as_u1();
    w.app.user_id.clear();
    let asked = w.calls.len();
    let kept = kept_list(&mut w);
    assert_eq!((kept.epoch, ids(&kept), kept.updated_at.as_str()), (1.0, vec!["1".to_string()], ""));
    assert_eq!(w.calls.len(), asked);
}

#[test]
fn a_phone_with_nothing_kept_answers_no_list() {
    let mut w = world(|_, path, _| pages(path));
    w.app.user_id = "u1".into();
    let kept = kept_list(&mut w);
    assert_eq!((kept.epoch, kept.rows.len()), (0.0, 0));
    assert!(w.calls.is_empty());
}

#[test]
fn the_list_kept_for_another_account_is_not_shown_and_is_removed() {
    let mut w = after_a_read_as_u1();
    w.app.user_id = "u2".into();
    assert_eq!(kept_list(&mut w).epoch, 0.0);
    assert_eq!(cache_keys(&w), Vec::<String>::new());
}

#[test]
fn the_kept_list_is_gone_after_sign_out() {
    let mut w = after_a_read_as_u1();
    w.run(crate::features::auth::SignOut::default());
    w.app.user_id.clear();
    assert_eq!(kept_list(&mut w).epoch, 0.0);
    assert_eq!(cache_keys(&w), Vec::<String>::new());
}
