use std::cell::RefCell;
use std::rc::Rc;

use exact_runner::{Outcome, Request};
use serde_json::{json, Value as Json};
use unicode_normalization::UnicodeNormalization;

use super::sources::base36;
use crate::app::kit::{ask, error, json as reply, n, s};
use crate::app::world::{signed_in, World, BASE, NOW};
use crate::shapes;
use crate::shared::testing::header;

mod notice;
mod pictures;

type Seen = Rc<RefCell<Vec<Request>>>;

fn world(route: impl Fn(&Request) -> exact_runner::Outcome + 'static) -> (World, Seen) {
    let seen: Seen = Rc::default();
    let kept = seen.clone();
    let w = World::new(&signed_in(), move |r| {
        kept.borrow_mut().push(r.clone());
        Some(route(r))
    });
    (w, seen)
}

fn path(r: &Request) -> String {
    r.url.replace(BASE, "")
}

fn save(w: &mut World, kind: &str, reference: &str, name: &str, photo: bool) -> shapes::SavedFile {
    ask(w, "saveFile", &[s(kind), s(reference), s(name), exact_runner::Value::Bool(photo)])
}

fn folder(count: u64) -> String {
    format!("app:/cache/share/{}{}", base36(NOW as u64), base36(count))
}

fn ok(path: &str, name: &str) -> shapes::SavedFile {
    shapes::SavedFile {
        ok: true,
        path: path.into(),
        name: name.into(),
        error_title: String::new(),
        error_body: String::new(),
    }
}

#[test]
fn ids_are_the_clock_and_a_count_in_base_36() {
    assert_eq!(
        (base36(0), base36(35), base36(36), base36(1_000_000)),
        ("0".into(), "z".into(), "10".into(), "lfls".into())
    );
}

#[test]
fn each_kind_downloads_into_its_own_share_folder_with_body_to_and_the_bearer_token() {
    let (mut w, seen) = world(|r| {
        if r.url.ends_with("/documents/d1") {
            reply(
                200,
                json!({ "data": { "title": "경력기술서", "finalizedVersionId": null, "latestVersionId": "v3" } }),
            )
        } else {
            reply(200, Json::Null)
        }
    });
    assert_eq!(
        save(&mut w, "artifact", "/conversations/c1/artifacts/r.pdf", "r.pdf", false),
        ok(&format!("{}/r.pdf", folder(0)), "r.pdf")
    );
    assert_eq!(
        save(&mut w, "source", "s 1", "이력서.docx", false),
        ok(&format!("{}/이력서.docx", folder(1)), "이력서.docx")
    );
    assert_eq!(save(&mut w, "profile", "", "채영", true), ok(&format!("{}/채영.pdf", folder(2)), "채영.pdf"));
    assert_eq!(
        save(&mut w, "document", "d1", "", false),
        ok(&format!("{}/경력기술서.pdf", folder(3)), "경력기술서.pdf")
    );
    let sent: Vec<(String, Option<String>)> = seen.borrow().iter().map(|r| (path(r), r.body_to.clone())).collect();
    assert_eq!(
        sent,
        [
            ("/conversations/c1/artifacts/r.pdf".into(), Some(format!("{}/r.pdf", folder(0)))),
            ("/sources/s%201/content".into(), Some(format!("{}/이력서.docx", folder(1)))),
            ("/me/profile/pdf?photo=1".into(), Some(format!("{}/채영.pdf", folder(2)))),
            ("/documents/d1".into(), None),
            (
                "/documents/d1/versions/v3/export?format=PDF".into(),
                Some(format!("{}/경력기술서.pdf", folder(3)))
            ),
        ]
    );
    assert!(seen.borrow().iter().all(|r| header(r, "Authorization") == Some("Bearer a")));
    assert_eq!(w.app.library().files.last, Some(format!("{}/경력기술서.pdf", folder(3))));
}

#[test]
fn a_refused_download_keeps_its_server_code_and_an_unfinished_document_has_nothing_to_export() {
    let (mut w, _) = world(|r| {
        if r.url.contains("/export") {
            error(409, "DOCUMENT_NOT_FINALIZED")
        } else {
            reply(200, json!({ "data": { "title": "t", "finalizedVersionId": "v1", "latestVersionId": "v1" } }))
        }
    });
    let saved = save(&mut w, "document", "d1", "a", false);
    assert_eq!(
        (saved.ok, saved.name.as_str(), saved.error_body.as_str()),
        (false, "a", "아직 마무리되지 않은 서류라 공유할 수 없어요.")
    );
    let (mut empty, seen) = world(|_| reply(200, json!({ "data": { "title": "t", "finalizedVersionId": null, "latestVersionId": null } })));
    let saved = save(&mut empty, "document", "d1", "a", false);
    assert_eq!(
        (saved.ok, saved.error_body.as_str()),
        (false, "파일을 공유하지 못했어요. 잠시 뒤에 다시 해 주세요.")
    );
    assert_eq!(seen.borrow().len(), 1);
}

#[test]
fn an_artifact_outside_the_api_is_refused_with_the_open_failed_words_and_nothing_is_sent() {
    let (mut w, seen) = world(|_| reply(200, Json::Null));
    let saved = save(&mut w, "artifact", "https://cdn.example/a.pdf", "a.pdf", false);
    assert_eq!(
        (saved.ok, saved.error_title.as_str(), saved.error_body.as_str()),
        (false, "파일을 열지 못했어요", "잠시 뒤에 다시 해 주세요.")
    );
    assert!(seen.borrow().is_empty());
}

fn native_reply(value: Json) -> Outcome {
    Outcome::Response(exact_runner::Response {
        status: 200,
        headers: vec![],
        body: value.to_string().into_bytes(),
    })
}

fn readable_pdf(w: &mut World) {
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        assert_eq!(call["op"], "pdfText");
        Some(native_reply(json!({
            "ok": true,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 100, "picture": false, "text": "readable text"}],
        })))
    });
}

fn upload_unmocked(w: &mut World, purpose: &str, name: &str, mime: &str, size: f64) -> shapes::Uploaded {
    ask(w, "uploadFile", &[s(purpose), s("app:/tmp/picked/1.pdf"), s(name), s(mime), n(size)])
}

fn upload(w: &mut World, purpose: &str, name: &str, mime: &str, size: f64) -> shapes::Uploaded {
    if purpose == "material" && (mime == "application/pdf" || name.to_lowercase().ends_with(".pdf")) {
        readable_pdf(w);
    }
    upload_unmocked(w, purpose, name, mime, size)
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn a_name_past_the_servers_200_characters_goes_up_cut_before_its_extension() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    let long = format!("{}.pdf", "이력서".repeat(80));
    let up = upload(&mut w, "material", &long, "application/pdf", 3.0);
    assert_eq!((up.ok, up.name.as_str()), (true, long.as_str()));
    let sent = percent_decoded(header(&seen.borrow()[0], "X-File-Name").unwrap());
    assert_eq!((sent.encode_utf16().count(), sent.ends_with(".pdf")), (200, true));
}

const TWENTY_MIB: f64 = 20.0 * 1024.0 * 1024.0;

#[test]
fn a_file_goes_up_as_its_own_bytes_from_the_picked_path_with_its_type_and_composed_name() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1", "fileName": "x", "status": "STORED" } })));
    let name: String = "게이트 \"최종\" 이력서.pdf".nfd().collect();
    let up = upload(&mut w, "material", &name, "", TWENTY_MIB);
    assert_eq!((up.ok, up.id.as_str(), up.name.as_str()), (true, "s1", name.as_str()));
    let r = seen.borrow()[0].clone();
    assert_eq!((r.method.as_str(), path(&r).as_str()), ("POST", "/sources?kind=RESUME"));
    assert_eq!(r.body_from.as_deref(), Some("app:/tmp/picked/1.pdf"));
    assert!(r.body.is_empty());
    assert_eq!(r.body_from_refusal(), None);
    assert_eq!(header(&r, "Content-Type"), Some("application/pdf"));
    let sent = header(&r, "X-File-Name").unwrap();
    assert!(sent.is_ascii());
    let decoded = percent_decoded(sent);
    assert_eq!(decoded, "게이트 \"최종\" 이력서.pdf".nfc().collect::<String>());
    assert_eq!(header(&r, "Authorization"), Some("Bearer a"));
}

#[test]
fn a_file_past_twenty_mib_or_of_another_type_is_refused_before_anything_is_sent() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    let up = upload(&mut w, "material", "a.pdf", "application/pdf", TWENTY_MIB + 1.0);
    assert_eq!((up.ok, up.error_title.as_str()), (false, "20MB까지 올릴 수 있어요"));
    let up = upload(&mut w, "material", "a.txt", "text/plain", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "올릴 수 없는 파일이에요", "PDF, Word 파일만 올릴 수 있어요.")
    );
    let up = upload(&mut w, "chat", "a.txt", "text/plain", 3.0);
    assert!(up.ok);
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(header(&seen.borrow()[0], "Content-Type"), Some("text/plain"));
}

#[test]
fn a_refused_upload_answers_the_words_for_its_status_and_reason() {
    let run = |status: u16, details: Json| {
        let (mut w, _) = world(move |_| reply(status, json!({ "error": { "code": "X", "message": "x", "details": details } })));
        let up = upload(&mut w, "material", "a.pdf", "application/pdf", 3.0);
        assert!(!up.ok);
        up.error_title
    };
    assert_eq!(run(413, Json::Null), "20MB까지 올릴 수 있어요");
    assert_eq!(run(413, json!({ "reason": "UPLOAD_QUOTA" })), "파일을 더 올릴 수 없어요");
    assert_eq!(run(415, Json::Null), "올릴 수 없는 파일이에요");
    assert_eq!(run(500, Json::Null), "파일을 올리지 못했어요");
    let (mut w, _) = world(|_| reply(400, json!({ "error": { "code": "VALIDATION", "message": "unsupported file type" } })));
    let up = upload(&mut w, "material", "a.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.error_title.as_str(), up.error_body.as_str()),
        ("올릴 수 없는 파일이에요", "PDF, Word 파일만 올릴 수 있어요.")
    );
}

#[test]
fn a_storage_quota_413_shows_used_and_limit_and_never_repeats_the_title() {
    for purpose in ["material", "chat"] {
        let (mut w, _) = world(|_| {
            reply(
                413,
                json!({ "error": { "code": "STORAGE_QUOTA_EXCEEDED", "message": "저장 공간이 가득 찼어요", "details": { "limitBytes": 1073741824, "usedBytes": 1073741824 } } }),
            )
        });
        let up = upload(&mut w, purpose, "a.pdf", "application/pdf", 3.0);
        assert_eq!(
            (up.ok, up.error_title.as_str(), up.error_body.as_str()),
            (
                false,
                "저장 공간이 가득 찼어요",
                "1.0GB 중 1.0GB를 쓰고 있어요. 파일을 지우고 다시 올려 주세요."
            ),
            "{purpose}"
        );
    }
}

#[test]
fn save_file_answers_and_asks_as_the_typescript_one_did() {
    crate::app::parity::replay(include_str!("fixtures/parity/sources.json"));
}

#[test]
fn a_preview_keeps_its_own_file_so_a_share_never_removes_it_and_dropping_it_clears_the_folder() {
    let (mut w, _) = world(|_| reply(200, json!({ "data": {} })));
    let shown: shapes::SavedFile = ask(&mut w, "previewFile", &[s("source"), s("f1"), s("이력서.pdf")]);
    assert!(shown.path.starts_with("app:/cache/preview/") && shown.path.ends_with("/이력서.pdf"));
    let shared = save(&mut w, "source", "f2", "다른.pdf", false);
    assert!(shared.path.starts_with("app:/cache/share/"));
    assert_eq!(w.app.library().files.preview.as_deref(), Some(shown.path.as_str()));
    let dropped: shapes::SavedFile = ask(&mut w, "dropPreview", &[]);
    assert!(dropped.ok);
    assert_eq!(w.app.library().files.preview, None);
}

#[test]
fn a_sent_file_is_read_from_the_application_it_was_sent_with() {
    let (mut w, _) = world(|_| reply(200, json!({ "data": {} })));
    let shown: shapes::SavedFile = ask(&mut w, "previewFile", &[s("sent"), s("a1/f1"), s("이력서.pdf")]);
    assert!(shown.path.starts_with("app:/cache/preview/") && shown.path.ends_with("/이력서.pdf"));
    assert_eq!(w.paths(), ["GET /applications/a1/sent/files/f1"]);
}

#[test]
fn scan_progress_reads_the_native_state_and_watches_its_topic() {
    let (mut w, _) = world(|_| reply(200, json!({})));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        assert_eq!(call["op"], "scanState");
        Some(Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: json!({"ok": true, "id": "u1", "done": false, "running": true, "page": 3, "total": 12})
                .to_string()
                .into_bytes(),
        }))
    });
    let progress: shapes::ScanProgress = ask(&mut w, "scanProgress", &[]);
    assert_eq!((progress.id.as_str(), progress.running, progress.page, progress.total), ("u1", true, 3.0, 12.0));
    assert!(w.store.take_topics().contains(&super::sources::SCAN_TOPIC.to_string()));
}

#[test]
fn a_native_without_scan_state_is_not_running() {
    let (mut w, _) = world(|_| reply(200, json!({})));
    w.native = Box::new(|_| {
        Some(Outcome::Failed {
            kind: exact_runner::FailureKind::Unsupported,
            message: "no native module".into(),
        })
    });
    let progress: shapes::ScanProgress = ask(&mut w, "scanProgress", &[]);
    assert_eq!((progress.running, progress.page, progress.total), (false, 0.0, 0.0));
}

#[test]
fn more_than_twenty_scanned_pages_stop_before_reading_with_the_limit_text() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        assert_eq!(call["op"], "pdfText");
        let pages: Vec<Json> = (0..21).map(|index| json!({"index": index, "chars": 0, "picture": true, "text": ""})).collect();
        Some(native_reply(json!({"ok": true, "pageCount": 21, "pages": pages})))
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (
            false,
            "올릴 수 없는 파일이에요",
            "스캔한 쪽은 20쪽까지 읽을 수 있어요. 이 파일에는 21쪽이 있어요."
        )
    );
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_scan_with_a_number_uploads_only_the_masked_text_and_deletes_the_body() {
    let (mut w, seen) = world(|_| {
        reply(
            201,
            json!({"data": {"id": "s1", "fileName": "scan.txt", "originalRemovedReason": "RESIDENT_NUMBER"}}),
        )
    });
    w.now = 1_797_916_800_000.0;
    let native_calls = Rc::new(RefCell::new(Vec::new()));
    let seen_native = native_calls.clone();
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        seen_native.borrow_mut().push(call.clone());
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "주민번호 900101-1234567"}],
            }))),
            "writeUpload" => Some(native_reply(json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-1.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }))),
            "deleteTemp" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.id.as_str(), up.name.as_str(), up.notice.as_str()),
        (true, "s1", "scan.txt", "주민등록번호를 가리고 글자만 저장했어요.")
    );
    let calls = native_calls.borrow();
    let write = calls.iter().find(|call| call["op"] == "writeUpload").unwrap();
    assert_eq!(write["text"], "주민번호 900101-1******");
    assert_eq!(write["residentNumberFound"], "true");
    assert_eq!(write["maskedKinds"], json!(["RESIDENT_NUMBER"]));
    assert_eq!(write["pageCount"], 1);
    assert!(write.get("filePath").is_none());
    assert!(calls
        .iter()
        .any(|call| call["op"] == "deleteTemp" && call["path"] == "app:/tmp/picked/upload-1.multipart"));
    let sent = seen.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].body_from.as_deref(), Some("app:/tmp/picked/upload-1.multipart"));
    assert_eq!(header(&sent[0], "Content-Type"), Some("multipart/form-data; boundary=B"));
}

#[test]
fn a_scan_without_a_number_sends_the_pdf_and_the_text() {
    let (mut w, _) = world(|_| reply(201, json!({"data": {"id": "s1", "fileName": "scan.pdf", "originalRemovedReason": null}})));
    let native_calls = Rc::new(RefCell::new(Vec::new()));
    let seen_native = native_calls.clone();
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        seen_native.borrow_mut().push(call.clone());
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-2.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }))),
            "deleteTemp" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!((up.ok, up.notice.as_str()), (true, ""));
    let calls = native_calls.borrow();
    let write = calls.iter().find(|call| call["op"] == "writeUpload").unwrap();
    assert_eq!(write["text"], "회의록");
    assert_eq!(write["textSource"], "DEVICE");
    assert_eq!(write["residentNumberFound"], "false");
    assert!(write.get("maskedKinds").is_none());
    assert_eq!(write["filePath"], "app:/tmp/picked/1.pdf");
}

#[test]
fn an_empty_read_sends_the_file_without_text_fields_and_shows_the_servers_sentence() {
    let (mut w, _) = world(|_| {
        reply(
            422,
            json!({
                "error": {
                    "code": "UNREADABLE_SOURCE",
                    "message": "스캔한 쪽은 읽을 수 없어요.",
                    "details": { "reason": "SCANNED_PAGE" }
                }
            }),
        )
    });
    let native_calls = Rc::new(RefCell::new(Vec::new()));
    let seen_native = native_calls.clone();
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        seen_native.borrow_mut().push(call.clone());
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": true, "text": " \n"}],
            }))),
            "writeUpload" => Some(native_reply(json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-empty.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }))),
            "scanState" => Some(native_reply(json!({"ok": true, "id": call["id"], "done": true, "running": false}))),
            "deleteTemp" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "6-hard-to-read.pdf", "application/pdf", 3.0);
    let calls = native_calls.borrow();
    let write = calls.iter().find(|call| call["op"] == "writeUpload").unwrap();
    assert!(write.get("text").is_none());
    assert!(write.get("textSource").is_none());
    assert!(write.get("residentNumberFound").is_none());
    assert!(write.get("pageCount").is_none());
    assert!(write.get("maskedKinds").is_none());
    assert_eq!(write["filePath"], "app:/tmp/picked/1.pdf");
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "글자를 읽을 수 없는 파일이에요", "스캔한 쪽은 읽을 수 없어요.")
    );
}

#[test]
fn a_number_the_server_finds_decides_the_notice_even_when_the_phone_found_none() {
    let (mut w, _) = world(|_| {
        reply(
            201,
            json!({"data": {"id": "s1", "fileName": "scan.txt", "originalRemovedReason": "RESIDENT_NUMBER"}}),
        )
    });
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-3.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }))),
            "deleteTemp" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(up.notice, "주민등록번호를 가리고 글자만 저장했어요.");
}

#[test]
fn no_native_reader_on_the_web_uploads_as_before() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.app.web = true;
    w.native = Box::new(|_| {
        Some(Outcome::Failed {
            kind: exact_runner::FailureKind::Unsupported,
            message: "no native module".into(),
        })
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert!(up.ok);
    assert_eq!(seen.borrow().len(), 1);
}

#[test]
fn cancel_scan_calls_the_native_cancel() {
    let (mut w, _) = world(|_| reply(200, json!({})));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        assert_eq!(call["op"], "cancelScan");
        assert_eq!(call["id"], "u1");
        Some(native_reply(json!({"ok": true})))
    });
    let done: shapes::Done = ask(&mut w, "cancelScan", &[s("u1")]);
    assert!(done.ok);
}

#[test]
fn a_readable_pdf_with_many_pages_and_no_pictures_uploads_its_own_bytes() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        assert_eq!(call["op"], "pdfText");
        assert_eq!(call["texts"], true);
        let pages: Vec<Json> = (0..100).map(|index| json!({"index": index, "chars": 100, "picture": false})).collect();
        Some(native_reply(json!({"ok": true, "pageCount": 100, "pages": pages})))
    });
    let up = upload_unmocked(&mut w, "material", "many.pdf", "application/pdf", 3.0);
    assert!(up.ok);
    let sent = seen.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].body_from.as_deref(), Some("app:/tmp/picked/1.pdf"));
}

#[test]
fn a_cancel_before_the_first_page_starts_no_upload() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|_| Some(native_reply(json!({"ok": false, "error": "cancelled"}))));
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!((up.ok, up.error_title.as_str(), up.error_body.as_str()), (false, "", ""));
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_cancel_while_reading_starts_no_upload() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({"ok": false, "error": "cancelled"}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!((up.ok, up.error_title.as_str(), up.error_body.as_str()), (false, "", ""));
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_cancel_after_the_last_page_starts_no_upload() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({"ok": false, "error": "cancelled"}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!((up.ok, up.error_title.as_str(), up.error_body.as_str()), (false, "", ""));
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_reader_error_uses_the_unreadable_texts() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|_| Some(native_reply(json!({"ok": false, "error": "read"}))));
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "글자를 읽을 수 없는 파일이에요", "글자를 선택할 수 있는 PDF나 Word 파일로 올려 주세요.")
    );
    assert!(seen.borrow().is_empty());
}

#[test]
fn text_over_one_hundred_thousand_code_points_is_refused_without_cutting() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    let long = format!("{} 900101-1234567", "가".repeat(100_001));
    w.now = 1_797_916_800_000.0;
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": long}],
            }))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "올릴 수 없는 파일이에요", "글자가 너무 많은 파일이에요. 파일을 나눠서 올려 주세요.")
    );
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_write_failure_asks_to_try_again_and_does_not_blame_the_network() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({"ok": false, "error": "write"}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "파일을 올리지 못했어요", "다시 시도해 주세요.")
    );
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_normal_upload_uses_the_answer_notice_too() {
    let (mut w, _) = world(|_| reply(201, json!({"data": {"id": "s1", "fileName": "x", "originalRemovedReason": "RESIDENT_NUMBER"}})));
    let up = upload(&mut w, "material", "a.pdf", "application/pdf", 3.0);
    assert_eq!(up.notice, "주민등록번호를 가리고 글자만 저장했어요.");
    assert_eq!(up.name, "a.pdf");
}

#[test]
fn a_cancel_after_the_body_was_written_ends_without_failure_text() {
    let (mut w, seen) = world(|_| reply(500, json!({"error": {"code": "INTERNAL", "message": "upload failed"}})));
    let native_calls = Rc::new(RefCell::new(Vec::new()));
    let seen_native = native_calls.clone();
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        seen_native.borrow_mut().push(call.clone());
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-9.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }))),
            "scanState" => Some(native_reply(json!({"ok": false, "id": call["id"], "error": "cancelled"}))),
            "deleteTemp" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!((up.ok, up.error_title.as_str(), up.error_body.as_str()), (false, "", ""));
    assert_eq!(seen.borrow().len(), 1);
    let calls = native_calls.borrow();
    assert!(calls.iter().any(|call| call["op"] == "scanState"));
    assert!(calls.iter().any(|call| call["op"] == "deleteTemp"));
}

#[test]
fn a_failed_upload_that_was_not_cancelled_keeps_the_failure_text() {
    let (mut w, _) = world(|_| reply(500, json!({"error": {"code": "INTERNAL", "message": "upload failed"}})));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({
                "ok": true,
                "path": "app:/tmp/picked/upload-10.multipart",
                "contentType": "multipart/form-data; boundary=B",
            }))),
            "scanState" => Some(native_reply(json!({"ok": true, "id": call["id"], "done": true, "running": false}))),
            "deleteTemp" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "파일을 올리지 못했어요", "네트워크를 확인하고 다시 올려 주세요.")
    );
}

#[test]
fn a_refused_body_file_asks_to_try_again_and_a_lost_network_names_the_network() {
    for (kind, message, body) in [
        (
            exact_runner::FailureKind::Refused,
            "exactBodyFrom app:/tmp/picked/1.pdf: denied",
            "다시 시도해 주세요.",
        ),
        (exact_runner::FailureKind::Network, "offline", "네트워크를 확인하고 다시 올려 주세요."),
    ] {
        let (mut w, _) = world(move |_| exact_runner::Outcome::Failed { kind, message: message.into() });
        let up = upload(&mut w, "material", "a.pdf", "application/pdf", 3.0);
        assert_eq!(
            (up.ok, up.error_title.as_str(), up.error_body.as_str()),
            (false, "파일을 올리지 못했어요", body)
        );
    }
}

#[test]
fn a_written_answer_without_a_path_is_a_write_failure_in_the_library() {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        match call["op"].as_str().unwrap_or_default() {
            "pdfText" => Some(native_reply(json!({
                "ok": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true}],
            }))),
            "readScan" => Some(native_reply(json!({
                "ok": true,
                "scan": true,
                "pageCount": 1,
                "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "회의록"}],
            }))),
            "writeUpload" => Some(native_reply(json!({"ok": true}))),
            other => panic!("unexpected native op {other}"),
        }
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(
        (up.ok, up.error_title.as_str(), up.error_body.as_str()),
        (false, "파일을 올리지 못했어요", "다시 시도해 주세요.")
    );
    assert!(seen.borrow().is_empty());
}

#[test]
fn the_picked_copy_goes_after_the_library_accepted_refused_failed_or_cancelled_it() {
    const PICKED: &str = "app:/tmp/picked/1.pdf";
    const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    for (status, name, mime) in [(201u16, "a.docx", DOCX), (500, "a.docx", DOCX), (201, "a.heic", "image/heic")] {
        let (mut w, _) = world(move |_| match status {
            201 => reply(201, json!({ "data": { "id": "s1" } })),
            _ => error(status, "INTERNAL"),
        });
        let up = upload_unmocked(&mut w, "material", name, mime, 3.0);
        assert_eq!(up.ok, status == 201 && mime == DOCX);
        assert_eq!(w.removed_picks, [PICKED], "{status} {mime}");
    }
    let (mut w, _) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
    w.native = Box::new(|r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        Some(native_reply(match call["op"].as_str() {
            Some("pdfText") => json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true}]}),
            _ => json!({"ok": false, "error": "cancelled"}),
        }))
    });
    upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    assert_eq!(w.removed_picks, [PICKED]);
}

fn no_answer(how: usize) -> Outcome {
    match how {
        0 => Outcome::Response(exact_runner::Response {
            status: 500,
            headers: vec![],
            body: br#"{"ok":true}"#.to_vec(),
        }),
        1 => Outcome::Response(exact_runner::Response {
            status: 200,
            headers: vec![],
            body: b"{".to_vec(),
        }),
        _ => Outcome::Failed {
            kind: exact_runner::FailureKind::Unsupported,
            message: "no answer".into(),
        },
    }
}

#[test]
fn when_the_reader_gives_no_answer_the_upload_stops_and_the_picked_file_goes() {
    for (silent_at, how) in ["pdfText", "readScan"].into_iter().flat_map(|op| (0..3).map(move |how| (op, how))) {
        let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1" } })));
        w.native = Box::new(move |r| {
            let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
            Some(match call["op"].as_str().unwrap_or_default() {
                op if op == silent_at => no_answer(how),
                "pdfText" => native_reply(json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true}]})),
                _ => native_reply(json!({"ok": true})),
            })
        });
        let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
        assert_eq!(
            (up.ok, up.error_title.as_str(), up.error_body.as_str()),
            (false, "글자를 읽을 수 없는 파일이에요", "글자를 선택할 수 있는 PDF나 Word 파일로 올려 주세요."),
            "{silent_at} {how}"
        );
        assert!(seen.borrow().is_empty(), "{silent_at} {how}");
        assert_eq!(w.removed_picks, ["app:/tmp/picked/1.pdf"], "{silent_at} {how}");
    }
}
