use std::cell::{Cell, RefCell};
use std::rc::Rc;

use exact_runner::{Request, Value};
use serde_json::json;

use super::Upload;
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::runtime::Start;
use crate::app::world::{no_store, signed_in, World};
use crate::features::code::api::{multipart_file, MAX_ATTACHMENT_BYTES};
use crate::shapes::{CodeUpload, ContractValue};
use crate::shared::testing::{header, reply, store};

const PICKED: &str = "app:/tmp/picked/1.bin";
const MIB: usize = 1024 * 1024;

#[derive(Default)]
struct Posted {
    path: String,
    boundary: String,
    inline: usize,
}

struct Phone {
    world: World,
    posted: Rc<RefCell<Vec<Posted>>>,
    status: Rc<Cell<u16>>,
}

fn file(len: usize) -> Vec<u8> {
    (0..len).map(|at| (at % 251) as u8).collect()
}

fn phone() -> Phone {
    let posted: Rc<RefCell<Vec<Posted>>> = Rc::default();
    let status: Rc<Cell<u16>> = Rc::default();
    let (seen, answer) = (posted.clone(), status.clone());
    let mut world = World::new(&signed_in(), move |request: &Request| {
        if !request.url.ends_with("/code/attachments") {
            return Some(reply(200, json!({ "data": {} })));
        }
        if answer.get() == 0 {
            seen.borrow_mut().push(Posted {
                path: request.body_from.clone().unwrap_or_default(),
                boundary: header(request, "Content-Type")
                    .and_then(|t| t.split("boundary=").nth(1))
                    .unwrap_or_default()
                    .to_string(),
                inline: request.body.len(),
            });
            return None;
        }
        Some(reply(
            answer.get(),
            json!({ "data": { "id": "att-1", "name": "1.bin", "kind": "file", "sizeBytes": 1 } }),
        ))
    });
    world.native = Box::new(no_store);
    Phone { world, posted, status }
}

impl Phone {
    fn upload(&mut self, bytes: &[u8]) -> u64 {
        self.world.stored.insert(PICKED.into(), bytes.to_vec());
        let args = [
            Value::str(PICKED),
            Value::str("1.bin"),
            Value::str("application/zip"),
            Value::Number(bytes.len() as f64),
            Value::str(""),
        ];
        let Some(Ok(Start::Flow(flow))) = crate::features::code::start(&mut self.world.app, &mut self.world.store, "codeUpload", &args) else {
            panic!("codeUpload is a flow");
        };
        let id = self.world.spawn_boxed(flow);
        self.world.settle();
        id
    }

    fn answered(&mut self, id: u64) -> CodeUpload {
        let Some(Reply::Answer(Ok(value))) = self.world.done.remove(&id) else {
            panic!("an upload answer: {:?}", self.world.paths());
        };
        CodeUpload::from_value(&value).expect("an upload answer")
    }

    fn written(&self) -> usize {
        self.world.stored.keys().filter(|path| path.ends_with(".multipart")).count()
    }
}

fn goes_out_from_a_file(len: usize) {
    let mut phone = phone();
    let bytes = file(len);
    let id = phone.upload(&bytes);
    let posted = phone.posted.borrow();
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].inline, 0);
    assert!(posted[0].path.starts_with("app:/tmp/picked/upload-"), "{}", posted[0].path);
    assert!(phone.world.stored.get(&posted[0].path) == Some(&multipart_file(&posted[0].boundary, "1.bin", "application/zip", &bytes)));
    drop(posted);
    phone.status.set(201);
    phone.world.settle();
    assert!(phone.answered(id).ok);
    assert_eq!(phone.written(), 0);
}

#[test]
fn a_small_file_goes_out_from_a_file_with_the_same_bytes() {
    goes_out_from_a_file(3);
}

#[test]
fn a_6_mib_file_goes_out_from_a_file_with_the_same_bytes() {
    goes_out_from_a_file(6 * MIB);
}

#[test]
fn a_10_mib_file_goes_out_from_a_file_with_the_same_bytes() {
    goes_out_from_a_file(MAX_ATTACHMENT_BYTES as usize);
}

#[test]
fn a_file_over_10_mib_is_refused_and_nothing_is_written() {
    let mut phone = phone();
    let id = phone.upload(&file(MAX_ATTACHMENT_BYTES as usize + 1));
    assert_eq!(phone.answered(id).error_title, "10MB까지 올릴 수 있어요");
    assert_eq!((phone.written(), phone.posted.borrow().len()), (0, 0));
}

#[test]
fn a_refused_upload_removes_its_file() {
    let mut phone = phone();
    let id = phone.upload(&file(3));
    phone.status.set(500);
    phone.world.settle();
    assert!(!phone.answered(id).ok);
    assert_eq!(phone.written(), 0);
}

#[test]
fn an_upload_answered_after_sign_out_removes_its_file_and_says_nothing() {
    let mut phone = phone();
    let id = phone.upload(&file(3));
    let Some(Ok(Start::Flow(flow))) = crate::features::auth::start(&mut phone.world.app, &mut phone.world.store, "signOut", &[]) else {
        panic!("signOut is a flow");
    };
    phone.world.spawn_boxed(flow);
    phone.world.settle();
    phone.status.set(201);
    phone.world.settle();
    let shown = phone.answered(id);
    assert!(!shown.ok && shown.id.is_empty() && shown.error_title.is_empty());
    assert_eq!(phone.written(), 0);
}

#[test]
fn a_web_build_sends_the_bytes_themselves_and_writes_nothing() {
    let mut phone = phone();
    phone.world.app.web = true;
    let id = phone.upload(&file(3));
    assert_eq!((phone.posted.borrow()[0].path.as_str(), phone.written()), ("", 0));
    assert!(phone.posted.borrow()[0].inline > 3);
    phone.status.set(201);
    phone.world.settle();
    assert!(phone.answered(id).ok);
}

fn until_the_first_write(upload: &mut Upload, app: &mut crate::app::App, secrets: &mut exact_runner::Store) {
    let _ = upload.step(app, secrets, 0.0, Got::Start);
    let next = upload.step(app, secrets, 0.0, Got::Storage(Ok(json!({ "base64": "aGk" }))));
    assert!(matches!(next, Next::Need(Need::Storage("fs.writeFile", _))), "the body is written first");
}

fn removes_the_body(next: Next) -> bool {
    matches!(next, Next::Need(Need::Storage("fs.rm", args)) if args["path"].as_str().is_some_and(|p| p.ends_with(".multipart")))
}

#[test]
fn cancelling_while_the_body_is_written_removes_it_and_sends_nothing() {
    let mut phone = phone();
    let mut secrets = store(&[]);
    let mut upload = Upload::new(PICKED, "1.bin", "application/zip", 2.0, "B".into()).reading("r1");
    until_the_first_write(&mut upload, &mut phone.world.app, &mut secrets);
    phone.world.app.code().cancel_reading("r1");
    assert!(removes_the_body(upload.step(
        &mut phone.world.app,
        &mut secrets,
        0.0,
        Got::Storage(Ok(json!(null)))
    )));
}

#[test]
fn a_body_written_across_another_sign_in_is_not_sent() {
    let mut phone = phone();
    let mut upload = Upload::new(PICKED, "1.bin", "application/zip", 2.0, "B".into());
    until_the_first_write(&mut upload, &mut phone.world.app, &mut phone.world.store);
    phone.world.app.auth.sessions.clear(&mut phone.world.store).unwrap();
    assert!(removes_the_body(upload.step(
        &mut phone.world.app,
        &mut phone.world.store,
        0.0,
        Got::Storage(Ok(json!(null)))
    )));
}

#[test]
fn a_body_that_cannot_be_written_is_not_sent() {
    let mut phone = phone();
    let mut upload = Upload::new(PICKED, "1.bin", "application/zip", 2.0, "B".into());
    until_the_first_write(&mut upload, &mut phone.world.app, &mut phone.world.store);
    let next = upload.step(&mut phone.world.app, &mut phone.world.store, 0.0, Got::Storage(Err("no space".into())));
    assert!(removes_the_body(next));
}
