use super::*;
use crate::shared::testing::{reply, store};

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

fn delete_of(next: Next) -> serde_json::Value {
    match next {
        Next::Need(Need::Native(request)) => serde_json::from_slice(&request.body).unwrap(),
        _ => panic!("expected deleteTemp"),
    }
}

#[test]
fn the_picked_copy_goes_after_the_upload_ends_and_the_reply_is_kept() {
    let mut app = app();
    let mut store = store(&[]);
    let path = "app:/tmp/picked/1.txt";
    let results = [Got::Storage(Ok(json!({ "base64": "" }))), Got::Storage(Err("gone".into()))];
    for result in results {
        let mut upload = DropPicked::after(Upload::new(path, "a.txt", "text/plain", 2.0, "B".into()));
        let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
        assert_eq!(
            delete_of(upload.step(&mut app, &mut store, 0.0, result)),
            json!({ "op": "deleteTemp", "path": path })
        );
        let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, 0.0, Got::Start) else {
            panic!("expected the upload reply")
        };
        assert!(!shapes::CodeUpload::from_value(&value).unwrap().ok);
    }
}

#[test]
fn only_a_picked_copy_is_dropped() {
    let mut app = app();
    let mut store = store(&[]);
    let picked = "app:/tmp/picked/2.heic";
    let call = delete_of(DropPicked::only(picked).step(&mut app, &mut store, 0.0, Got::Start));
    assert_eq!(call, json!({ "op": "deleteTemp", "path": picked }));
    assert!(matches!(
        DropPicked::only(picked).step(&mut app, &mut store, 0.0, Got::Storage(Err("x".into()))),
        Next::Done(_)
    ));
    let other = DropPicked::only("app:/data/drafts/a").step(&mut app, &mut store, 0.0, Got::Start);
    assert!(matches!(other, Next::Done(_)));
}

#[test]
fn a_file_over_10_mib_is_refused_before_it_is_read() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", MAX_ATTACHMENT_BYTES + 1.0, "B".into());
    let next = upload.step(&mut app, &mut store, 0.0, Got::Start);
    match next {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert!(!shape.ok);
            assert_eq!(shape.error_title, "10MB까지 올릴 수 있어요");
        }
        _ => panic!("expected a refusal"),
    }
}

#[test]
fn empty_bytes_are_refused_before_the_post() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 0.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let next = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!({ "base64": "" }))));
    match next {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert!(!shape.ok);
            assert_eq!(shape.error_title, "파일을 올리지 못했어요");
        }
        _ => panic!("expected a refusal"),
    }
}

#[test]
fn a_file_that_cannot_be_read_asks_to_try_again() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let Next::Done(Reply::Answer(Ok(value))) = upload.step(&mut app, &mut store, 0.0, Got::Storage(Err("gone".into()))) else {
        panic!("expected an upload reply");
    };
    let shape = shapes::CodeUpload::from_value(&value).unwrap();
    assert_eq!((shape.ok, shape.error_body.as_str()), (false, "다시 시도해 주세요."));
}

#[test]
fn a_read_file_is_posted_as_one_multipart_file_part() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let next = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!({ "base64": "aGk" }))));
    assert!(matches!(next, Next::Need(_)), "expected an upload request");
}

#[test]
fn the_upload_reply_keeps_the_server_id_name_kind_and_size() {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Start);
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!({ "base64": "aGk" }))));
    let _ = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!(null))));
    let body = json!({ "data": { "id": "att-1", "name": "a.txt", "mediaType": "text/plain", "kind": "text", "sizeBytes": 2, "createdAt": "now" } });
    let next = upload.step(
        &mut app,
        &mut store,
        0.0,
        Got::Api(Ok(match reply(201, body) {
            exact_runner::Outcome::Response(response) => response,
            _ => unreachable!(),
        })),
    );
    assert!(matches!(next, Next::Need(Need::Storage("fs.rm", _))));
    let next = upload.step(&mut app, &mut store, 0.0, Got::Storage(Ok(json!(null))));
    match next {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert!(shape.ok);
            assert_eq!(
                (shape.id.as_str(), shape.name.as_str(), shape.kind.as_str(), shape.size),
                ("att-1", "a.txt", "text", 2.0)
            );
        }
        _ => panic!("expected an upload reply"),
    }
}

#[test]
fn an_unreadable_source_uses_the_code_text() {
    let failure = ApiFailure {
        kind: crate::shared::api::errors::ErrorKind::Invalid,
        status: 422,
        code: "UNREADABLE_SOURCE".into(),
        message: "no text".into(),
        user_message: None,
        details: json!({ "field": "file", "textQuality": "UNREADABLE" }).as_object().cloned(),
    };
    let upload = Upload::new("app:/tmp/picked/1.pdf", "a.pdf", "application/pdf", 2.0, "B".into());
    match upload.failure(&app(), &failure) {
        Next::Done(Reply::Answer(Ok(value))) => {
            let shape = shapes::CodeUpload::from_value(&value).unwrap();
            assert!(!shape.ok);
            assert_eq!(shape.error_title, "글자를 읽을 수 없는 파일이에요");
            assert_eq!(shape.error_body, "글자를 선택할 수 있는 PDF나 텍스트 파일로 올려 주세요.");
        }
        _ => panic!("expected a failure"),
    }
}

#[test]
fn upload_errors_map_to_their_korean_text() {
    let failure = |status, reason: Option<&str>| ApiFailure {
        kind: crate::shared::api::errors::ErrorKind::Invalid,
        status,
        code: "ERR".into(),
        message: String::new(),
        user_message: None,
        details: reason.map(|r| json!({ "reason": r }).as_object().cloned().unwrap()),
    };
    let upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "text/plain", 2.0, "B".into());
    let app = app();
    let title = |f: &ApiFailure| match upload.failure(&app, f) {
        Next::Done(Reply::Answer(Ok(value))) => shapes::CodeUpload::from_value(&value).unwrap().error_title,
        _ => panic!("expected a failure"),
    };
    assert_eq!(title(&failure(415, None)), "올릴 수 없는 파일이에요");
    assert_eq!(title(&failure(413, None)), "10MB까지 올릴 수 있어요");
    assert_eq!(title(&failure(413, Some("UPLOAD_QUOTA"))), "파일을 더 올릴 수 없어요");
    assert_eq!(title(&failure(400, None)), "파일을 올리지 못했어요");
    assert_eq!(title(&failure(500, None)), "파일을 올리지 못했어요");
}

#[test]
fn a_refused_picture_shows_the_sentence_the_server_sent() {
    for code in ["PICTURE_HOLDS_NUMBER", "PICTURE_NOT_READABLE", "PICTURE_UPLOADS_OFF"] {
        let failure = ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Invalid,
            status: 422,
            code: code.into(),
            message: "사진에 있는 글자를 확인하지 못했어요.".into(),
            user_message: None,
            details: json!({ "field": "file" }).as_object().cloned(),
        };
        let upload = Upload::new("app:/tmp/picked/1.png", "a.png", "image/png", 2.0, "B".into());
        let Next::Done(Reply::Answer(Ok(value))) = upload.failure(&app(), &failure) else {
            panic!("expected a failure")
        };
        let shape = shapes::CodeUpload::from_value(&value).unwrap();
        assert_eq!(
            (shape.ok, shape.error_body.as_str()),
            (false, "사진에 있는 글자를 확인하지 못했어요."),
            "{code}"
        );
    }
}

fn posted(phone_notice: &str) -> String {
    let mut app = app();
    let mut store = store(&[]);
    let mut upload = Upload::new("app:/tmp/picked/1.txt", "a.txt", "image/jpeg", 2.0, "B".into());
    upload.at = Step::Posting;
    upload.notice = phone_notice.into();
    let body = json!({ "data": { "id": "att-1", "name": "a.png", "kind": "image", "sizeBytes": 2,
        "originalRemovedReason": "SENSITIVE_NUMBER", "maskedKinds": ["CARD"] } });
    let exact_runner::Outcome::Response(response) = reply(201, body) else {
        unreachable!()
    };
    let next = upload.step(&mut app, &mut store, 0.0, Got::Api(Ok(response)));
    let Next::Done(Reply::Answer(Ok(value))) = next else {
        panic!("expected an upload reply")
    };
    shapes::CodeUpload::from_value(&value).unwrap().notice
}

#[test]
fn a_picture_the_server_painted_is_announced_once() {
    assert_eq!(posted(""), "사진에서 카드 번호를 가렸어요.");
    assert_eq!(posted("이미 알렸어요."), "이미 알렸어요.");
}
