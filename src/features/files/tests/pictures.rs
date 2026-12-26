use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value as Json};

use super::{native_reply, upload_unmocked, world};
use crate::shapes;
use crate::shared::testing::reply;

const NUMBER: &str = "900101-1234567";
const MASKED: &str = "900101-1******";

struct Run {
    up: shapes::Uploaded,
    ops: Vec<Json>,
    sent: Vec<Option<String>>,
}

impl Run {
    fn written(&self) -> &Json {
        self.ops.iter().find(|call| call["op"] == "writeUpload").expect("a written body")
    }

    fn read(&self) -> bool {
        self.ops.iter().any(|call| call["op"] == "readScan")
    }
}

fn page(chars: usize, picture: bool, text: &str) -> Json {
    json!({ "chars": chars, "picture": picture, "text": text })
}

fn run(info: Json, read: Vec<Json>) -> Run {
    let (mut w, seen) = world(|_| reply(201, json!({ "data": { "id": "s1", "fileName": "a", "originalRemovedReason": null } })));
    w.now = 1_797_916_800_000.0;
    let ops = Rc::new(RefCell::new(Vec::new()));
    let seen_ops = ops.clone();
    w.native = Box::new(move |r| {
        let call: Json = serde_json::from_slice(&r.body).unwrap_or_default();
        seen_ops.borrow_mut().push(call.clone());
        Some(native_reply(match call["op"].as_str().unwrap_or_default() {
            "pdfText" => info.clone(),
            "readScan" => json!({ "ok": true, "scan": false, "pageCount": read.len(), "pages": read.clone() }),
            "writeUpload" => json!({ "ok": true, "path": "app:/tmp/picked/upload-1.multipart", "contentType": "multipart/form-data; boundary=B" }),
            _ => json!({ "ok": true }),
        }))
    });
    let up = upload_unmocked(&mut w, "material", "scan.pdf", "application/pdf", 3.0);
    let sent = seen.borrow().iter().map(|r| r.body_from.clone()).collect();
    let ops = ops.borrow().clone();
    Run { up, ops, sent }
}

fn info(pages: Vec<Json>) -> Json {
    json!({ "ok": true, "pageCount": pages.len(), "pages": pages })
}

const BODY: &str = "app:/tmp/picked/upload-1.multipart";
const PICKED: &str = "app:/tmp/picked/1.pdf";

#[test]
fn a_picture_on_a_page_with_text_is_read_and_a_number_in_it_sends_the_masked_text_alone() {
    let words = "포트폴리오 소개 글이에요. 백엔드를 만들었어요.";
    let done = run(info(vec![page(100, true, words)]), vec![page(100, true, &format!("{words}\n{NUMBER}"))]);
    assert!(done.up.ok && done.read());
    let write = done.written();
    assert_eq!(write["text"], format!("{words}\n{MASKED}"));
    assert_eq!((write["residentNumberFound"].as_str(), write["pageCount"].as_u64()), (Some("true"), Some(1)));
    assert!(write.get("filePath").is_none());
    assert_eq!(done.sent, [Some(BODY.to_string())]);
}

#[test]
fn pictures_with_no_number_send_the_file_and_every_word() {
    let done = run(info(vec![page(100, true, "글")]), vec![page(100, true, "글\n회의록")]);
    let write = done.written();
    assert_eq!((write["text"].as_str(), write["filePath"].as_str()), (Some("글\n회의록"), Some(PICKED)));
}

#[test]
fn a_number_in_the_text_layer_or_the_file_properties_sends_the_masked_text_alone() {
    let in_text = run(info(vec![page(100, false, &format!("번호 {NUMBER}"))]), vec![]);
    assert_eq!(in_text.written()["text"], format!("번호 {MASKED}"));
    let mut hidden = info(vec![page(100, false, "본문")]);
    hidden["properties"] = json!(format!("이력서 {NUMBER}"));
    let in_title = run(hidden, vec![]);
    assert_eq!(in_title.written()["text"], format!("본문\n\n이력서 {MASKED}"));
    for done in [in_text, in_title] {
        assert!(!done.read() && done.written().get("filePath").is_none());
    }
}

#[test]
fn a_file_with_attached_files_goes_as_text_with_a_number_and_not_at_all_without_one() {
    let attached = |text: &str| {
        let mut value = info(vec![page(100, false, text)]);
        value["attachments"] = json!(true);
        value
    };
    let found = run(attached(NUMBER), vec![]);
    assert!(found.written().get("filePath").is_none());
    let none = run(attached("본문"), vec![]);
    assert_eq!((none.up.ok, none.up.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
    assert!(none.sent.is_empty());
}

#[test]
fn pages_with_text_and_a_picture_count_to_a_hundred_and_scans_still_to_twenty() {
    let thirty: Vec<Json> = (0..30).map(|_| page(100, true, "글")).collect();
    assert!(run(info(thirty.clone()), thirty).up.ok);
    let over = run(info((0..101).map(|_| page(100, true, "글")).collect()), vec![]);
    assert_eq!(over.up.error_body, "그림이 있는 쪽은 100쪽까지 읽을 수 있어요. 이 파일에는 101쪽이 있어요.");
    assert!(!over.read() && over.sent.is_empty());
}

#[test]
fn a_long_text_with_no_number_sends_the_file_as_it_is_and_with_one_sends_nothing() {
    let long = "가".repeat(100_001);
    let clean = run(info(vec![page(100_001, true, &long)]), vec![page(100_001, true, &long)]);
    assert!(clean.up.ok && clean.read());
    assert!(!clean.ops.iter().any(|call| call["op"] == "writeUpload"));
    assert_eq!(clean.sent.len(), 1);
    let marked = format!("{long} {NUMBER}");
    let found = run(info(vec![page(100_001, true, &long)]), vec![page(100_001, true, &marked)]);
    assert!(!found.up.ok && found.sent.is_empty());
}

#[test]
fn page_texts_too_large_to_answer_are_refused_as_too_long() {
    let done = run(json!({ "ok": false, "error": "tooLarge" }), vec![]);
    assert_eq!(
        (done.up.ok, done.up.error_body.as_str()),
        (false, "글자가 너무 많은 파일이에요. 파일을 나눠서 올려 주세요.")
    );
    assert!(done.sent.is_empty());
}
