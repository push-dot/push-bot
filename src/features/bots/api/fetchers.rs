use serde_json::{json, Value};

use crate::app::steps::Fetch;
use crate::features::bots::constants::{NOTIFICATION_LIMIT, POSTING_SEARCH_LIMIT};
use crate::shared::infra::http::Method;
use crate::shared::utils::constants::AI_TRANSFER_VERSION;
use crate::shared::utils::text::encode_uri_component;

fn bot_path(id: &str) -> String {
    format!("bots/{}", encode_uri_component(id))
}

pub fn get_bots() -> Fetch {
    Fetch::new(Method::Get, "bots")
}

pub fn search_bots(query: &str) -> Fetch {
    Fetch::new(Method::Get, "bots/search").query("q", query)
}

pub fn get_bot(id: &str) -> Fetch {
    Fetch::new(Method::Get, bot_path(id))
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

pub fn get_schedules(id: &str) -> Fetch {
    Fetch::new(Method::Get, format!("{}/schedules", bot_path(id)))
}

pub fn post_schedule(id: &str, body: Value) -> Fetch {
    Fetch::new(Method::Post, format!("{}/schedules", bot_path(id))).body(body)
}

pub fn patch_schedule_enabled(id: &str, schedule: &str, enabled: bool) -> Fetch {
    Fetch::new(Method::Patch, format!("{}/schedules/{}", bot_path(id), encode_uri_component(schedule))).body(json!({ "enabled": enabled }))
}

pub fn delete_schedule(id: &str, schedule: &str) -> Fetch {
    Fetch::new(Method::Delete, format!("{}/schedules/{}", bot_path(id), encode_uri_component(schedule)))
}

pub fn post_link_preview(url: &str) -> Fetch {
    Fetch::new(Method::Post, "bots/link-preview").body(json!({ "url": url }))
}

pub fn search_postings(query: &str) -> Fetch {
    Fetch::new(Method::Get, "postings").query("q", query).query("limit", POSTING_SEARCH_LIMIT)
}

pub fn get_notifications() -> Fetch {
    Fetch::new(Method::Get, "me/notifications")
        .query("source", "bot")
        .query("limit", NOTIFICATION_LIMIT)
}

pub fn get_notice() -> Fetch {
    Fetch::new(Method::Get, "me/notice")
}

pub fn post_notifications_read(ids: Value) -> Fetch {
    Fetch::new(Method::Post, "me/notifications/read").body(json!({ "ids": ids }))
}

pub fn put_reference_consent() -> Fetch {
    Fetch::new(Method::Put, "me/consents").body(json!({ "referenceData": true, "aiTransferVersion": AI_TRANSFER_VERSION }))
}

pub fn allow_read_files() -> Fetch {
    Fetch::new(Method::Patch, "me/settings").body(json!({ "allowAiReadMyFiles": true }))
}
