use serde_json::Value as Json;

use crate::app::flow::{Got, Need, Next};
use crate::app::steps::Fetch;
use crate::features::billing::{verify_body, VERIFY_MAX_BYTES};
use crate::shared::api::errors::{network_failure, ApiFailure};
use crate::shared::infra::http::{data, Method, Options};

pub fn get_billing() -> Fetch {
    Fetch::new(Method::Get, "billing")
}

fn api(method: Method, path: &str, body: Option<Json>) -> Next {
    Next::Need(Need::Api(method, path.into(), Options { body, ..Options::default() }))
}

pub fn get_billing_now() -> Next {
    api(Method::Get, "billing", None)
}

pub fn get_profile_now() -> Next {
    api(Method::Get, "me/profile", None)
}

pub fn post_verify(item_id: &str, jws: &str) -> Next {
    let options = Options {
        body: Some(verify_body(item_id, jws)),
        independent: Some(VERIFY_MAX_BYTES),
        ..Options::default()
    };
    Next::Need(Need::Api(Method::Post, "billing/iap/verify".into(), options))
}

pub fn fetched(got: Got) -> Result<Option<Json>, ApiFailure> {
    match got {
        Got::Api(result) => result.and_then(|r| data(&r)),
        _ => Err(network_failure("not a reply")),
    }
}
