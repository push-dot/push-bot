use std::cell::Cell;
use std::rc::Rc;

use serde_json::{json, Value as Json};

use crate::app::kit::{ask, calls, error, fails, json as reply, offline, s, world};
use crate::app::world::World;
use crate::shapes;
use crate::shared::utils::text::keep_hangul_words;

fn data(v: Json) -> exact_runner::Outcome {
    reply(200, json!({ "data": v }))
}

fn head() -> Json {
    json!({ "id": "d1", "revision": 4, "status": "ACTIVE", "title": "기본 이력서", "kind": "RESUME", "applicationId": null })
}

fn with_application() -> Json {
    let mut h = head();
    h["applicationId"] = json!("a1");
    h
}

fn view(w: &mut World, kind: &str, id: &str, job: &str) -> shapes::DocView {
    ask(w, "docView", &[s(kind), s(id), s(job)])
}

fn paper(w: &mut World) -> shapes::DocPreview {
    ask(w, "docPreview", &[s("file"), s("f1")])
}

fn doc_reply(w: &mut World, source: &str, args: &[&str]) -> shapes::DocReply {
    ask(w, source, &args.iter().map(|a| s(a)).collect::<Vec<_>>())
}

fn base(path: &str) -> &str {
    path.split('?').next().unwrap_or(path)
}

#[test]
fn a_file_is_its_name_without_the_extension_and_the_draft_is_not_read_with_it() {
    let mut w = world(|_, _, _| data(json!({ "id": "f1", "fileName": "서준_이력서.pdf", "mimeType": "application/pdf", "size": 1, "status": "READY" })));
    let v = view(&mut w, "file", "f1", "");
    assert_eq!((v.found, v.title.as_str(), v.file_name.as_str()), (true, "서준_이력서", "서준_이력서.pdf"));
    assert_eq!(w.paths(), ["GET /sources/f1"]);
}

fn push_doc(status: &'static str) -> World {
    let content = json!({ "type": "doc", "content": [
        { "type": "heading", "content": [{ "type": "text", "text": "소개" }] },
        { "type": "paragraph", "content": [{ "type": "text", "text": "백엔드 개발자예요" }] },
        { "type": "heading", "content": [{ "type": "text", "text": "경력" }] },
        { "type": "listItem", "content": [{ "type": "text", "text": "모아페이 | 백엔드 | 2021-03-01 | | 결제" }] },
        { "type": "heading", "content": [{ "type": "text", "text": "기술 스택" }] },
        { "type": "paragraph", "content": [{ "type": "text", "text": "Go, SQL" }] },
    ] });
    world(move |_, path, _| match base(path) {
        "/documents/d1" => data(with_application()),
        "/documents/d1/versions" => data(json!([{ "content": content }])),
        "/me/profile" => {
            data(json!({ "displayName": "김서준", "headline": "서버 개발자", "avatarUrl": "/files/me.png", "jobCategory": "dev", "tenureYears": 3 }))
        }
        _ => data(json!({ "status": status })),
    })
}

#[test]
fn a_push_document_reads_its_body_its_name_and_whether_its_job_is_still_running() {
    let mut w = push_doc("RUNNING");
    let v = view(&mut w, "document", "d1", "j1");
    assert_eq!((v.found, v.has_posting, v.making), (true, true, true));
    assert_eq!(
        (v.name.as_str(), v.avatar.as_str(), v.job_line.as_str()),
        ("김서준", "https://api.test/files/me.png", "개발 · 3년차")
    );
    assert_eq!((v.headline[0].text.as_str(), v.intro.as_str()), ("서버 개발자", "백엔드 개발자예요"));
    assert_eq!(
        v.careers,
        [shapes::ProfileCareer {
            id: "0".into(),
            company: "모아페이".into(),
            role: "백엔드".into(),
            period: "2021년 3월 – 현재".into(),
            lines: vec![shapes::DocLine {
                id: "0".into(),
                text: "결제".into()
            }],
            ended: false
        }]
    );
    assert_eq!(v.skills.iter().map(|k| k.text.as_str()).collect::<Vec<_>>(), ["Go", "SQL"]);
    assert_eq!(
        w.paths(),
        [
            "GET /documents/d1",
            "GET /documents/d1/versions?limit=1",
            "GET /me/profile",
            "GET /ai/jobs/j1",
            "GET /applications/a1"
        ]
    );
    assert!(!view(&mut push_doc("DONE"), "document", "d1", "j1").making);
    assert!(!view(&mut push_doc("RUNNING"), "document", "d1", "").making);
}

fn posting_doc(application: Json) -> World {
    world(move |_, path, _| match base(path) {
        "/documents/d1" => data(with_application()),
        "/applications/a1" => data(application.clone()),
        "/documents/d1/versions" => data(json!([])),
        _ => error(500, "X"),
    })
}

#[test]
fn a_push_document_of_a_posting_opens_it_in_the_push_app_then_on_the_web() {
    let v = view(&mut posting_doc(json!({ "id": "a1", "jobId": "p1" })), "document", "d1", "");
    assert_eq!(
        (v.has_posting, v.posting_app.as_str(), v.posting_web.as_str()),
        (true, "push://postings/p1", "https://push-fo-web.youngjoon568.workers.dev/postings/p1")
    );
}

#[test]
fn a_push_document_opens_its_posting_by_the_applications_posting_id_not_the_jobs_row_id() {
    let v = view(
        &mut posting_doc(json!({ "id": "a1", "jobId": "jobs-row", "postingId": "p9" })),
        "document",
        "d1",
        "",
    );
    assert_eq!(v.posting_app, "push://postings/p9");
}

#[test]
fn an_application_with_no_posting_opens_its_jobs_original_link_in_the_browser_and_has_no_link_without_one() {
    let run = |source: Json| {
        let mut w = world(move |_, path, _| match base(path) {
            "/documents/d1" => data(with_application()),
            "/applications/a1" => data(json!({ "id": "a1", "jobId": "jobs-row", "postingId": null, "sourceUrl": source })),
            _ => error(404, "NOT_FOUND"),
        });
        view(&mut w, "document", "d1", "")
    };
    let v = run(json!("https://careers.example.com/1"));
    assert_eq!(
        (v.has_posting, v.posting_app.as_str(), v.posting_web.as_str()),
        (true, "", "https://careers.example.com/1")
    );
    let v = run(Json::Null);
    assert_eq!((v.posting_app.as_str(), v.posting_web.as_str()), ("", ""));
    assert_eq!(run(json!("javascript:alert(1)")).posting_web, "");
}

#[test]
fn a_posting_that_cannot_be_read_leaves_the_document_with_its_posting_actions_but_no_link() {
    let mut w = world(|_, path, _| {
        if path == "/documents/d1" {
            data(with_application())
        } else {
            error(404, "NOT_FOUND")
        }
    });
    let v = view(&mut w, "document", "d1", "");
    assert_eq!((v.has_posting, v.posting_app.as_str(), v.posting_web.as_str()), (true, "", ""));
}

#[test]
fn a_push_document_whose_version_profile_or_job_the_server_cannot_give_still_opens_empty_and_not_waiting() {
    let mut w = world(|_, path, _| if path == "/documents/d1" { data(head()) } else { error(404, "NOT_FOUND") });
    let v = view(&mut w, "document", "d1", "j1");
    assert_eq!((v.found, v.has_posting, v.making, v.make_failed), (true, false, false, false));
    assert!(!v.is_copy);
    assert_eq!((v.name.as_str(), v.intro.as_str(), v.careers.len()), ("", "", 0));
}

#[test]
fn a_posting_copy_is_flagged_without_an_application() {
    let mut w = world(|_, path, _| match base(path) {
        "/documents/d2" => data(json!({
            "id": "d2",
            "title": "이력서 v3",
            "status": "ACTIVE",
            "applicationId": null,
            "baseDocumentId": "d1",
            "postingTitle": "토스 · 백엔드 엔지니어"
        })),
        "/documents/d2/versions" => data(json!([])),
        "/me/profile" => data(json!({})),
        _ => error(404, "NOT_FOUND"),
    });
    let v = view(&mut w, "document", "d2", "");
    assert!(v.is_copy);
    assert!(!v.has_posting);
    assert_eq!(v.title, "이력서 v3");
}

#[test]
fn a_job_that_ended_without_a_body_is_not_waited_for_and_says_it_failed() {
    let run = |status: &'static str| {
        let mut w = world(move |_, path, _| {
            if path == "/documents/d1" {
                data(head())
            } else {
                data(json!({ "status": status }))
            }
        });
        let v = view(&mut w, "document", "d1", "j1");
        (v.making, v.make_failed)
    };
    assert_eq!(run("FAILED"), (false, true));
    assert_eq!(run("DEAD"), (false, true));
    assert_eq!(run("DONE"), (false, false));
}

#[test]
fn a_dropped_connection_or_a_server_error_is_not_missing_and_the_read_fails() {
    let docview = |w: &mut World, kind: &str, job: &str| fails(w, "docView", &[s(kind), s("d1"), s(job)]);
    docview(&mut world(|_, _, _| offline("down")), "document", "");
    docview(&mut world(|_, _, _| error(500, "X")), "file", "");
    docview(
        &mut world(|_, path, _| if path == "/documents/d1" { data(head()) } else { error(500, "X") }),
        "document",
        "j1",
    );
    let mut version_down = world(|_, path, _| match base(path) {
        "/documents/d1" => data(head()),
        "/documents/d1/versions" => error(500, "X"),
        _ => error(404, "NOT_FOUND"),
    });
    docview(&mut version_down, "document", "");
    let mut parts_down = world(|_, path, _| match base(path) {
        "/documents/d1" => data(head()),
        "/documents/d1/versions" => data(json!([])),
        _ => error(500, "X"),
    });
    let v = view(&mut parts_down, "document", "d1", "");
    assert_eq!((v.found, v.name.as_str(), v.careers.len()), (true, "", 0));
}

#[test]
fn an_archived_document_and_a_failed_read_are_not_found() {
    let mut archived = head();
    archived["status"] = json!("ARCHIVED");
    assert!(!view(&mut world(move |_, _, _| data(archived.clone())), "document", "d1", "").found);
    assert!(!view(&mut world(|_, _, _| error(404, "NOT_FOUND")), "file", "f1", "").found);
    let name: shapes::DocName = ask(&mut world(|_, _, _| error(404, "NOT_FOUND")), "docName", &[s("document"), s("d1")]);
    assert_eq!((name.found, name.title.as_str()), (false, ""));
}

#[test]
fn the_rename_sheet_starts_from_the_head_only() {
    let mut w = world(|_, _, _| data(head()));
    let name: shapes::DocName = ask(&mut w, "docName", &[s("document"), s("d1")]);
    assert_eq!((name.found, name.title.as_str()), (true, "기본 이력서"));
    let mut w = world(|_, _, _| data(json!({ "fileName": "서준_이력서.pdf" })));
    let name: shapes::DocName = ask(&mut w, "docName", &[s("file"), s("f1")]);
    assert_eq!(name.title, "서준_이력서");
    assert_eq!(fails(&mut world(|_, _, _| error(500, "X")), "docName", &[s("file"), s("f1")]).status, 500);
}

fn draft() -> Json {
    json!({ "displayName": "김서준", "headline": "", "tenureYears": 3, "intro": "소개", "careers": [], "skills": ["Go"] })
}

#[test]
fn a_file_says_what_it_is_and_is_shown_as_the_original_whatever_the_draft_would_say() {
    let mut w = world(|_, path, _| match base(path) {
        "/sources/f1" => data(json!({ "id": "f1", "textQuality": "READABLE" })),
        "/materials/file/f1" => data(json!({ "mimeType": "application/pdf", "size": 94081 })),
        _ => error(500, "X"),
    });
    let p = paper(&mut w);
    assert_eq!(
        (p.state.as_str(), p.mime_type.as_str(), p.size_label.as_str()),
        ("ready", "application/pdf", "94KB")
    );
    assert!(calls(&w).iter().all(|(_, path, _)| !path.contains("profile-draft")));
}

#[test]
fn an_unreadable_file_is_still_shown_and_the_note_is_about_turning_it_into_a_profile() {
    let mut w = world(|_, path, _| match base(path) {
        "/sources/f1" => data(json!({ "id": "f1", "textQuality": "UNREADABLE" })),
        _ => error(404, "NOT_FOUND"),
    });
    assert_eq!(paper(&mut w).state, "unreadable");
    let r = doc_reply(&mut world(|_, _, _| error(422, "UNREADABLE_SOURCE")), "convertDoc", &["f1"]);
    assert_eq!(
        (r.ok, r.error.as_str()),
        (false, "글자를 읽지 못한 파일이에요. 글자가 들어 있는 PDF로 다시 올려 주세요")
    );
}

#[test]
fn a_file_without_a_quality_or_a_failed_read_is_ready_or_failed() {
    let mut old = world(|_, path, _| {
        if base(path) == "/sources/f1" {
            data(json!({ "id": "f1" }))
        } else {
            error(404, "X")
        }
    });
    assert_eq!(paper(&mut old).state, "ready");
    assert_eq!(paper(&mut world(|_, _, _| error(500, "X"))).state, "failed");
    assert_eq!(paper(&mut world(|_, _, _| offline("down"))).state, "failed");
}

#[test]
fn a_push_document_has_no_paper_and_reads_nothing() {
    let mut w = world(|_, _, _| data(draft()));
    let p: shapes::DocPreview = ask(&mut w, "docPreview", &[s("document"), s("d1")]);
    assert_eq!(p.state, "none");
    assert!(w.calls.is_empty());
}

#[test]
fn set_base_posts_base_profile_and_answers_ok_or_the_words_to_show_and_reads_the_list_again() {
    let mut w = world(|_, _, _| data(json!({ "documentId": "d1" })));
    let before = format!("{:?}", w.app.library().materials);
    assert!(doc_reply(&mut w, "setBaseDoc", &["d1"]).ok);
    assert_ne!(format!("{:?}", w.app.library().materials), before);
    assert_eq!(calls(&w), [("POST".into(), "/documents/d1/base-profile".into(), json!({}))]);
    let r = doc_reply(&mut world(|_, _, _| error(500, "X")), "setBaseDoc", &["d1"]);
    assert_eq!((r.ok, r.error.as_str()), (false, "기본 프로필로 바꾸지 못했어요"));
}

#[test]
fn a_file_keeps_its_extension_and_the_new_name_goes_to_patch_sources_id() {
    let mut w = world(|method, path, _| {
        if method == "GET" {
            data(json!({ "id": "f1", "fileName": "옛.pdf", "mimeType": "", "size": 1, "status": "READY" }))
        } else {
            data(json!({ "id": path }))
        }
    });
    assert_eq!(
        doc_reply(&mut w, "renameDoc", &["file", "f1", "새"]),
        shapes::DocReply {
            ok: true,
            error: "".into(),
            id: "".into(),
            job_id: "".into()
        }
    );
    assert_eq!(
        calls(&w).last().unwrap(),
        &("PATCH".into(), "/sources/f1".into(), json!({ "fileName": "새.pdf" }))
    );
}

#[test]
fn a_document_is_renamed_at_the_revision_it_read_and_retried_at_the_one_the_server_names() {
    let first = Rc::new(Cell::new(true));
    let mut w = world(move |method, _, _| {
        if method == "GET" {
            return data(head());
        }
        if first.replace(false) {
            return reply(
                409,
                json!({ "error": { "code": "REVISION_CONFLICT", "message": "x", "details": { "currentRevision": 5 } } }),
            );
        }
        data(head())
    });
    assert!(doc_reply(&mut w, "renameDoc", &["document", "d1", "새 이력서"]).ok);
    let patches: Vec<Json> = calls(&w).into_iter().filter(|c| c.0 == "PATCH").map(|c| c.2).collect();
    assert_eq!(
        patches,
        [
            json!({ "expectedRevision": 4, "title": "새 이력서" }),
            json!({ "expectedRevision": 5, "title": "새 이력서" })
        ]
    );
}

#[test]
fn a_conflict_at_the_same_revision_or_without_one_is_not_retried() {
    for details in [json!({ "currentRevision": 4 }), json!({}), json!({ "currentRevision": 4.5 })] {
        let mut w = world(move |method, _, _| {
            if method == "GET" {
                data(head())
            } else {
                reply(409, json!({ "error": { "code": "REVISION_CONFLICT", "message": "x", "details": details } }))
            }
        });
        assert!(!doc_reply(&mut w, "renameDoc", &["document", "d1", "a"]).ok);
        assert_eq!(calls(&w).iter().filter(|c| c.0 == "PATCH").count(), 1);
    }
}

#[test]
fn a_failed_rename_answers_the_words_to_show() {
    assert_eq!(
        doc_reply(&mut world(|_, _, _| error(500, "X")), "renameDoc", &["document", "d1", "a"]),
        shapes::DocReply {
            ok: false,
            error: "서류 이름을 바꾸지 못했어요".into(),
            id: "".into(),
            job_id: "".into()
        }
    );
}

#[test]
fn duplicate_copies_the_head_and_the_latest_version_into_a_new_document() {
    let mut w = world(|method, path, _| match (method, base(path)) {
        ("GET", "/documents/d1") => data(head()),
        ("GET", _) => data(json!([{ "content": { "a": 1 }, "blocks": [{ "id": "b", "text": "t" }] }])),
        (_, "/documents") => data(json!({ "id": "d2", "revision": 1, "status": "ACTIVE", "title": "기본 이력서 사본" })),
        _ => data(json!({})),
    });
    assert_eq!(
        doc_reply(&mut w, "duplicateDoc", &["d1"]),
        shapes::DocReply {
            ok: true,
            error: "".into(),
            id: "d2".into(),
            job_id: "".into()
        }
    );
    let posts: Vec<(String, Json)> = calls(&w).into_iter().filter(|c| c.0 == "POST").map(|c| (c.1, c.2)).collect();
    assert_eq!(
        posts,
        [
            (
                "/documents".into(),
                json!({ "applicationId": null, "title": "기본 이력서 사본", "kind": "RESUME", "template": "SIMPLE", "language": "ko" })
            ),
            (
                "/documents/d2/versions".into(),
                json!({ "expectedRevision": 1, "content": { "a": 1 }, "blocks": [{ "id": "b", "text": "t" }] })
            ),
        ]
    );
}

#[test]
fn a_copy_whose_version_fails_is_archived_and_reported() {
    let mut w = world(|method, path, _| match (method, base(path)) {
        ("GET", "/documents/d1") => data(head()),
        ("GET", _) => data(json!([{ "content": { "a": 1 } }])),
        (_, "/documents") => data(json!({ "id": "d2", "revision": 1 })),
        (_, p) if p.ends_with("/versions") => error(500, "X"),
        _ => data(json!({})),
    });
    assert_eq!(
        doc_reply(&mut w, "duplicateDoc", &["d1"]),
        shapes::DocReply {
            ok: false,
            error: "서류를 복제하지 못했어요".into(),
            id: "".into(),
            job_id: "".into()
        }
    );
    assert_eq!(
        calls(&w).last().unwrap(),
        &("POST".into(), "/documents/d2/archive".into(), json!({ "expectedRevision": 1 }))
    );
}

#[test]
fn a_copy_of_a_document_without_a_body_makes_no_version() {
    let mut w = world(|method, path, _| match (method, base(path)) {
        ("GET", "/documents/d1") => data(head()),
        ("GET", _) => data(json!([])),
        _ => data(json!({ "id": "d2", "revision": 1 })),
    });
    assert_eq!(doc_reply(&mut w, "duplicateDoc", &["d1"]).id, "d2");
    assert_eq!(calls(&w).iter().filter(|c| c.0 == "POST").count(), 1);
}

#[test]
fn convert_answers_the_id_of_the_profile_document_it_made() {
    let mut w = world(|_, _, _| data(json!({ "documentId": "d9", "jobId": "j1" })));
    assert_eq!(
        doc_reply(&mut w, "convertDoc", &["f1"]),
        shapes::DocReply {
            ok: true,
            error: "".into(),
            id: "d9".into(),
            job_id: "j1".into()
        }
    );
    assert_eq!(calls(&w), [("POST".into(), "/documents/f1/profile".into(), json!({}))]);
}

#[test]
fn a_reply_without_a_document_or_a_failure_is_the_failure_words() {
    assert_eq!(
        doc_reply(&mut world(|_, _, _| data(json!({}))), "convertDoc", &["f1"]).error,
        "지원용 프로필을 만들지 못했어요"
    );
    assert!(!doc_reply(&mut world(|_, _, _| error(500, "X")), "convertDoc", &["f1"]).ok);
}

#[test]
fn a_doc_view_and_a_file_preview_ask_their_reads_at_once_as_the_typescript_promise_all_did() {
    use crate::app::flow::{Flow, Got, Need, Next};
    let response = |v: Json| match data(v) {
        exact_runner::Outcome::Response(r) => Got::Api(Ok(r)),
        _ => unreachable!(),
    };
    let paths = |next: Next| match next {
        Next::Need(Need::All(asks)) => asks.into_iter().map(|(_, path, _)| path).collect::<Vec<_>>(),
        other => panic!("one batch, not {other:?}"),
    };
    let mut w = world(|_, _, _| offline("x"));
    let mut doc = crate::features::materials::sources::docs::View::new("document", "d1", "j1");
    doc.step(&mut w.app, &mut w.store, 0.0, Got::Start);
    assert_eq!(
        paths(doc.step(&mut w.app, &mut w.store, 0.0, response(with_application()))),
        ["documents/d1/versions", "me/profile", "ai/jobs/j1", "applications/a1"]
    );
    let mut file = crate::features::materials::sources::docs::paper("file", "f1");
    assert_eq!(paths(file.step(&mut w.app, &mut w.store, 0.0, Got::Start)), ["sources/f1", "materials/file/f1"]);
}

#[test]
fn a_removed_original_is_named_on_the_preview_and_null_or_missing_is_not() {
    let world_with = |reason: Json| {
        world(move |_, path, _| match base(path) {
            "/sources/f1" => data(json!({ "id": "f1", "textQuality": "READABLE", "originalRemovedReason": reason.clone() })),
            "/materials/file/f1" => data(json!({ "mimeType": "text/plain", "size": 1200 })),
            _ => error(404, "X"),
        })
    };
    let p = paper(&mut world_with(json!("RESIDENT_NUMBER")));
    assert_eq!(p.mime_type, "text/plain");
    assert_eq!(p.notice, keep_hangul_words("주민등록번호를 가리고 글자만 저장했어요."));
    assert_eq!(paper(&mut world_with(Json::Null)).notice, "");
    let mut missing = world(|_, path, _| match base(path) {
        "/sources/f1" => data(json!({ "id": "f1", "textQuality": "READABLE" })),
        "/materials/file/f1" => data(json!({ "mimeType": "application/pdf", "size": 1 })),
        _ => error(404, "X"),
    });
    assert_eq!(paper(&mut missing).notice, "");
}

#[test]
fn the_viewer_asks_for_a_new_upload_only_when_no_masked_text_was_saved() {
    let paper_of = |name: &'static str, mime: Option<&'static str>| {
        let mut w = world(move |_, path, _| match base(path) {
            "/sources/f1" => data(json!({ "id": "f1", "fileName": name, "originalRemovedReason": "RESIDENT_NUMBER" })),
            "/materials/file/f1" => match mime {
                Some(mime) => data(json!({ "mimeType": mime, "size": 1 })),
                None => error(404, "X"),
            },
            _ => error(404, "X"),
        });
        paper(&mut w).notice
    };
    let masked = keep_hangul_words("주민등록번호를 가리고 글자만 저장했어요.");
    let again = keep_hangul_words("주민등록번호가 있어서 원본 파일을 지웠어요. 번호를 가린 파일을 다시 올려 주세요.");
    assert_eq!(paper_of("이력서.pdf", Some("application/pdf")), again);
    assert_eq!(paper_of("이력서.txt", None), masked);
    assert_eq!(paper_of("이력서.pdf", None), again);
}

#[test]
fn an_unknown_file_that_becomes_removed_reads_the_new_name_and_type_on_the_next_read() {
    let removed = Rc::new(Cell::new(false));
    let flag = removed.clone();
    let mut w = world(move |_, path, _| match base(path) {
        "/sources/f1" if flag.get() => data(json!({
            "id": "f1",
            "fileName": "이력서.txt",
            "textQuality": "READABLE",
            "originalRemovedReason": "RESIDENT_NUMBER"
        })),
        "/sources/f1" => data(json!({ "id": "f1", "fileName": "이력서.pdf", "textQuality": "UNKNOWN" })),
        "/materials/file/f1" if flag.get() => data(json!({ "mimeType": "text/plain", "size": 1200 })),
        "/materials/file/f1" => data(json!({ "mimeType": "application/pdf", "size": 312000 })),
        _ => error(404, "X"),
    });
    let first = paper(&mut w);
    assert_eq!(
        (first.state.as_str(), first.mime_type.as_str(), first.notice.as_str()),
        ("ready", "application/pdf", "")
    );
    assert_eq!(view(&mut w, "file", "f1", "").file_name, "이력서.pdf");
    removed.set(true);
    let second = paper(&mut w);
    assert_eq!(second.mime_type, "text/plain");
    assert_eq!(second.notice, keep_hangul_words("주민등록번호를 가리고 글자만 저장했어요."));
    let renamed = view(&mut w, "file", "f1", "");
    assert_eq!((renamed.title.as_str(), renamed.file_name.as_str()), ("이력서", "이력서.txt"));
}

#[test]
fn a_document_page_takes_its_kind_from_the_document_answer() {
    let mut w = world(|_, path, _| match base(path) {
        "/documents/d1" => {
            let mut head = head();
            head["kind"] = json!("COVER_LETTER");
            data(head)
        }
        "/documents/d1/versions" => data(json!([])),
        _ => data(json!({})),
    });
    let v = view(&mut w, "document", "d1", "");
    assert_eq!((v.doc_kind.as_str(), v.kind_label.as_str()), ("COVER_LETTER", "자기소개서"));
}
