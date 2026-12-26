use std::cell::{Cell, RefCell};
use std::rc::Rc;

use exact_runner::{DataError, Outcome, Request, Response, Store, Value, BODY_WRITTEN};
use serde_json::json;

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{no_store, signed_in, Lane, World};
use crate::app::App;
use crate::shapes::ContractValue;
use crate::shared::infra::secret::Sessions;
use crate::shared::testing::reply;

type Source = fn(&mut App, &mut Store, &str, &[Value]) -> Option<Result<Start, DataError>>;

struct Phone {
    world: World,
    answer: Rc<Cell<bool>>,
    target: Rc<RefCell<String>>,
}

fn held(request: &Request) -> bool {
    request.body_from.is_some() || request.body_to.is_some() || request.url.ends_with("/code/attachments")
}

fn phone() -> Phone {
    let (answer, target): (Rc<Cell<bool>>, Rc<RefCell<String>>) = (Rc::default(), Rc::default());
    let (ready, written) = (answer.clone(), target.clone());
    let mut world = World::new(&signed_in(), move |request: &Request| {
        if !held(request) {
            let body = if request.url.ends_with("auth/phone/verify") {
                json!({ "accessToken": "b", "refreshToken": "rb", "expiresIn": 900, "user": { "id": "next" } })
            } else {
                json!({})
            };
            return Some(reply(200, json!({ "data": body })));
        }
        if let Some(path) = &request.body_to {
            *written.borrow_mut() = path.clone();
        }
        if !ready.get() {
            return None;
        }
        Some(match request.body_to {
            Some(_) => Outcome::Response(Response {
                status: 200,
                headers: vec![(BODY_WRITTEN.into(), "4".into())],
                body: vec![],
            }),
            None => reply(200, json!({ "data": { "id": "made", "name": "a.txt", "sizeBytes": 4 } })),
        })
    });
    world.lane = Lane::Ordered;
    world.native = Box::new(no_store);
    Phone { world, answer, target }
}

fn strings(args: &[&str]) -> Vec<Value> {
    args.iter().map(|a| Value::str(a)).collect()
}

fn spawn(world: &mut World, start: Source, source: &str, args: &[Value]) -> u64 {
    let Some(Ok(Start::Flow(flow))) = start(&mut world.app, &mut world.store, source, args) else {
        panic!("{source} is a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    id
}

fn files(world: &mut World, source: &str, args: &[Value]) -> u64 {
    let flow = crate::features::files::flow(source, args).expect("a files flow");
    let id = world.spawn_boxed(flow);
    world.settle();
    id
}

fn upload(world: &mut World) -> u64 {
    let mut args = strings(&["chat", "app:/tmp/picked/1.txt", "a.txt", "text/plain"]);
    args.push(Value::Number(4.0));
    files(world, "uploadFile", &args)
}

fn download(world: &mut World) -> u64 {
    let mut args = strings(&["source", "s1", "a.txt"]);
    args.push(Value::Bool(false));
    files(world, "saveFile", &args)
}

fn usage_csv(world: &mut World) -> u64 {
    spawn(world, crate::features::my::start, "meUsageCsv", &strings(&["week", "Asia/Seoul"]))
}

fn code_upload(world: &mut World) -> u64 {
    world.stored.insert("app:/tmp/picked/1.txt".into(), b"made".to_vec());
    let mut args = strings(&["app:/tmp/picked/1.txt", "a.txt", "text/plain"]);
    args.extend([Value::Number(4.0), Value::str("")]);
    spawn(world, crate::features::code::start, "codeUpload", &args)
}

const TRANSFERS: [fn(&mut World) -> u64; 4] = [upload, download, usage_csv, code_upload];

fn answered(world: &mut World, id: u64, what: &str) -> Reply {
    let Some(reply) = world.done.remove(&id) else {
        panic!("{what} answers while the transfer is out: {:?}", world.paths());
    };
    reply
}

fn sign_out(world: &mut World) {
    let id = spawn(world, crate::features::auth::start, "signOut", &[]);
    answered(world, id, "signOut");
}

fn sign_in_again(world: &mut World) {
    sign_out(world);
    let id = spawn(world, crate::features::auth::start, "verifyCode", &strings(&["01012345678", "123456"]));
    answered(world, id, "verifyCode");
}

fn the_app_goes_on_while(transfer: fn(&mut World) -> u64) {
    let mut phone = phone();
    let out = transfer(&mut phone.world);
    assert!(!phone.world.done.contains_key(&out));
    let list = spawn(&mut phone.world, crate::features::bots::start, "bots", &[Value::Number(0.0)]);
    answered(&mut phone.world, list, "the home list");
    let chat = spawn(
        &mut phone.world,
        crate::features::chat::start,
        "chatThread",
        &[Value::str("b1"), Value::Number(0.0)],
    );
    answered(&mut phone.world, chat, "a chat");
    sign_out(&mut phone.world);
    assert!(!phone.world.done.contains_key(&out));
}

#[test]
fn the_app_goes_on_while_a_file_is_uploading() {
    the_app_goes_on_while(upload);
}

#[test]
fn the_app_goes_on_while_a_file_is_downloading() {
    the_app_goes_on_while(download);
}

#[test]
fn the_app_goes_on_while_the_usage_export_is_downloading() {
    the_app_goes_on_while(usage_csv);
}

#[test]
fn the_app_goes_on_while_a_code_attachment_is_uploading() {
    the_app_goes_on_while(code_upload);
}

#[test]
fn a_transfer_answered_after_another_sign_in_asks_nothing_more_and_tells_them_nothing() {
    for transfer in TRANSFERS {
        let mut phone = phone();
        let out = transfer(&mut phone.world);
        sign_in_again(&mut phone.world);
        let asked = phone.world.calls.len();
        phone.answer.set(true);
        phone.world.settle();
        assert!(phone.world.done.contains_key(&out), "{:?}", phone.world.paths());
        assert_eq!(phone.world.calls.len(), asked, "{:?}", phone.world.paths());
        assert_eq!(Sessions::load(&phone.world.store).map(|s| s.access_token).as_deref(), Some("b"));
    }
}

#[test]
fn a_download_that_lands_after_sign_out_is_removed_from_the_cache() {
    for transfer in [download, usage_csv] {
        let mut phone = phone();
        transfer(&mut phone.world);
        sign_out(&mut phone.world);
        let target = phone.target.borrow().clone();
        phone.world.stored.insert(target.clone(), b"made".to_vec());
        phone.answer.set(true);
        phone.world.settle();
        assert!(!phone.world.stored.contains_key(&target), "{target}");
    }
}

#[test]
fn the_next_accounts_usage_export_has_its_own_file() {
    let mut phone = phone();
    usage_csv(&mut phone.world);
    let first = phone.target.borrow().clone();
    sign_in_again(&mut phone.world);
    usage_csv(&mut phone.world);
    assert_ne!(*phone.target.borrow(), first);
}

#[test]
fn an_upload_answered_after_sign_out_shows_no_notice() {
    let mut phone = phone();
    let out = upload(&mut phone.world);
    sign_out(&mut phone.world);
    phone.answer.set(true);
    phone.world.settle();
    let Reply::Answer(Ok(value)) = answered(&mut phone.world, out, "the upload") else {
        panic!("an upload answer");
    };
    let quiet = crate::shapes::Uploaded {
        ok: false,
        id: String::new(),
        name: "a.txt".into(),
        error_title: String::new(),
        error_body: String::new(),
        notice: String::new(),
    };
    assert_eq!(value, quiet.to_value());
}
