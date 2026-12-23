use exact_runner::Store;
use serde_json::json;

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::code::api::{upload_need, MAX_ATTACHMENT_BYTES};
use crate::features::code::constants::{
    UNREADABLE_SOURCE, UPLOAD_EMPTY_BODY, UPLOAD_EMPTY_TITLE, UPLOAD_FAILED_BODY, UPLOAD_FAILED_TITLE, UPLOAD_QUOTA_BODY, UPLOAD_QUOTA_TITLE,
    UPLOAD_TOO_BIG_BODY, UPLOAD_TOO_BIG_TITLE, UPLOAD_UNREADABLE_BODY, UPLOAD_UNREADABLE_TITLE, UPLOAD_UNSUPPORTED_BODY, UPLOAD_UNSUPPORTED_TITLE,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Start,
    Reading,
    Posting,
}

pub struct Upload {
    path: String,
    name: String,
    mime: String,
    size: f64,
    boundary: String,
    at: Step,
}

impl Upload {
    pub fn new(path: &str, name: &str, mime: &str, size: f64, boundary: String) -> Upload {
        Upload {
            path: path.into(),
            name: name.into(),
            mime: mime.into(),
            size,
            boundary,
            at: Step::Start,
        }
    }

    fn reply(&self, ok: bool, id: String, name: String, kind: String, size: f64, title: String, body: String) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::CodeUpload {
            ok,
            path: self.path.clone(),
            id,
            name,
            kind,
            size,
            error_title: title,
            error_body: body,
        }
        .to_value())))
    }

    fn fail(&self, title: &str, body: &str) -> Next {
        self.reply(false, String::new(), self.name.clone(), String::new(), self.size, title.into(), body.into())
    }

    fn fail_key(&self, app: &App, title_key: &str, body_key: &str) -> Next {
        self.fail(&app_text(app, title_key, &[]), &app_text(app, body_key, &[]))
    }

    fn failure(&self, app: &App, failure: &ApiFailure) -> Next {
        let reason = failure.details.as_ref().and_then(|d| d.get("reason")).and_then(serde_json::Value::as_str);
        let (title, body) = match failure.status {
            415 => (UPLOAD_UNSUPPORTED_TITLE, UPLOAD_UNSUPPORTED_BODY),
            413 if reason == Some("UPLOAD_QUOTA") => (UPLOAD_QUOTA_TITLE, UPLOAD_QUOTA_BODY),
            413 => (UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY),
            422 if failure.code == UNREADABLE_SOURCE => (UPLOAD_UNREADABLE_TITLE, UPLOAD_UNREADABLE_BODY),
            400 => (UPLOAD_EMPTY_TITLE, UPLOAD_EMPTY_BODY),
            _ => (UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
        };
        self.fail_key(app, title, body)
    }
}

impl Flow for Upload {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                if self.size > MAX_ATTACHMENT_BYTES {
                    return self.fail_key(app, UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY);
                }
                self.at = Step::Reading;
                Next::Need(Need::Storage("fs.readFile", json!({ "path": self.path })))
            }
            (Step::Reading, Got::Storage(Ok(value))) => {
                let bytes = value
                    .get("base64")
                    .and_then(serde_json::Value::as_str)
                    .and_then(exact_runner::agent::unbase64)
                    .unwrap_or_default();
                if bytes.is_empty() {
                    return self.fail_key(app, UPLOAD_EMPTY_TITLE, UPLOAD_EMPTY_BODY);
                }
                if bytes.len() as f64 > MAX_ATTACHMENT_BYTES {
                    return self.fail_key(app, UPLOAD_TOO_BIG_TITLE, UPLOAD_TOO_BIG_BODY);
                }
                self.at = Step::Posting;
                Next::Need(upload_need(&self.boundary, &self.name, &self.mime, &bytes))
            }
            (Step::Reading, Got::Storage(Err(_))) => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
            (Step::Posting, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => {
                    let id = body.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
                    if id.is_empty() {
                        return self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY);
                    }
                    let name = body.get("name").and_then(serde_json::Value::as_str).unwrap_or(self.name.as_str()).to_string();
                    let kind = body.get("kind").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
                    let size = body.get("sizeBytes").and_then(serde_json::Value::as_f64).unwrap_or(self.size);
                    self.reply(true, id, name, kind, size, String::new(), String::new())
                }
                Ok(None) => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
                Err(failure) => self.failure(app, &failure),
            },
            _ => self.fail_key(app, UPLOAD_FAILED_TITLE, UPLOAD_FAILED_BODY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::testing::{reply, store};

    fn app() -> App {
        App::new(
            "https://api.test/api/v1",
            |_| "key".to_string(),
            crate::shared::infra::expo::Expo {
                project_id: "p".into(),
                development: true,
            },
        )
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
}
