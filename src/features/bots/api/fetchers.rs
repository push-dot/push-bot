use serde_json::{json, Value};

use crate::app::steps::Fetch;
use crate::features::bots::constants::{AGENDA_PAGE_SIZE, POSTING_SEARCH_LIMIT};
use crate::shared::infra::http::Method;
use crate::shared::utils::constants::AI_TRANSFER_VERSION;
use crate::shared::utils::text::encode_uri_component;

fn bot_path(id: &str) -> String {
    format!("bots/{}", encode_uri_component(id))
}

const BOTS_TIMEOUT_MS: u32 = 8_000;

pub fn get_bots() -> Fetch {
    Fetch::new(Method::Get, "bots").timeout(BOTS_TIMEOUT_MS)
}

pub fn search_bots(query: &str) -> Fetch {
    Fetch::new(Method::Get, "bots/search").query("q", query)
}

pub fn get_bot(id: &str) -> Fetch {
    Fetch::new(Method::Get, bot_path(id))
}

pub fn get_routines(id: &str) -> Fetch {
    Fetch::new(Method::Get, format!("{}/routines", bot_path(id)))
}

pub fn delete_routine(id: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("routines/{}", encode_uri_component(id)))
}

pub fn post_bot(posting_id: &str, color: &str) -> Fetch {
    Fetch::new(Method::Post, "bots").body(json!({ "postingId": posting_id, "color": color }))
}

pub fn patch_bot(id: &str, body: Value) -> Fetch {
    Fetch::new(Method::Patch, bot_path(id)).body(body)
}

pub fn delete_bot(id: &str) -> Fetch {
    Fetch::new(Method::Delete, bot_path(id))
}

pub fn post_bot_read(id: &str) -> Fetch {
    Fetch::new(Method::Post, format!("{}/read", bot_path(id)))
}

pub fn delete_site_grant(id: &str, site: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("{}/site-grants/{}", bot_path(id), encode_uri_component(site)))
}

pub fn post_link_preview(url: &str) -> Fetch {
    Fetch::new(Method::Post, "bots/link-preview").body(json!({ "url": url }))
}

pub fn search_postings(query: &str) -> Fetch {
    Fetch::new(Method::Get, "postings").query("q", query).query("limit", POSTING_SEARCH_LIMIT)
}

pub fn get_notice() -> Fetch {
    Fetch::new(Method::Get, "me/notice")
}

pub fn put_consents(ai_transfer: bool) -> Fetch {
    let mut body = json!({ "aiTransfer": ai_transfer });
    if ai_transfer {
        body["aiTransferVersion"] = json!(AI_TRANSFER_VERSION);
    }
    Fetch::new(Method::Put, "me/consents").body(body)
}

pub fn allow_read_files() -> Fetch {
    Fetch::new(Method::Patch, "me/settings").body(json!({ "allowAiReadMyFiles": true }))
}

pub fn get_agenda(tab: &str, cursor: &str) -> Fetch {
    let mut fetch = Fetch::new(Method::Get, "me/agenda").query("tab", tab).query("limit", AGENDA_PAGE_SIZE);
    if !cursor.is_empty() {
        fetch = fetch.query("cursor", cursor);
    }
    fetch
}

pub fn post_task_status(id: &str, status: &str, revision: f64) -> Fetch {
    Fetch::new(Method::Post, format!("me/tasks/{}/status", encode_uri_component(id))).body(json!({ "status": status, "expectedRevision": revision }))
}

pub fn post_suggestion_action(id: &str, action: &str) -> Fetch {
    Fetch::new(Method::Post, format!("me/suggestions/{}/{}", encode_uri_component(id), action)).lenient()
}

pub fn post_suggestion_outcome(item_key: &str, outcome: &str, key: &str) -> Fetch {
    Fetch::new(Method::Post, "me/suggestion-outcomes")
        .header("Idempotency-Key", key)
        .body(json!({ "itemKey": item_key, "outcome": outcome }))
        .lenient()
}
