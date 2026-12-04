use serde_json::Value as Json;

use crate::domain::errors::{network_failure, ApiFailure};
use crate::features::billing::verify_body;
use crate::infra::flow::{Got, Need, Next};
use crate::infra::http::{data, Method, Options};
use crate::infra::steps::Fetch;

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
    api(Method::Post, "billing/iap/verify", Some(verify_body(item_id, jws)))
}

pub fn fetched(got: Got) -> Result<Option<Json>, ApiFailure> {
    match got {
        Got::Api(result) => result.and_then(|r| data(&r)),
        _ => Err(network_failure("not a reply")),
    }
}
