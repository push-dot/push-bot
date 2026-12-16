use serde_json::{json, Map, Value as Json};

use crate::app::steps::Fetch;
use crate::shared::infra::http::Method;
use crate::shared::utils::text::encode_uri_component;

pub fn post_secret(request_id: &str, kind: &str, domain: &str, mode: &str, fields: Map<String, Json>, identity_consent: bool) -> Fetch {
    let mut body = json!({
        "requestId": request_id,
        "kind": kind,
        "site": if domain.is_empty() { Json::Null } else { json!({ "domain": domain }) },
        "mode": mode,
        "fields": Json::Object(fields),
    });
    if identity_consent {
        body["identityConsent"] = Json::Bool(true);
    }
    Fetch::new(Method::Post, "vault/secrets").body(body)
}

pub fn post_secret_cancel(request_id: &str) -> Fetch {
    Fetch::new(Method::Post, "vault/secrets/cancel").body(json!({ "requestId": request_id }))
}

pub fn get_secrets() -> Fetch {
    Fetch::new(Method::Get, "vault/secrets")
}

pub fn delete_secret(secret_ref: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("vault/secrets/{}", encode_uri_component(secret_ref)))
}

pub fn post_login_method(request_id: &str, method: &str) -> Fetch {
    Fetch::new(Method::Post, "vault/login-method").body(json!({ "requestId": request_id, "method": method }))
}

pub fn get_sites() -> Fetch {
    Fetch::new(Method::Get, "vault/sites")
}

pub fn patch_site(domain: &str, method: &str) -> Fetch {
    Fetch::new(Method::Patch, format!("vault/sites/{}", encode_uri_component(domain))).body(json!({ "method": method }))
}

pub fn delete_site(domain: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("vault/sites/{}", encode_uri_component(domain)))
}

pub fn post_secret_use(request_id: &str, approved: bool) -> Fetch {
    Fetch::new(Method::Post, "vault/secret-use").body(json!({ "requestId": request_id, "approved": approved }))
}

pub fn get_pending_requests() -> Fetch {
    Fetch::new(Method::Get, "vault/requests").query("status", "pending")
}
