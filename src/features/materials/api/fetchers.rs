use serde_json::{json, Value};

use crate::app::flow::{api, Need, Next};
use crate::features::materials::kind_key;
use crate::shared::api::contract::MaterialKind;
use crate::shared::infra::http::{Method, Options};
use crate::shared::utils::number::json_number;
use crate::shared::utils::text::encode_uri_component;

pub type Request = (Method, String, Options);

fn enc(id: &str) -> String {
    encode_uri_component(id)
}

fn request(method: Method, path: String, body: Option<Value>) -> Request {
    (method, path, Options { body, ..Options::default() })
}

fn material_path(kind: MaterialKind, id: &str) -> String {
    format!("materials/{}/{}", kind_key(kind), enc(id))
}

pub fn get_materials(query: Vec<(String, String)>) -> Next {
    Next::Need(Need::Api(Method::Get, "materials".into(), Options { query, ..Options::default() }))
}

pub fn get_material(kind: MaterialKind, id: &str) -> Request {
    request(Method::Get, material_path(kind, id), None)
}

pub fn delete_material(kind: MaterialKind, id: &str) -> Request {
    request(Method::Delete, material_path(kind, id), None)
}

pub fn restore_material(kind: MaterialKind, id: &str) -> Request {
    request(Method::Post, format!("{}/restore", material_path(kind, id)), None)
}

pub fn post_link(body: Value) -> Request {
    request(Method::Post, "me/links".into(), Some(body))
}

pub fn get_bots() -> Request {
    request(Method::Get, "bots".into(), None)
}

pub fn post_base_profile(id: &str) -> Request {
    request(Method::Post, format!("documents/{}/base-profile", enc(id)), Some(json!({})))
}

pub fn post_profile(id: &str) -> Request {
    request(Method::Post, format!("documents/{}/profile", enc(id)), Some(json!({})))
}

pub fn get_source(id: &str) -> Next {
    api(Method::Get, format!("sources/{}", enc(id)), None)
}

pub fn get_document(id: &str) -> Next {
    api(Method::Get, format!("documents/{}", enc(id)), None)
}

pub fn patch_document_title(id: &str, revision: f64, title: &str) -> Next {
    api(
        Method::Patch,
        format!("documents/{}", enc(id)),
        Some(json!({ "expectedRevision": json_number(revision), "title": title })),
    )
}

pub fn patch_source_name(id: &str, file_name: &str) -> Next {
    api(Method::Patch, format!("sources/{}", enc(id)), Some(json!({ "fileName": file_name })))
}

pub fn post_document(body: Value) -> Next {
    api(Method::Post, "documents", Some(body))
}

pub fn post_version(id: &str, body: Value) -> Next {
    api(Method::Post, format!("documents/{}/versions", enc(id)), Some(body))
}

pub fn archive_document(id: &str, revision: f64) -> Next {
    api(
        Method::Post,
        format!("documents/{}/archive", enc(id)),
        Some(json!({ "expectedRevision": json_number(revision) })),
    )
}

pub fn versions_path(id: &str) -> String {
    format!("documents/{}/versions", enc(id))
}
