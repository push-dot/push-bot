use serde_json::{json, Value};

use crate::app::flow::{api, Need, Next};
use crate::app::steps::Fetch;
use crate::features::materials::kind_key;
use crate::shared::api::contract::MaterialKind;
use crate::shared::infra::http::{Method, Options};
use crate::shared::utils::number::json_number;
use crate::shared::utils::text::encode_uri_component;

fn enc(id: &str) -> String {
    encode_uri_component(id)
}

fn request(method: Method, path: String, body: Option<Value>) -> Fetch {
    let fetch = Fetch::new(method, path);
    match body {
        Some(body) => fetch.body(body),
        None => fetch,
    }
}

fn material_path(kind: MaterialKind, id: &str) -> String {
    format!("materials/{}/{}", kind_key(kind), enc(id))
}

pub fn get_career_evidence() -> Fetch {
    request(Method::Get, "career-evidence".into(), None)
}

pub fn get_career_evidence_item(id: &str) -> Fetch {
    request(Method::Get, format!("career-evidence/{}", enc(id)), None)
}

pub fn post_career_evidence(body: Value) -> Fetch {
    request(Method::Post, "career-evidence".into(), Some(body))
}

pub fn archive_career_evidence(id: &str, revision: f64) -> Fetch {
    request(
        Method::Post,
        format!("career-evidence/{}/archive", enc(id)),
        Some(json!({ "expectedRevision": json_number(revision) })),
    )
}

pub fn get_materials(query: Vec<(String, String)>) -> Next {
    Next::Need(Need::Api(Method::Get, "materials".into(), Options { query, ..Options::default() }))
}

pub fn get_chat_materials(bot: &str) -> Fetch {
    Fetch::new(Method::Get, "materials").query("bot", bot)
}

pub fn get_versions(id: &str) -> Next {
    api(Method::Get, format!("documents/{}/versions", enc(id)), None)
}

pub fn get_version_diff(id: &str, version_id: &str, against: &str) -> Next {
    Next::Need(Need::Api(
        Method::Get,
        format!("documents/{}/versions/{}/diff", enc(id), enc(version_id)),
        Options {
            query: vec![("against".into(), against.into())],
            ..Options::default()
        },
    ))
}

pub fn post_version_restore(id: &str, version_id: &str, revision: f64) -> Next {
    api(
        Method::Post,
        format!("documents/{}/versions/{}/restore", enc(id), enc(version_id)),
        Some(json!({ "expectedRevision": json_number(revision) })),
    )
}

pub fn get_material(kind: MaterialKind, id: &str) -> Fetch {
    request(Method::Get, material_path(kind, id), None)
}

pub fn delete_material(kind: MaterialKind, id: &str) -> Fetch {
    request(Method::Delete, material_path(kind, id), None)
}

pub fn restore_material(kind: MaterialKind, id: &str) -> Fetch {
    request(Method::Post, format!("{}/restore", material_path(kind, id)), None)
}

pub fn post_link(body: Value) -> Fetch {
    request(Method::Post, "me/links".into(), Some(body))
}

pub fn get_bots() -> Fetch {
    request(Method::Get, "bots".into(), None)
}

pub fn post_base_profile(id: &str) -> Fetch {
    request(Method::Post, format!("documents/{}/base-profile", enc(id)), Some(json!({})))
}

pub fn post_profile(id: &str) -> Fetch {
    request(Method::Post, format!("documents/{}/profile", enc(id)), Some(json!({})))
}

pub fn get_source(id: &str) -> Next {
    api(Method::Get, format!("sources/{}", enc(id)), None)
}

pub fn get_document(id: &str) -> Next {
    api(Method::Get, format!("documents/{}", enc(id)), None)
}

pub fn post_document_share(id: &str) -> Fetch {
    request(Method::Post, format!("documents/{}/share", enc(id)), Some(json!({})))
}

pub fn delete_document_share(id: &str) -> Fetch {
    request(Method::Delete, format!("documents/{}/share", enc(id)), None)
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

fn versions_path(id: &str) -> String {
    format!("documents/{}/versions", enc(id))
}

pub fn first_version(id: &str) -> Fetch {
    Fetch::new(Method::Get, versions_path(id)).query("limit", 1).whole()
}

pub fn get_first_version(id: &str) -> Next {
    Next::Need(Need::Api(
        Method::Get,
        versions_path(id),
        Options {
            query: vec![("limit".into(), "1".into())],
            ..Options::default()
        },
    ))
}

pub fn get_profile() -> Fetch {
    Fetch::new(Method::Get, "me/profile")
}

pub fn get_links() -> Fetch {
    Fetch::new(Method::Get, "me/links")
}

pub fn get_job(id: &str) -> Fetch {
    Fetch::new(Method::Get, format!("ai/jobs/{}", enc(id)))
}

pub fn get_application(id: &str) -> Fetch {
    Fetch::new(Method::Get, format!("applications/{}", enc(id)))
}

pub fn get_source_head(id: &str) -> Fetch {
    Fetch::new(Method::Get, format!("sources/{}", enc(id)))
}

pub fn get_file_material(id: &str) -> Fetch {
    Fetch::new(Method::Get, format!("materials/file/{}", enc(id)))
}
