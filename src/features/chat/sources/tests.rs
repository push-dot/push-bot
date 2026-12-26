use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::{Outcome, Value};
use serde_json::{json, Value as Json};

use super::{shape, start};
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World, BASE};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::{body_of, reply};

type Route = Box<dyn Fn(&str, &str) -> Outcome>;

fn world(route: impl Fn(&str, &str) -> Outcome + 'static) -> (World, Rc<RefCell<Vec<String>>>) {
    let calls = Rc::new(RefCell::new(vec![]));
    let seen = calls.clone();
    let route: Route = Box::new(route);
    let w = World::new(&signed_in(), move |r| {
        let path = r.url.replace(BASE, "");
        let body = body_of(r);
        seen.borrow_mut().push(if body.is_null() {
            format!("{} {path}", r.method)
        } else {
            format!("{} {path} {body}", r.method)
        });
        Some(route(&r.method, &path))
    });
    (w, calls)
}

fn ask<T: ContractValue>(w: &mut World, source: &str, args: &[Value]) -> T {
    let value = match start(&mut w.app, &mut w.store, source, args).expect("a chat source").expect("started") {
        Start::Now(value) => value,
        Start::Flow(flow) => {
            let id = w.spawn_boxed(flow);
            w.settle();
            shape(w.done.remove(&id).expect("the flow finished")).expect("an answer")
        }
    };
    T::from_value(&value).expect("the source's shape")
}

fn fails(w: &mut World, source: &str, args: &[Value]) -> bool {
    match start(&mut w.app, &mut w.store, source, args).unwrap().unwrap() {
        Start::Now(_) => false,
        Start::Flow(flow) => {
            let id = w.spawn_boxed(flow);
            w.settle();
            shape(w.done.remove(&id).unwrap()).is_err()
        }
    }
}

fn s(v: &str) -> Value {
    Value::str(v)
}

fn data(v: Json) -> Outcome {
    reply(200, json!({ "data": v, "page": { "nextCursor": null, "hasMore": false } }))
}

fn down() -> Outcome {
    reply(500, json!({ "error": { "code": "X", "message": "down" } }))
}

fn posting() -> Json {
    json!({ "id": "p1", "company": "토스", "title": "백엔드", "location": "서울", "careerMin": 3, "careerMax": 5 })
}

fn path_of(call: &str) -> &str {
    call.split(' ').nth(1).unwrap_or_default().split('?').next().unwrap_or_default()
}

#[test]
fn one_list_failing_leaves_it_out_and_keeps_the_rest() {
    let (mut w, _) = world(|_, path| {
        if path.starts_with("/me/posting-views") {
            down()
        } else {
            data(json!([posting()]))
        }
    });
    let v: shapes::QuickView = ask(&mut w, "chatQuick", &[s("b1"), s("fit")]);
    assert_eq!(v.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["p1"]);
    assert_eq!(v.segments, ["북마크 1"]);
}

#[test]
fn every_list_failing_fails_the_read() {
    let (mut w, _) = world(|_, _| down());
    assert!(fails(&mut w, "chatQuick", &[s("b1"), s("fit")]));
}

#[test]
fn a_quick_start_that_is_not_a_sheet_answers_a_failed_view_without_a_request() {
    let (mut w, calls) = world(|_, _| data(json!([])));
    let v: shapes::QuickView = ask(&mut w, "chatQuick", &[s("b1"), s("deadline")]);
    let unknown: shapes::QuickView = ask(&mut w, "chatQuick", &[s("b1"), s("nope")]);
    assert!(v.failed && !v.loaded && unknown.failed);
    assert!(calls.borrow().is_empty());
}

#[test]
fn a_sheet_with_a_document_reads_the_uploaded_files_as_fo_mobile_does() {
    let (mut w, calls) = world(|_, path| {
        if path.starts_with("/sources") {
            data(json!([{ "id": "d1", "fileName": "이력서.pdf", "size": 1000, "createdAt": "2026-12-01T00:00:00Z" }]))
        } else {
            data(json!([posting()]))
        }
    });
    let v: shapes::QuickView = ask(&mut w, "chatQuick", &[s("b1"), s("boost")]);
    assert_eq!(
        v.docs.iter().map(|d| (d.id.as_str(), d.name.as_str())).collect::<Vec<_>>(),
        [("hub-profile", "기본 프로필"), ("d1", "이력서")]
    );
    assert_eq!(*calls.borrow(), ["GET /me/bookmarks?limit=50", "GET /sources?kind=UPLOAD&limit=100"]);
}

#[test]
fn a_mention_list_that_fails_leaves_its_group_out_and_all_three_failing_closes_it() {
    let (mut w, calls) = world(|_, path| match path_of(&format!("GET {path}")) {
        "/me/bookmarks" => data(json!([posting()])),
        "/me/links" => data(json!([])),
        _ => down(),
    });
    let v: shapes::MentionView = mentions(&mut w, "@");
    assert!(v.open);
    assert_eq!(v.groups.iter().map(|g| g.items.len()).collect::<Vec<_>>(), [1]);
    assert_eq!(
        *calls.borrow(),
        ["GET /me/bookmarks?limit=20", "GET /sources?kind=UPLOAD&limit=100", "GET /me/links?limit=100"]
    );
    let (mut w, _) = world(|_, _| down());
    let v: shapes::MentionView = mentions(&mut w, "@");
    assert!(!v.open);
}

#[test]
fn the_mention_lists_are_read_once_for_thirty_seconds_and_a_draft_without_an_at_reads_nothing() {
    let (mut w, calls) = world(|_, path| {
        if path.starts_with("/me/bookmarks") {
            data(json!([posting()]))
        } else {
            data(json!([]))
        }
    });
    let closed: shapes::MentionView = mentions(&mut w, "안녕");
    assert!(!closed.open && calls.borrow().is_empty());
    mentions(&mut w, "@");
    let typed: shapes::MentionView = mentions(&mut w, "@토스");
    assert_eq!((typed.first_id.as_str(), calls.borrow().len()), ("p1", 3));
    w.now += 30_001.0;
    let reread = start(&mut w.app, &mut w.store, "chatMentionLists", &[s("b1")]);
    let Some(Ok(Start::Flow(flow))) = reread else {
        panic!("a list read is a flow")
    };
    let id = w.spawn_boxed(flow);
    assert!(!w.done.contains_key(&id), "a stale list is not handed out while it is read again");
    w.settle();
    assert_eq!(calls.borrow().len(), 6);
}

#[test]
fn a_change_reads_open_done_or_gone_and_a_failed_read_keeps_the_button() {
    let (mut w, _) = world(|_, path| match path {
        "/me/profile/changes/c1" => data(json!({ "id": "c1", "fields": ["headline"], "undone": false, "createdAt": "x" })),
        "/me/profile/changes/c2" => data(json!({ "id": "c2", "fields": [], "undone": true, "createdAt": "x" })),
        "/me/profile/changes/c3" => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "x" } })),
        _ => down(),
    });
    let ids = Value::list(["c1", "c2", "c3", "c4"].iter().map(|i| Value::str(i)).collect());
    let v: Vec<shapes::ChangeView> = ask(&mut w, "profileChanges", &[ids]);
    assert_eq!(v.iter().map(|c| c.state.as_str()).collect::<Vec<_>>(), ["open", "done", "gone", "open"]);
}

#[test]
fn undo_posts_once_a_409_reads_the_state_again_and_another_failure_keeps_the_button() {
    let (mut w, calls) = world(|_, _| data(json!({ "userId": "u" })));
    let v: shapes::ChangeView = ask(&mut w, "undoProfileChange", &[s("c1")]);
    assert_eq!((v.state.as_str(), v.error.as_str()), ("done", ""));
    assert_eq!(*calls.borrow(), ["POST /me/profile/changes/c1/undo"]);
    let (mut w, _) = world(|method, _| {
        if method == "POST" {
            reply(409, json!({ "error": { "code": "CONFLICT", "message": "x" } }))
        } else {
            data(json!({ "id": "c1", "fields": [], "undone": true, "createdAt": "x" }))
        }
    });
    let v: shapes::ChangeView = ask(&mut w, "undoProfileChange", &[s("c1")]);
    assert_eq!((v.state.as_str(), v.error.as_str()), ("done", ""));
    let (mut w, _) = world(|_, _| down());
    let v: shapes::ChangeView = ask(&mut w, "undoProfileChange", &[s("c1")]);
    assert_eq!((v.state.as_str(), v.error.as_str()), ("open", "잠시 뒤에 다시 해 주세요."));
}

#[test]
fn staged_materials_list_by_kind_and_id_and_one_comes_off_by_its_key() {
    let (mut w, _) = world(|_, _| down());
    crate::app::kit::ask::<shapes::StageReply>(&mut w, "stageAttachment", &[s("b1"), s("file"), s("f1"), s("이력서.pdf")]);
    crate::app::kit::ask::<shapes::StageReply>(&mut w, "stageAttachment", &[s("b1"), s("link"), s("l1"), s("블로그")]);
    let staged: shapes::Staged = ask(&mut w, "chatStaged", &[s("b1"), Value::Number(0.0)]);
    assert_eq!(
        staged.items.iter().map(|i| (i.key.as_str(), i.title.as_str())).collect::<Vec<_>>(),
        [("file-f1", "이력서"), ("link-l1", "블로그")]
    );
    ask::<shapes::DoneShapes>(&mut w, "chatUnstage", &[s("b1"), s("file-f1")]);
    let staged: shapes::Staged = ask(&mut w, "chatStaged", &[s("b1"), Value::Number(1.0)]);
    assert_eq!(staged.items.len(), 1);
}

#[test]
fn a_picked_file_waits_as_the_drafts_one_file_and_a_refused_one_is_not_staged() {
    let (mut w, _) = world(|_, _| down());
    w.native = Box::new(|_| {
        let body = r#"{"ok":true,"pageCount":1,"pages":[{"index":0,"chars":100,"picture":false,"text":"readable"}]}"#
            .as_bytes()
            .to_vec();
        Some(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body,
        }))
    });
    let picked = |name: &str, size: f64| [s("b1"), s("app:/tmp/picked/1.pdf"), s(name), s("application/pdf"), Value::Number(size)];
    let ok: shapes::Uploaded = ask(&mut w, "chatAttach", &picked("이력서.pdf", 3.0));
    assert!(ok.ok);
    let refused: shapes::Uploaded = ask(&mut w, "chatAttach", &picked("a.exe", 3.0));
    assert_eq!((refused.ok, refused.error_title.as_str()), (false, "올릴 수 없는 파일이에요"));
    let staged = w.app.library().stage.peek("b1").to_vec();
    assert_eq!((staged.len(), staged[0].kind.as_str(), staged[0].file.is_some()), (1, "picked", true));
}

#[test]
fn a_mentioned_posting_is_staged_and_only_its_title_takes_the_typed_query() {
    let (mut w, _) = world(|_, _| down());
    let m: shapes::Mentioned = ask(&mut w, "chatMention", &[s("b1"), s("posting"), s("p1"), s("토스 백엔드"), s("이거 봐줘 @토")]);
    assert_eq!(m.draft, crate::features::chat::insert_mention("이거 봐줘 @토", "토스 백엔드"));
    ask::<shapes::Mentioned>(&mut w, "chatMention", &[s("b1"), s("file"), s("d1"), s("이력서"), s("@")]);
    assert_eq!(w.app.library().stage.peek("b1").len(), 1);
}

#[test]
fn texts_a_sheet_adds_are_taken_once_into_the_draft() {
    let (mut w, _) = world(|_, _| down());
    ask::<shapes::Mentioned>(&mut w, "chatDraftAdd", &[s("b1"), s("첫째")]);
    ask::<shapes::Mentioned>(&mut w, "chatDraftAdd", &[s("b1"), s("둘째")]);
    let taken: shapes::Mentioned = ask(&mut w, "chatDraftTake", &[s("b1"), s("")]);
    let expected = crate::features::chat::with_material(&crate::features::chat::with_material("", "첫째"), "둘째");
    assert_eq!(taken.draft, expected);
    let again: shapes::Mentioned = ask(&mut w, "chatDraftTake", &[s("b1"), s("x")]);
    assert_eq!(again.draft, "x");
}

#[test]
fn the_review_sheet_shows_the_lines_the_chat_put_there() {
    let (mut w, _) = world(|_, _| down());
    let lines = vec![
        shapes::ReviewLine {
            sign: "+".into(),
            text: "## 경력".into(),
        },
        shapes::ReviewLine {
            sign: "-".into(),
            text: "옛 줄".into(),
        },
    ];
    ask::<shapes::DoneShapes>(&mut w, "chatOpenReview", &[s("b1"), lines.to_value()]);
    let page: shapes::ReviewPage = ask(&mut w, "chatReview", &[s("b1")]);
    assert_eq!(page.title, "Push 프로필");
    assert_eq!(
        page.rows.len(),
        crate::features::chat::review_view(
            "ko",
            &[
                crate::features::chat::ReviewLine {
                    sign: "+".into(),
                    text: "## 경력".into()
                },
                crate::features::chat::ReviewLine {
                    sign: "-".into(),
                    text: "옛 줄".into()
                },
            ]
        )
        .len()
    );
    let none: shapes::ReviewPage = ask(&mut w, "chatReview", &[s("b2")]);
    assert!(none.rows.is_empty());
}

#[test]
fn a_sign_out_forgets_the_drafts_reviews_and_read_lists() {
    let (mut w, calls) = world(|_, _| data(json!([posting()])));
    ask::<shapes::Mentioned>(&mut w, "chatDraftAdd", &[s("b1"), s("첫째")]);
    mentions(&mut w, "@");
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    let taken: shapes::Mentioned = ask(&mut w, "chatDraftTake", &[s("b1"), s("")]);
    assert_eq!(taken.draft, "");
    mentions(&mut w, "@");
    assert_eq!(calls.borrow().len(), 6);
}

#[test]
fn chat_consent_reads_the_ai_transfer_when_the_server_sends_it() {
    let (mut confirmed, _) = world(|_, path| match path {
        "/me/consents" => data(json!({ "aiTransfer": { "version": "1.0", "at": "2026-12-21T00:00:00Z" } })),
        _ => data(json!({})),
    });
    let consent: shapes::ConsentState = ask(&mut confirmed, "chatConsent", &[s("b 1"), Value::Number(0.0)]);
    assert!(!consent.off);
    let (mut missing, _) = world(|_, path| match path {
        "/me/consents" => data(json!({ "aiTransfer": { "version": null, "at": null } })),
        _ => data(json!({})),
    });
    let consent: shapes::ConsentState = ask(&mut missing, "chatConsent", &[s("b 1"), Value::Number(0.0)]);
    assert!(consent.off);
    assert!(!consent.updated);
    let (mut switched_off, _) = world(|_, path| match path {
        "/me/consents" => data(json!({ "aiTransfer": { "version": null, "at": null, "aiTransferValid": false } })),
        _ => data(json!({})),
    });
    let consent: shapes::ConsentState = ask(&mut switched_off, "chatConsent", &[s("b 1"), Value::Number(0.0)]);
    assert!(consent.off);
    assert!(!consent.updated);
    let (mut update, _) = world(|_, path| match path {
        "/me/consents" => data(json!({ "aiTransfer": { "version": "1.0", "aiTransferValid": false } })),
        _ => data(json!({})),
    });
    let consent: shapes::ConsentState = ask(&mut update, "chatConsent", &[s("b 1"), Value::Number(0.0)]);
    assert!(consent.off);
    assert!(consent.updated);
    let (mut valid, _) = world(|_, path| match path {
        "/me/consents" => data(json!({ "aiTransfer": { "version": "2.0", "aiTransferValid": true } })),
        _ => data(json!({})),
    });
    let consent: shapes::ConsentState = ask(&mut valid, "chatConsent", &[s("b 1"), Value::Number(0.0)]);
    assert!(!consent.off);
    assert!(!consent.updated);
}

#[test]
fn a_dismissed_update_notice_stays_closed_until_the_account_signs_out() {
    let (mut w, _) = world(|_, path| match path {
        "/me/consents" => data(json!({ "aiTransfer": { "version": "1.0", "aiTransferValid": false } })),
        _ => data(json!({})),
    });
    w.app.user_id = "u1".into();
    let first: shapes::ConsentState = ask(&mut w, "chatConsent", &[s("b1"), Value::Number(0.0)]);
    assert!(first.off && first.updated);
    ask::<shapes::DoneShapes>(&mut w, "dismissTransferNotice", &[s("b1")]);
    let again: shapes::ConsentState = ask(&mut w, "chatConsent", &[s("b1"), Value::Number(0.0)]);
    assert!(!again.off && again.updated);
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    w.app.user_id = "u2".into();
    let other: shapes::ConsentState = ask(&mut w, "chatConsent", &[s("b1"), Value::Number(0.0)]);
    assert!(other.off && other.updated);
}

#[test]
fn reads_address_push_be_as_the_typescript_client_does() {
    let (mut w, calls) = world(|_, path| match path {
        "/bots/b%201" => data(json!({ "id": "b 1", "kind": "push", "displayName": "Push", "color": null })),
        "/me/consents" => data(json!({})),
        "/billing" => data(json!({ "plan": "FREE", "monthlyMicroCredits": 6000, "spentMicroCredits": 0 })),
        p if p.starts_with("/bots/b%201/transcript/matches") => data(json!({ "total": 1, "items": [{ "messageId": "m1", "turnId": "t1", "at": "x" }] })),
        _ => data(json!({ "documentId": "d9" })),
    });
    let header: shapes::ChatHeader = ask(&mut w, "chatBot", &[s("b 1")]);
    assert_eq!((header.name.as_str(), header.kind.as_str()), ("Push", "push"));
    let consent: shapes::ConsentState = ask(&mut w, "chatConsent", &[s("b 1"), Value::Number(0.0)]);
    assert!(consent.off);
    let m: shapes::Matches = ask(&mut w, "chatMatches", &[s("b 1"), s("토스")]);
    assert_eq!((m.total, m.items[0].message_id.as_str()), (1.0, "m1"));
    ask::<shapes::CreditBanner>(&mut w, "chatCredits", &[s("b 1"), Value::Bool(false), Value::Bool(true)]);
    let converted: shapes::Converted = ask(&mut w, "chatConvert", &[s("f1")]);
    assert_eq!((converted.ok, converted.document_id.as_str()), (true, "d9"));
    assert_eq!(
        *calls.borrow(),
        [
            "GET /bots/b%201",
            "GET /me/consents",
            "GET /bots/b%201/transcript/matches?q=%ED%86%A0%EC%8A%A4",
            "GET /billing",
            "POST /documents/f1/profile {}",
        ]
    );
}

#[test]
fn a_failed_bot_read_keeps_the_remembered_name_for_the_placeholder() {
    let fail = Rc::new(std::cell::Cell::new(false));
    let read = fail.clone();
    let (mut w, _) = world(move |_, path| match path {
        "/bots/b%201" if !read.get() => data(json!({ "id": "b 1", "kind": "company", "displayName": "모아페이", "color": "teal" })),
        "/bots/b%201" => down(),
        _ => data(json!({})),
    });
    let first: shapes::ChatHeader = ask(&mut w, "chatBot", &[s("b 1")]);
    assert_eq!(first.placeholder, "모아페이 Bot에게 물어보기");
    fail.set(true);
    assert!(fails(&mut w, "chatBot", &[s("b 1")]));
    assert_eq!(w.app.chat().bot_name("b 1"), Some("모아페이"));
    let placeholder: shapes::ChatPlaceholder = ask(&mut w, "chatPlaceholder", &[s("b 1")]);
    assert_eq!(placeholder.text, "모아페이 Bot에게 물어보기");

    let (mut w, _) = world(|_, _| down());
    let unknown: shapes::ChatPlaceholder = ask(&mut w, "chatPlaceholder", &[s("b 1")]);
    assert_eq!(unknown.text, "");
}

#[test]
fn a_credits_refusal_stays_until_the_plan_read_after_it_shows_more_room() {
    let plan = Rc::new(RefCell::new(json!({ "plan": "FREE", "monthlyMicroCredits": 6000, "spentMicroCredits": 6000 })));
    let read = plan.clone();
    let (mut w, _) = world(move |_, _| data(read.borrow().clone()));
    let refused: shapes::CreditBanner = ask(&mut w, "chatCredits", &[s("b1"), Value::Bool(true), Value::Bool(true)]);
    assert!(!refused.cleared);
    *plan.borrow_mut() = json!({ "plan": "PRO", "monthlyMicroCredits": 60000, "spentMicroCredits": 6000 });
    let raised: shapes::CreditBanner = ask(&mut w, "chatCredits", &[s("b1"), Value::Bool(true), Value::Bool(true)]);
    assert!(raised.cleared);
    let after: shapes::CreditBanner = ask(&mut w, "chatCredits", &[s("b1"), Value::Bool(false), Value::Bool(true)]);
    assert!(!after.cleared);
}

#[test]
fn the_pick_list_and_the_change_sheet_leave_out_a_list_that_fails() {
    let (mut w, calls) = world(|_, path| if path.starts_with("/sources") { down() } else { data(json!([posting()])) });
    let v: shapes::PickView = ask(&mut w, "chatPickList", &[s("b1")]);
    assert_eq!(v.sections.iter().map(|s| s.rows.len()).sum::<usize>(), 1);
    ask::<shapes::DoneShapes>(&mut w, "chatChangeOpen", &[s("b1"), s("이력서")]);
    let docs: shapes::ChangeSheetView = ask(&mut w, "chatChange", &[s("b1"), s("docs")]);
    assert!(docs.rows.is_empty());
    let marks: shapes::ChangeSheetView = ask(&mut w, "chatChange", &[s("b1"), s("bookmarks")]);
    assert_eq!(marks.rows.len(), 1);
    let none: shapes::ChangeSheetView = ask(&mut w, "chatChange", &[s("b1"), s("menu")]);
    assert_eq!(none.title, docs_free_title(&mut w));
    assert_eq!(calls.borrow().iter().filter(|c| c.contains("/sources")).count(), 2);
}

fn docs_free_title(w: &mut World) -> String {
    let local = w.app.zone.at(w.now);
    crate::features::chat::change_view("ko", "menu", "이력서", &[], &[], &local).title
}

#[test]
fn chips_and_posting_links_answer_without_a_request() {
    let (mut w, calls) = world(|_, _| down());
    let chips: shapes::Chips = ask(&mut w, "chatChips", &[s("push")]);
    assert_eq!(chips.items.len(), crate::features::chat::quick_starts_for("ko", "push").len());
    let link: shapes::PostingLink = ask(&mut w, "chatPostingLink", &[s("p 1")]);
    assert_eq!(link.app_url, "push://postings/p%201");
    let copied: shapes::CopiedLink = ask(&mut w, "chatCopiedLink", &[s("b1")]);
    assert_eq!((copied.url.as_str(), copied.label.as_str()), ("", ""));
    assert!(calls.borrow().is_empty());
}

#[test]
fn a_link_chip_can_store_pasted_text_without_a_native_read() {
    let (mut w, calls) = world(|_, _| down());
    let asked = Rc::new(RefCell::new(0));
    let count = asked.clone();
    w.native = Box::new(move |_| {
        *count.borrow_mut() += 1;
        Some(reply(200, json!("should not run")))
    });
    ask::<shapes::DoneShapes>(&mut w, "chatReadClipboard", &[s("b1"), s("link"), s("  https://toss.im/jobs/1  ")]);
    let copied: shapes::CopiedLink = ask(&mut w, "chatCopiedLink", &[s("b1")]);
    assert_eq!((copied.url.as_str(), copied.label.as_str()), ("https://toss.im/jobs/1", "toss.im/jobs/1"));
    assert_eq!((*asked.borrow(), calls.borrow().len()), (0, 0));
}

#[test]
fn a_link_chip_reads_the_clipboard_once_and_the_link_sheet_shows_the_link_it_found() {
    let (mut w, calls) = world(|_, _| down());
    let asked = Rc::new(RefCell::new(0));
    let count = asked.clone();
    w.native = Box::new(move |_| {
        *count.borrow_mut() += 1;
        Some(reply(200, json!("  https://toss.im/jobs/1  ")))
    });
    ask::<shapes::DoneShapes>(&mut w, "chatReadClipboard", &[s("b1"), s("link")]);
    let copied: shapes::CopiedLink = ask(&mut w, "chatCopiedLink", &[s("b1")]);
    assert_eq!((copied.url.as_str(), copied.label.as_str()), ("https://toss.im/jobs/1", "toss.im/jobs/1"));
    ask::<shapes::DoneShapes>(&mut w, "chatReadClipboard", &[s("b1"), s("gap")]);
    let copied: shapes::CopiedLink = ask(&mut w, "chatCopiedLink", &[s("b1")]);
    assert_eq!(copied.url, "");
    assert_eq!((*asked.borrow(), calls.borrow().len()), (1, 0));
}

fn spawn(w: &mut World, source: &str, args: &[Value]) -> u64 {
    let Start::Flow(flow) = start(&mut w.app, &mut w.store, source, args).unwrap().unwrap() else {
        panic!("{source} is a flow")
    };
    w.spawn_boxed(flow)
}

fn copied_of(w: &mut World, id: u64) -> String {
    shapes::CopiedLink::from_value(&shape(w.done.remove(&id).unwrap()).unwrap()).unwrap().url
}

fn clipboard(w: &mut World, open: Rc<RefCell<bool>>, text: Rc<RefCell<&'static str>>) {
    w.native = Box::new(move |_| open.borrow().then(|| reply(200, json!(*text.borrow()))));
}

#[test]
fn the_link_sheet_waits_for_the_clipboard_read_in_flight_and_never_shows_the_previous_link() {
    let (mut w, _) = world(|_, _| down());
    let (open, text) = (Rc::new(RefCell::new(true)), Rc::new(RefCell::new("https://toss.im/jobs/1")));
    clipboard(&mut w, open.clone(), text.clone());
    ask::<shapes::DoneShapes>(&mut w, "chatReadClipboard", &[s("b1"), s("link")]);
    *open.borrow_mut() = false;
    *text.borrow_mut() = "https://toss.im/jobs/2";
    spawn(&mut w, "chatReadClipboard", &[s("b1"), s("link")]);
    w.settle();
    let sheet = spawn(&mut w, "chatCopiedLink", &[s("b1")]);
    w.settle();
    assert!(!w.done.contains_key(&sheet));
    *open.borrow_mut() = true;
    w.advance(300.0);
    assert_eq!(copied_of(&mut w, sheet), "https://toss.im/jobs/2");
}

#[test]
fn a_clipboard_read_or_an_at_list_that_lands_after_a_sign_out_is_not_kept_for_the_next_account() {
    let gate = Rc::new(RefCell::new(false));
    let open = gate.clone();
    let mut w = World::new(&signed_in(), move |r| {
        if !*open.borrow() {
            return None;
        }
        let path = r.url.replace(BASE, "");
        Some(if path.starts_with("/me/bookmarks") {
            data(json!([posting()]))
        } else {
            data(json!([]))
        })
    });
    let (native_open, text) = (Rc::new(RefCell::new(false)), Rc::new(RefCell::new("https://toss.im/jobs/1")));
    clipboard(&mut w, native_open.clone(), text);
    spawn(&mut w, "chatReadClipboard", &[s("b1"), s("link")]);
    spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    w.app.auth.sessions.clear(&mut w.store).unwrap();
    *gate.borrow_mut() = true;
    *native_open.borrow_mut() = true;
    w.settle();
    assert_eq!(w.app.chat().mentions, None);
    assert!(w.app.chat().copied.is_empty());
    let calls = w.calls.len();
    mentions(&mut w, "@");
    assert_eq!(w.calls.len(), calls + 3);
}

#[test]
fn the_at_lists_go_out_together_and_a_second_key_while_they_are_out_waits_for_the_same_read() {
    let gate = Rc::new(RefCell::new(false));
    let open = gate.clone();
    let mut w = World::new(&signed_in(), move |r| {
        if !*open.borrow() {
            return None;
        }
        Some(if r.url.contains("/me/bookmarks") {
            data(json!([posting()]))
        } else {
            data(json!([]))
        })
    });
    let first = spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    assert_eq!(w.calls.len(), 3);
    let second = spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    *gate.borrow_mut() = true;
    w.advance(300.0);
    assert_eq!(w.calls.len(), 3);
    let lists = shapes::MentionView::from_value(&shape(w.done.remove(&second).unwrap()).unwrap()).unwrap();
    let typed: shapes::MentionView = ask(&mut w, "chatMentions", &[s("토"), lists.to_value()]);
    assert_eq!(typed.first_id, "p1");
    assert!(w.done.contains_key(&first));
}

#[test]
fn an_at_read_let_go_by_the_runner_frees_its_mark_and_the_key_waiting_on_it_reads_for_itself() {
    let gate = Rc::new(RefCell::new(false));
    let open = gate.clone();
    let mut w = World::new(&signed_in(), move |r| {
        open.borrow().then(|| {
            if r.url.contains("/me/bookmarks") {
                data(json!([posting()]))
            } else {
                data(json!([]))
            }
        })
    });
    let first = spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    let second = spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    w.abandon(first);
    assert_eq!(w.app.chat().mentions, None);
    *gate.borrow_mut() = true;
    w.advance(300.0);
    let lists = shapes::MentionView::from_value(&shape(w.done.remove(&second).unwrap()).unwrap()).unwrap();
    let typed: shapes::MentionView = ask(&mut w, "chatMentions", &[s("토"), lists.to_value()]);
    assert_eq!((typed.open, typed.first_id.as_str()), (true, "p1"));
    assert_eq!(w.calls.len(), 6);
}

#[test]
fn a_key_waiting_on_an_at_read_that_failed_closes_the_list_and_the_next_key_reads_again() {
    let gate = Rc::new(RefCell::new(false));
    let open = gate.clone();
    let mut w = World::new(&signed_in(), move |_| open.borrow().then(down));
    spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    let waiting = spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    *gate.borrow_mut() = true;
    w.advance(300.0);
    assert!(!shapes::MentionView::from_value(&shape(w.done.remove(&waiting).unwrap()).unwrap()).unwrap().open);
    mentions(&mut w, "@");
    assert_eq!(w.calls.len(), 6);
}

#[test]
fn a_clipboard_read_let_go_by_the_runner_frees_its_mark_and_the_sheet_shows_no_link() {
    let (mut w, _) = world(|_, _| down());
    w.native = Box::new(|_| None);
    let read = spawn(&mut w, "chatReadClipboard", &[s("b1"), s("link")]);
    w.settle();
    let sheet = spawn(&mut w, "chatCopiedLink", &[s("b1")]);
    w.settle();
    w.abandon(read);
    assert!(w.app.chat().copied.is_empty());
    w.advance(300.0);
    assert_eq!(copied_of(&mut w, sheet), "");
}

fn mentions(w: &mut World, draft: &str) -> shapes::MentionView {
    let at: shapes::MentionAt = ask(w, "chatMentionAt", &[s(draft)]);
    if !at.open {
        return shapes::MentionView::default();
    }
    let lists: shapes::MentionView = ask(w, "chatMentionLists", &[s("b1")]);
    ask(w, "chatMentions", &[s(&at.query), lists.to_value()])
}

#[test]
fn keys_typed_while_the_at_lists_are_out_ask_nothing_more_since_the_lists_keep_their_arguments() {
    let gate = Rc::new(RefCell::new(false));
    let open = gate.clone();
    let mut w = World::new(&signed_in(), move |r| {
        open.borrow().then(|| {
            if r.url.contains("/me/bookmarks") {
                data(json!([posting()]))
            } else {
                data(json!([]))
            }
        })
    });
    let lists = spawn(&mut w, "chatMentionLists", &[s("b1")]);
    w.settle();
    for draft in ["@", "@토", "@토스", "@토스 "] {
        ask::<shapes::MentionAt>(&mut w, "chatMentionAt", &[s(draft)]);
    }
    *gate.borrow_mut() = true;
    w.settle();
    assert_eq!(w.calls.len(), 3);
    let read = shapes::MentionView::from_value(&shape(w.done.remove(&lists).unwrap()).unwrap()).unwrap();
    let typed: shapes::MentionView = ask(&mut w, "chatMentions", &[s("토스"), read.to_value()]);
    assert_eq!(typed.first_id, "p1");
    let none: shapes::MentionView = ask(&mut w, "chatMentions", &[s("없는말"), read.to_value()]);
    assert_eq!(none.empty, crate::features::chat::mention_empty("ko", "없는말"));
}

#[test]
fn a_scanned_pdf_is_staged_with_its_multipart_body() {
    let (mut w, _) = world(|_, _| down());
    w.now = 1_797_916_800_000.0;
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(Outcome::Response(exact_runner::Response {
                status: 200,
                headers: vec![],
                body: json!({
                    "ok": true,
                    "pageCount": 1,
                    "pages": [{"index": 0, "chars": 0, "picture": true}],
                })
                .to_string()
                .into_bytes(),
            })),
            "readScan" => Some(Outcome::Response(exact_runner::Response {
                status: 200,
                headers: vec![],
                body: json!({
                    "ok": true,
                    "scan": true,
                    "pageCount": 1,
                    "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "주민번호 900101-1234567"}],
                })
                .to_string()
                .into_bytes(),
            })),
            "writeUpload" => Some(Outcome::Response(exact_runner::Response {
                status: 200,
                headers: vec![],
                body: json!({
                    "ok": true,
                    "path": "app:/tmp/picked/upload-chat.multipart",
                    "contentType": "multipart/form-data; boundary=B",
                })
                .to_string()
                .into_bytes(),
            })),
            other => panic!("unexpected native op {other}"),
        }
    });
    let ok: shapes::Uploaded = ask(
        &mut w,
        "chatAttach",
        &[s("b1"), s("app:/tmp/picked/1.pdf"), s("이력서.pdf"), s("application/pdf"), Value::Number(3.0)],
    );
    assert!(ok.ok);
    let staged = w.app.library().stage.peek("b1");
    assert_eq!(staged.len(), 1);
    assert_eq!(
        staged[0].scan,
        Some(crate::features::files::ScannedUpload {
            body_path: "app:/tmp/picked/upload-chat.multipart".into(),
            content_type: "multipart/form-data; boundary=B".into(),
        })
    );
}
