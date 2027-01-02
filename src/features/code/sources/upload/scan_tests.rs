use super::*;
use crate::shared::testing::{reply, store};
use exact_runner::Outcome;

fn app() -> App {
    let mut app = App::new(
        "https://api.test/api/v1",
        |_| "key".to_string(),
        crate::shared::infra::expo::Expo {
            project_id: "p".into(),
            development: true,
        },
    );
    app.set_language("ko");
    app
}

fn native(value: serde_json::Value) -> Got {
    Got::Native(Outcome::Response(exact_runner::Response {
        status: 200,
        headers: vec![],
        body: value.to_string().into_bytes(),
    }))
}

fn storage(bytes: &[u8]) -> Got {
    Got::Storage(Ok(json!({ "base64": exact_runner::agent::base64(bytes) })))
}

fn api_bytes(next: Next) -> (String, Vec<u8>) {
    match next {
        Next::Need(Need::Storage("fs.writeFile", args)) => (
            "code/attachments".into(),
            args["bytes"].as_array().unwrap().iter().filter_map(|b| b.as_u64()).map(|b| b as u8).collect(),
        ),
        _ => panic!("expected the body to be written"),
    }
}

fn body_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

#[test]
fn a_word_file_is_refused_before_any_request() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new(
        "app:/tmp/picked/1.docx",
        "a.docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        3.0,
        "B".into(),
    );
    match upload.step(&mut app, &mut store, 0.0, Got::Start) {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert!(!shape.ok);
            assert_eq!(shape.error_body, "Code에서는 Word 파일을 읽을 수 없어요. PDF, 사진, 텍스트 파일로 올려 주세요.");
        }
        _ => panic!("expected a refusal"),
    }
}

#[test]
fn a_text_file_with_a_number_uploads_the_masked_text_under_the_same_name() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 30.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
    let original = "주민번호 900101-1234567".as_bytes();
    let next = upload.step(&mut app, &mut store, 1_797_916_800_000.0, storage(original));
    let (path, body) = api_bytes(next);
    let text = body_text(&body);
    assert_eq!(path, "code/attachments");
    assert!(text.contains("a.txt"));
    assert!(text.contains("주민번호 900101-1******"));
    assert!(!text.contains("1234567"));
}

const NOW: f64 = 1_797_916_800_000.0;

fn send_text(bytes: &[u8]) -> Next {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", bytes.len() as f64, "B".into());
    let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
    upload.step(&mut app, &mut store, NOW, storage(bytes))
}

fn sent(bytes: &[u8], expected: &[u8]) -> bool {
    api_bytes(send_text(bytes)).1.windows(expected.len()).any(|window| window == expected)
}

fn utf16(text: &str, little: bool) -> Vec<u8> {
    std::iter::once(0xFEFF)
        .chain(text.encode_utf16())
        .flat_map(|unit| if little { unit.to_le_bytes() } else { unit.to_be_bytes() })
        .collect()
}

const EUC_KR_WORDS: &[u8] = &[0xC8, 0xB8, 0xC0, 0xC7, 0xB7, 0xCF];

#[test]
fn a_utf8_korean_text_goes_as_it_is() {
    assert!(sent("회의록".as_bytes(), "회의록".as_bytes()));
}

#[test]
fn a_utf16_text_with_a_number_goes_as_masked_utf8() {
    for little in [true, false] {
        let (_, body) = api_bytes(send_text(&utf16("주민번호 900101-1234567", little)));
        let text = body_text(&body);
        assert!(text.contains("\r\n\r\n주민번호 900101-1******\r\n"), "{text}");
        assert!(!text.contains("1234567"));
    }
}

#[test]
fn a_utf16_text_without_a_number_keeps_its_bytes() {
    for little in [true, false] {
        let bytes = utf16("회의록", little);
        assert!(sent(&bytes, &bytes));
    }
}

#[test]
fn another_encoding_without_a_number_keeps_its_bytes() {
    assert!(sent(EUC_KR_WORDS, EUC_KR_WORDS));
}

#[test]
fn another_encoding_with_a_number_is_refused_without_a_request() {
    let bytes = [EUC_KR_WORDS, b" 900101-1234567"].concat();
    let Next::Done(Reply::Answer(Ok(value))) = send_text(&bytes) else {
        panic!("expected a refusal")
    };
    let shape = shapes::CodeUpload::from_value(&value).unwrap();
    assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
}

fn unmarked_utf16(text: &str, little: bool) -> Vec<u8> {
    utf16(text, little).split_off(2)
}

#[test]
fn an_unmarked_utf16_text_with_a_number_is_refused_without_a_request() {
    for little in [true, false] {
        let Next::Done(Reply::Answer(Ok(value))) = send_text(&unmarked_utf16("주민번호 900101-1234567", little)) else {
            panic!("little {little}: expected a refusal")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
    }
}

#[test]
fn an_unmarked_utf16_text_without_a_number_keeps_its_bytes() {
    for little in [true, false] {
        let bytes = unmarked_utf16("회의록 2026", little);
        assert!(sent(&bytes, &bytes));
    }
}

#[test]
fn a_readable_pdf_without_a_number_uploads_the_pdf() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let next = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 100, "picture": false, "text": "회의록"}],
        })),
    );
    assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
    let pdf = b"%PDF-1.4 made up";
    let next = upload.step(&mut app, &mut store, 0.0, storage(pdf));
    let (_, body) = api_bytes(next);
    assert!(body.windows(pdf.len()).any(|window| window == pdf));
}

#[test]
fn a_readable_pdf_with_a_picture_number_uploads_text_and_never_the_pdf() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
    let next = upload.step(
        &mut app,
        &mut store,
        1_797_916_800_000.0,
        native(json!({
            "ok": true,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 100, "picture": true, "text": "회의록"}],
        })),
    );
    assert!(matches!(next, Next::Need(Need::Native(_))));
    let next = upload.step(
        &mut app,
        &mut store,
        1_797_916_800_000.0,
        native(json!({
            "ok": true,
            "scan": false,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 100, "picture": true, "scanned": false, "blank": false, "text": "주민번호 900101-1234567"}],
        })),
    );
    let (_, body) = api_bytes(next);
    let text = body_text(&body);
    assert!(text.contains("a.txt"));
    assert!(text.contains("주민번호 900101-1******"));
    assert!(!text.contains("%PDF"));
    assert!(!text.contains("1234567"));
}

#[test]
fn a_readable_pdf_with_a_picture_without_a_number_stays_a_pdf() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let _ = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 100, "picture": true, "text": "회의록"}],
        })),
    );
    let next = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "scan": false,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 100, "picture": true, "scanned": false, "blank": false, "text": "회의록"}],
        })),
    );
    assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
}

#[test]
fn a_scan_without_a_number_still_uploads_text() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let _ = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}],
        })),
    );
    let next = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "scan": true,
            "pageCount": 1,
            "pages": [{"index": 0, "chars": 0, "picture": true, "scanned": true, "blank": false, "text": "지난주 회의에서 정한 일정과 담당자를 정리한 기록"}],
        })),
    );
    let (_, body) = api_bytes(next);
    let text = body_text(&body);
    assert!(text.contains("a.txt"));
    assert!(!text.contains("%PDF"));
}

#[test]
fn a_scan_with_fewer_than_20_readable_characters_is_refused_without_a_request() {
    for (count, uploads) in [(0, false), (19, false), (20, true)] {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        let _ = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}]})),
        );
        let text = format!(" \n{}", "가".repeat(count));
        let next = upload.step(
            &mut app,
            &mut store,
            0.0,
            native(json!({"ok": true, "scan": true, "pageCount": 1, "pages": [{"index": 0, "text": text}]})),
        );
        if uploads {
            assert_eq!(api_bytes(next).0, "code/attachments");
            continue;
        }
        let Next::Done(Reply::Answer(Ok(value))) = next else {
            panic!("{count} characters: expected a refusal")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
    }
}

#[test]
fn a_blank_page_between_text_pages_is_not_a_scan() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let _ = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "pageCount": 3,
            "pages": [
                {"index": 0, "chars": 100, "picture": false, "text": "가"},
                {"index": 1, "chars": 0, "picture": false, "text": ""},
                {"index": 2, "chars": 100, "picture": false, "text": "나"}
            ],
        })),
    );
    let next = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "scan": false,
            "pageCount": 3,
            "pages": [
                {"index": 0, "chars": 100, "picture": false, "scanned": false, "blank": false, "text": "가"},
                {"index": 1, "chars": 0, "picture": false, "scanned": false, "blank": true, "text": ""},
                {"index": 2, "chars": 100, "picture": false, "scanned": false, "blank": false, "text": "나"}
            ],
        })),
    );
    assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
}

#[test]
fn a_photo_with_a_number_uploads_only_the_covered_pixels() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
    let next = upload.step(
        &mut app,
        &mut store,
        1_797_916_800_000.0,
        native(json!({
            "ok": true,
            "pieces": [
                {"index": 0, "text": "주민등록번호 900101-1234567", "box": [0.1, 0.6, 0.4, 0.1]}
            ],
            "width": 100,
            "height": 100,
        })),
    );
    let Next::Need(Need::Native(request)) = next else {
        panic!("expected coverPhoto")
    };
    let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(call["op"], "coverPhoto");
    assert_eq!(call["cover"], json!([0]));
    let next = upload.step(
        &mut app,
        &mut store,
        1_797_916_800_000.0,
        native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png", "width": 100, "height": 100})),
    );
    assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
    let covered = b"COVERED PIXELS";
    let next = upload.step(&mut app, &mut store, 1_797_916_800_000.0, storage(covered));
    let (_, body) = api_bytes(next);
    assert!(body.windows(covered.len()).any(|window| window == covered));
}

#[test]
fn a_covered_photo_that_cannot_be_read_is_deleted_before_the_refusal() {
    for read in [Got::Storage(Err("gone".into())), storage(b"")] {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into());
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let _ = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "pieces": [{"index": 0, "text": "900101-1234567", "box": [0.1, 0.6, 0.4, 0.1]}]})),
        );
        let _ = upload.step(
            &mut app,
            &mut store,
            NOW,
            native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png"})),
        );
        let Next::Need(Need::Native(request)) = upload.step(&mut app, &mut store, NOW, read) else {
            panic!("expected deleteTemp")
        };
        let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(call, json!({"op": "deleteTemp", "path": "app:/tmp/picked/cover-1.png"}));
        let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, NOW, native(json!({"ok": true}))) else {
            panic!("expected the refusal")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!(
            (shape.ok, shape.error_title.as_str(), shape.error_body.as_str()),
            (false, "파일을 올리지 못했어요", "다시 시도해 주세요.")
        );
    }
}

fn read_photo(name: &str, frames: u64, text: &str) -> (Upload, Next) {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1", name, "image/gif", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
    let next = upload.step(
        &mut app,
        &mut store,
        NOW,
        native(json!({"ok": true, "frames": frames, "pieces": [{"index": 0, "text": text, "box": [0.1, 0.6, 0.4, 0.1]}]})),
    );
    (upload, next)
}

fn send_cover(upload: &mut Upload, kind: &str) -> String {
    let mut app = app();
    let mut store = store(&[]);
    let _ = upload.step(
        &mut app,
        &mut store,
        NOW,
        native(json!({"ok": true, "path": "app:/tmp/picked/cover-1", "type": kind})),
    );
    let (_, body) = api_bytes(upload.step(&mut app, &mut store, NOW, storage(b"FIRST FRAME")));
    body_text(&body)
}

#[test]
fn a_moving_picture_without_a_number_uploads_only_its_first_frame() {
    let (mut upload, next) = read_photo("photo.gif", 3, "회의록");
    let Next::Need(Need::Native(request)) = next else {
        panic!("expected coverPhoto")
    };
    let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!((&call["firstFrame"], &call["cover"]), (&json!(true), &serde_json::Value::Null));
    let body = send_cover(&mut upload, "png");
    assert!(body.contains("filename=\"photo.png\"") && body.contains("FIRST FRAME"));
}

#[test]
fn a_still_picture_without_a_number_uploads_the_original() {
    let (_, next) = read_photo("photo.gif", 1, "회의록");
    assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
}

#[test]
fn a_covered_picture_sent_as_png_gets_a_png_name() {
    for (name, kind, sent) in [
        ("photo.gif", "png", "photo.png"),
        ("photo.webp", "png", "photo.png"),
        ("photo.jpg", "jpeg", "photo.jpg"),
    ] {
        let (mut upload, _) = read_photo(name, 1, "900101-1234567");
        assert!(send_cover(&mut upload, kind).contains(&format!("filename=\"{sent}\"")), "{name}");
    }
}

#[test]
fn a_covered_photo_that_is_too_big_is_deleted_and_not_sent() {
    let mut app = app();
    let mut store = store(&[]);
    let (mut upload, _) = read_photo("photo.gif", 1, "900101-1234567");
    let _ = upload.step(
        &mut app,
        &mut store,
        NOW,
        native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png"})),
    );
    let big = vec![0; MAX_ATTACHMENT_BYTES as usize + 1];
    let Next::Need(Need::Native(request)) = upload.step(&mut app, &mut store, NOW, storage(&big)) else {
        panic!("expected deleteTemp")
    };
    let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(call, json!({"op": "deleteTemp", "path": "app:/tmp/picked/cover-1.png"}));
    let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, NOW, native(json!({"ok": true}))) else {
        panic!("expected the refusal")
    };
    let shape = shapes::CodeUpload::from_value(&value).unwrap();
    assert_eq!(
        (shape.ok, shape.error_title, shape.error_body),
        (false, app_text(&app, UPLOAD_TOO_BIG_TITLE, &[]), app_text(&app, UPLOAD_TOO_BIG_BODY, &[]))
    );
}

fn notice_of(upload: &mut Upload) -> String {
    let mut app = app();
    let mut store = store(&[]);
    let body = json!({ "data": { "id": "att-1", "name": "a", "mediaType": "text/plain", "kind": "text", "sizeBytes": 2, "createdAt": "now" } });
    let exact_runner::Outcome::Response(response) = reply(201, body) else {
        unreachable!()
    };
    let _ = upload.step(&mut app, &mut store, NOW, Got::Storage(Ok(json!(null))));
    let mut next = upload.step(&mut app, &mut store, NOW, Got::Api(Ok(response)));
    if matches!(next, Next::Need(Need::Native(_))) {
        next = upload.step(&mut app, &mut store, NOW, native(json!({"ok": true})));
    }
    if matches!(next, Next::Need(Need::Storage("fs.rm", _))) {
        next = upload.step(&mut app, &mut store, NOW, Got::Storage(Ok(json!(null))));
    }
    let Next::Done(Reply::Answer(Ok(value))) = next else {
        panic!("expected an upload reply")
    };
    shapes::CodeUpload::from_value(&value).unwrap().notice
}

fn scanned_pdf(text: &str) -> Upload {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
    let pages = json!({"ok": true, "scan": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true, "text": text}]});
    let _ = upload.step(&mut app, &mut store, NOW, native(pages.clone()));
    let _ = upload.step(&mut app, &mut store, NOW, native(pages));
    upload
}

#[test]
fn a_covered_photo_says_that_a_number_was_hidden() {
    let (mut upload, _) = read_photo("a.png", 1, "900101-1234567");
    send_cover(&mut upload, "png");
    assert_eq!(notice_of(&mut upload), "사진에서 주민등록번호를 가렸어요.");
}

#[test]
fn a_pdf_with_a_number_says_that_it_was_hidden() {
    let mut upload = scanned_pdf("주민번호 900101-1234567 확인 바랍니다 오늘 회의");
    assert_eq!(notice_of(&mut upload), "주민등록번호를 가리고 글자만 저장했어요.");
}

#[test]
fn a_text_file_with_a_number_says_that_it_was_hidden() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
    let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
    let _ = upload.step(&mut app, &mut store, NOW, storage("900101-1234567".as_bytes()));
    assert_eq!(notice_of(&mut upload), "주민등록번호를 가리고 글자만 저장했어요.");
}

#[test]
fn a_scan_without_a_number_says_nothing() {
    let mut upload = scanned_pdf("회의록 정리본입니다 다음 주 일정과 담당자를 확인해 주세요");
    assert_eq!(notice_of(&mut upload), "");
}

#[test]
fn a_first_frame_without_a_number_says_nothing() {
    let (mut upload, _) = read_photo("a.gif", 3, "회의록");
    send_cover(&mut upload, "png");
    assert_eq!(notice_of(&mut upload), "");
}

fn cancel(app: &mut App, id: &str) -> Next {
    CancelReading { id: id.into() }.step(app, &mut store(&[]), NOW, Got::Start)
}

fn ends_silently(next: Next) {
    let Next::Done(Reply::Answer(Ok(value))) = next else {
        panic!("expected the end without a request")
    };
    let shape = shapes::CodeUpload::from_value(&value).unwrap();
    assert_eq!((shape.ok, shape.error_title.as_str(), shape.error_body.as_str()), (false, "", ""));
}

#[test]
fn a_reading_cancelled_during_pdf_text_or_scan_sends_nothing() {
    let info = json!({"ok": true, "pageCount": 1, "pages": [{"index": 0, "chars": 0, "picture": true, "text": ""}]});
    for during_scan in [false, true] {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into()).reading("r1");
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        if during_scan {
            let _ = upload.step(&mut app, &mut store, NOW, native(info.clone()));
        }
        let Next::Need(Need::Native(request)) = cancel(&mut app, "r1") else {
            panic!("expected cancelScan")
        };
        let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(call, json!({"op": "cancelScan", "id": "r1"}));
        ends_silently(upload.step(&mut app, &mut store, NOW, native(json!({"ok": false, "error": "cancelled"}))));
        assert!(matches!(cancel(&mut app, "r1"), Next::Done(_)));
    }
}

#[test]
fn a_cancel_between_reading_and_sending_stops_the_upload() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into()).reading("r1");
    let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
    let _ = cancel(&mut app, "r1");
    ends_silently(upload.step(&mut app, &mut store, NOW, storage(b"hi")));
    assert!(!app.code().reading_cancelled("r1"));
}

#[test]
fn a_cancel_after_a_covered_photo_deletes_it_and_sends_nothing() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into()).reading("r1");
    let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
    let _ = upload.step(
        &mut app,
        &mut store,
        NOW,
        native(json!({"ok": true, "pieces": [{"index": 0, "text": "900101-1234567", "box": [0.1, 0.6, 0.4, 0.1]}]})),
    );
    let _ = cancel(&mut app, "r1");
    let Next::Need(Need::Native(request)) = upload.step(
        &mut app,
        &mut store,
        NOW,
        native(json!({"ok": true, "path": "app:/tmp/picked/cover-1.png", "type": "png"})),
    ) else {
        panic!("expected deleteTemp")
    };
    let call: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(call, json!({"op": "deleteTemp", "path": "app:/tmp/picked/cover-1.png"}));
    ends_silently(upload.step(&mut app, &mut store, NOW, native(json!({"ok": true}))));
}

#[test]
fn a_photo_without_a_number_uploads_the_original() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let next = upload.step(
        &mut app,
        &mut store,
        0.0,
        native(json!({
            "ok": true,
            "pieces": [{"index": 0, "text": "회의록", "box": [0.1, 0.6, 0.4, 0.1]}],
            "width": 100,
            "height": 100,
        })),
    );
    assert!(matches!(next, Next::Need(Need::Storage("fs.readFile", _))));
    let original = b"ORIGINAL PIXELS";
    let next = upload.step(&mut app, &mut store, 0.0, storage(original));
    let (_, body) = api_bytes(next);
    assert!(body.windows(original.len()).any(|window| window == original));
}

fn read_pdf(info: serde_json::Value) -> (Upload, App, Next) {
    let (mut app, mut store) = (app(), store(&[]));
    let mut upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
    let next = upload.step(&mut app, &mut store, 1_797_916_800_000.0, native(info));
    (upload, app, next)
}

fn pages(count: usize, text: &str) -> serde_json::Value {
    let page = json!({"chars": 100, "picture": false, "text": text});
    json!({"ok": true, "pageCount": count, "pages": vec![page; count]})
}

#[test]
fn a_number_in_a_pdf_without_pictures_sends_the_masked_text() {
    let (_, _, next) = read_pdf(pages(1, "번호 900101-1234567"));
    let text = body_text(&api_bytes(next).1);
    assert!(text.contains("번호 900101-1******") && !text.contains("1234567"));
}

#[test]
fn a_number_in_the_properties_sends_the_text_with_it_hidden() {
    let mut info = pages(1, "본문");
    info["properties"] = json!("이력서 900101-1234567");
    let (_, _, next) = read_pdf(info);
    let text = body_text(&api_bytes(next).1);
    assert!(text.contains("이력서 900101-1******"));
}

#[test]
fn a_pdf_with_attached_files_goes_as_text_alone() {
    let mut info = pages(1, "본문");
    info["attachments"] = json!(true);
    let (_, _, next) = read_pdf(info);
    assert!(body_text(&api_bytes(next).1).contains("a.txt"));
}

#[test]
fn a_hundred_and_one_picture_pages_are_refused_and_thirty_are_read() {
    let with = |count: usize| {
        let page = json!({"chars": 100, "picture": true, "text": "글"});
        read_pdf(json!({"ok": true, "pageCount": count, "pages": vec![page; count]})).2
    };
    assert!(matches!(with(30), Next::Need(Need::Native(_))));
    match with(101) {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert_eq!(shape.error_body, "그림이 있는 쪽은 100쪽까지 읽을 수 있어요. 이 파일에는 101쪽이 있어요.");
        }
        _ => panic!("expected a refusal"),
    }
}

#[test]
fn a_file_of_another_type_that_holds_text_is_masked_and_a_binary_one_goes_as_it_is() {
    let send = |bytes: &[u8]| {
        let (mut app, mut store) = (app(), store(&[]));
        let mut upload = Upload::new("app:/tmp/picked/1.py", "a.py", "application/octet-stream", bytes.len() as f64, "B".into());
        let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
        api_bytes(upload.step(&mut app, &mut store, 1_797_916_800_000.0, storage(bytes))).1
    };
    assert!(body_text(&send("n = '900101-1234567'".as_bytes())).contains("900101-1******"));
    let binary = b"PK\x03\x04\x00 900101-1234567";
    assert!(send(binary).windows(binary.len()).any(|window| window == binary));
}

#[test]
fn a_file_of_another_type_in_another_encoding_with_a_number_is_refused() {
    let (mut app, mut store) = (app(), store(&[]));
    let bytes = b"\xc1\xd6\xb9\xce,900101-1234567\n";
    let mut upload = Upload::new("app:/tmp/picked/1.csv", "a.csv", "application/octet-stream", bytes.len() as f64, "B".into());
    let _ = upload.step(&mut app, &mut store, 1_797_916_800_000.0, Got::Start);
    match upload.step(&mut app, &mut store, 1_797_916_800_000.0, storage(bytes)) {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert_eq!((shape.ok, shape.error_title.as_str()), (false, "글자를 읽을 수 없는 파일이에요"));
        }
        _ => panic!("expected a refusal"),
    }
}

#[test]
fn code_shows_the_servers_sentence_for_a_reason_and_its_own_words_without_one() {
    let body = |details: serde_json::Value| {
        let failure = crate::shared::api::errors::ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Unknown,
            status: 422,
            code: "UNREADABLE_SOURCE".into(),
            message: "글자가 너무 많아요.".into(),
            user_message: None,
            details: details.as_object().cloned(),
        };
        match Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 3.0, "B".into()).failure(&app(), &failure) {
            Next::Done(Reply::Answer(Ok(value))) => shapes::CodeUpload::from_value(&value).unwrap().error_body,
            _ => panic!("expected a refusal"),
        }
    };
    assert_eq!(body(json!({ "reason": "TOO_LONG" })), "글자가 너무 많아요.");
    assert_eq!(body(json!({})), "글자를 선택할 수 있는 PDF나 텍스트 파일로 올려 주세요.");
}

#[test]
fn a_text_file_with_one_kind_of_number_names_it_and_with_two_does_not() {
    for (text, expected) in [
        ("여권번호 M12345678", "여권번호를 가리고 글자만 저장했어요."),
        (
            "여권번호 M12345678 주민번호 900101-1234567",
            "주민등록번호 같은 민감한 번호를 가리고 글자만 저장했어요.",
        ),
    ] {
        let mut app = app();
        let mut store = store(&[]);
        let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
        let _ = upload.step(&mut app, &mut store, NOW, Got::Start);
        let _ = upload.step(&mut app, &mut store, NOW, storage(text.as_bytes()));
        assert_eq!(notice_of(&mut upload), expected, "{text}");
    }
}
