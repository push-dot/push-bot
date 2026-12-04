mod constants;
mod path;
#[cfg(test)]
mod tests;

use exact_runner::{Store, Value};
use serde_json::json;
use unicode_normalization::UnicodeNormalization;

use constants::{FILE_NAME_HEADER, PDF_FORMAT, PHOTO_ON};
pub use path::api_path_of;

use crate::app::App;
use crate::auth::constants::SHARE_DIR;
use crate::domain::errors::ApiFailure;
use crate::features::files::{
    file_name_of, mime_of, pdf_name, refusal_of, share_error_of, upload_failure_of, upload_name, Picked, ShareKind, UploadPurpose, SOURCE_UPLOAD_KIND,
};
use crate::domain::text::encode_uri_component;
use crate::infra::constants::CONTENT_TYPE_HEADER;
use crate::infra::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::infra::http::{Method, Options};
use crate::shapes::{self, ContractValue};

#[derive(Debug, Default)]
pub struct Shared {
    last: Option<String>,
    count: u64,
}

fn base36(mut n: u64) -> String {
    let mut digits = vec![];
    loop {
        digits.push(std::char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

impl Shared {
    pub fn next_id(&mut self, now: f64) -> String {
        let id = format!("{}{}", base36(now.max(0.0) as u64), base36(self.count));
        self.count += 1;
        id
    }
}

fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

fn storage(op: &'static str, path: &str) -> Next {
    Next::Need(Need::Storage(op, json!({ "path": path })))
}

fn share_kind(kind: &str) -> Option<ShareKind> {
    Some(match kind {
        "artifact" => ShareKind::Artifact,
        "source" => ShareKind::Source,
        "profile" => ShareKind::Profile,
        "document" => ShareKind::Document,
        _ => return None,
    })
}

struct Download {
    path: String,
    query: Vec<(String, String)>,
    name: String,
    target: String,
}

enum SaveStep {
    Start,
    Head,
    DropFile(Download),
    DropFolder(Download),
    Root(Download),
    Folder(Download),
    Get(Download),
}

pub struct Save {
    kind: String,
    reference: String,
    name: String,
    photo: bool,
    step: SaveStep,
}

impl Save {
    pub fn new(kind: &str, reference: &str, name: &str, photo: bool) -> Save {
        Save {
            kind: kind.into(),
            reference: reference.into(),
            name: name.into(),
            photo,
            step: SaveStep::Start,
        }
    }

    fn failed(&self, code: &str) -> Next {
        let notice = share_error_of(share_kind(&self.kind).unwrap_or(ShareKind::Source), code);
        answer(shapes::SavedFile {
            ok: false,
            path: String::new(),
            name: self.name.clone(),
            error_title: notice.title,
            error_body: notice.body,
        })
    }

    fn download(&mut self, app: &mut App, now: f64, path: String, query: Vec<(String, String)>, name: String) -> Next {
        let mut d = Download {
            path,
            query,
            name: file_name_of(&name),
            target: String::new(),
        };
        let files = &mut app.library().files;
        if let Some(last) = files.last.clone() {
            d.target = last.clone();
            self.step = SaveStep::DropFile(d);
            return storage("fs.rm", &last);
        }
        self.root(app, now, d)
    }

    fn root(&mut self, app: &mut App, now: f64, mut d: Download) -> Next {
        d.target = format!("{SHARE_DIR}/{}", app.library().files.next_id(now));
        self.step = SaveStep::Root(d);
        storage("fs.mkdir", SHARE_DIR)
    }
}

impl Flow for Save {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, SaveStep::Start) {
            SaveStep::Start => match share_kind(&self.kind) {
                None => self.failed(""),
                Some(ShareKind::Artifact) => match api_path_of(&self.reference, &app.auth.base) {
                    Some((path, query)) => self.download(app, now, path, query, self.name.clone()),
                    None => self.failed(""),
                },
                Some(ShareKind::Source) => self.download(
                    app,
                    now,
                    format!("sources/{}/content", encode_uri_component(&self.reference)),
                    vec![],
                    self.name.clone(),
                ),
                Some(ShareKind::Profile) => {
                    let query = if self.photo {
                        vec![("photo".to_string(), PHOTO_ON.to_string())]
                    } else {
                        vec![]
                    };
                    self.download(app, now, "me/profile/pdf".into(), query, pdf_name(&self.name))
                }
                Some(ShareKind::Document) => {
                    self.step = SaveStep::Head;
                    crate::infra::flow::api(Method::Get, format!("documents/{}", encode_uri_component(&self.reference)), None)
                }
            },
            SaveStep::Head => match data_of(got) {
                Err(f) => self.failed(&f.code),
                Ok(doc) => {
                    let doc = doc.unwrap_or_default();
                    let id = |key: &str| doc.get(key).filter(|v| !v.is_null());
                    let version = id("finalizedVersionId")
                        .or_else(|| id("latestVersionId"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    if version.is_empty() {
                        return self.failed("");
                    }
                    let path = format!(
                        "documents/{}/versions/{}/export",
                        encode_uri_component(&self.reference),
                        encode_uri_component(version)
                    );
                    let title = doc.get("title").and_then(|t| t.as_str()).unwrap_or_default();
                    let name = pdf_name(if self.name.is_empty() { title } else { &self.name });
                    self.download(app, now, path, vec![("format".into(), PDF_FORMAT.into())], name)
                }
            },
            SaveStep::DropFile(d) => {
                let folder = d.target.rsplit_once('/').map(|(f, _)| f.to_string()).unwrap_or_default();
                self.step = SaveStep::DropFolder(d);
                storage("fs.rm", &folder)
            }
            SaveStep::DropFolder(d) => self.root(app, now, d),
            SaveStep::Root(d) => {
                let folder = d.target.clone();
                self.step = SaveStep::Folder(d);
                storage("fs.mkdir", &folder)
            }
            SaveStep::Folder(mut d) => match got {
                Got::Storage(Err(_)) => self.failed(""),
                _ => {
                    d.target = format!("{}/{}", d.target, d.name);
                    let options = Options {
                        query: std::mem::take(&mut d.query),
                        body_to: Some(d.target.clone()),
                        ..Options::default()
                    };
                    let path = d.path.clone();
                    self.step = SaveStep::Get(d);
                    Next::Need(Need::Api(Method::Get, path, options))
                }
            },
            SaveStep::Get(d) => match got {
                Got::Api(Err(f)) => self.failed(&f.code),
                _ => {
                    app.library().files.last = Some(d.target.clone());
                    answer(shapes::SavedFile {
                        ok: true,
                        path: d.target,
                        name: d.name,
                        error_title: String::new(),
                        error_body: String::new(),
                    })
                }
            },
        }
    }
}

pub fn upload_need(picked: &Picked) -> Need {
    let name = upload_name(&picked.name.nfc().collect::<String>());
    Need::Api(
        Method::Post,
        "sources".into(),
        Options {
            query: vec![("kind".into(), SOURCE_UPLOAD_KIND.into())],
            headers: vec![
                (CONTENT_TYPE_HEADER.into(), mime_of(picked)),
                (FILE_NAME_HEADER.into(), encode_uri_component(&name)),
            ],
            body_from: Some(picked.path.clone()),
            ..Options::default()
        },
    )
}

pub struct Upload {
    purpose: UploadPurpose,
    picked: Picked,
}

impl Upload {
    pub fn new(purpose: &str, picked: Picked) -> Upload {
        Upload {
            purpose: if purpose == "chat" { UploadPurpose::Chat } else { UploadPurpose::Material },
            picked,
        }
    }

    fn reply(&self, ok: bool, id: &str, title: String, body: String) -> Next {
        answer(shapes::Uploaded {
            ok,
            id: id.into(),
            name: self.picked.name.clone(),
            error_title: title,
            error_body: body,
        })
    }

    fn failed(&self, f: &ApiFailure) -> Next {
        let reason = f.details.as_ref().and_then(|d| d.get("reason")).and_then(|r| r.as_str());
        let notice = upload_failure_of(f.status, self.purpose, reason);
        self.reply(false, "", notice.title, notice.body)
    }
}

impl Flow for Upload {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            if let Some(refusal) = refusal_of(&self.picked, self.purpose) {
                return self.reply(false, "", refusal.title, refusal.body);
            }
            return Next::Need(upload_need(&self.picked));
        }
        match data_of(got) {
            Ok(made) => {
                let id = made.as_ref().and_then(|m| m.get("id")).and_then(|i| i.as_str()).unwrap_or_default().to_string();
                self.reply(true, &id, String::new(), String::new())
            }
            Err(f) => self.failed(&f),
        }
    }
}

fn text(args: &[Value], i: usize) -> String {
    args.get(i).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub const SOURCES: [&str; 2] = ["saveFile", "uploadFile"];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    Some(match source {
        "saveFile" => Box::new(Save::new(
            &text(args, 0),
            &text(args, 1),
            &text(args, 2),
            args.get(3).and_then(Value::as_bool).unwrap_or_default(),
        )),
        "uploadFile" => Box::new(Upload::new(
            &text(args, 0),
            Picked {
                path: text(args, 1),
                name: text(args, 2),
                mime_type: text(args, 3),
                size: args.get(4).and_then(Value::as_number).unwrap_or_default(),
            },
        )),
        _ => return None,
    })
}
