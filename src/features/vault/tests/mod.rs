use exact_runner::{DataError, Value};
use serde_json::json;

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World};
use crate::features::vault::sources::list_value;
use crate::features::vault::{shape, start};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::KOREA;

#[test]
fn a_failed_vault_load_is_english_on_an_english_device() {
    let Err(DataError::Failed(_, _, message)) = shape("en", Reply::SignedOut) else {
        panic!("expected a failed load");
    };
    assert_eq!(message, "Couldn't load");
}

#[test]
fn the_my_list_reads_secrets_and_sites_without_a_value() {
    let secrets = json!({ "items": [{ "secretRef": "s1", "kind": "login", "label": "사람인 로그인", "site": { "domain": "saramin.co.kr", "name": "사람인" }, "mode": "persistent", "createdAt": "2026-12-01T00:00:00Z", "lastUsedAt": null }] });
    let sites = json!({ "googleConnected": false, "googleEmail": null, "items": [
        { "domain": "saramin.co.kr", "name": "사람인", "method": "password", "connectedAt": "2026-12-01T00:00:00Z", "lastLoginAt": null },
        { "domain": "wanted.co.kr", "name": "원티드", "method": "google", "connectedAt": "2026-12-01T00:00:00Z", "lastLoginAt": "2026-12-02T00:00:00Z" }
    ] });
    let list = list_value("ko", Some(secrets), Some(sites), 1_796_000_000_000.0, KOREA);
    assert!(list.loaded && !list.failed);
    assert_eq!(list.secrets[0].note, "사람인 · saramin.co.kr · 아직 쓰지 않았어요");
    assert_eq!(list.secrets[0].delete_title, "사람인 로그인을 지울까요?");
    assert_eq!(list.sites[0].disconnect_title, "사람인 연결을 끊을까요?");
}

#[test]
fn nothing_loaded_is_a_failure_not_an_empty_list() {
    assert!(list_value("ko", None, None, 0.0, KOREA).failed);
}

#[test]
fn a_refused_delete_or_disconnect_goes_out_once_and_is_not_reported_as_done() {
    for (source, asked, path, error) in [
        ("vaultDelete", "s 1", "/vault/secrets/s%201", "vault.failed.delete"),
        ("vaultDisconnect", "saramin.co.kr", "/vault/sites/saramin.co.kr", "vault.failed.disconnect"),
    ] {
        let mut world = World::new(&signed_in(), |_: &exact_runner::Request| {
            Some(reply(409, json!({ "error": { "code": "CONFLICT", "message": "no" } })))
        });
        let Start::Flow(flow) = start(&mut world.app, &mut world.store, source, &[Value::str(asked)]).unwrap().unwrap() else {
            panic!("{source} is a flow")
        };
        let id = world.spawn_boxed(flow);
        world.settle();
        let answer = shape("ko", world.done.remove(&id).expect("answered")).unwrap();
        let answer = shapes::VaultReply::from_value(&answer).unwrap();
        assert_eq!(world.paths(), [format!("DELETE {path}")], "{source}");
        assert_eq!((answer.ok, answer.error), (false, catalog_text("ko", error, &[])), "{source}");
    }
}
