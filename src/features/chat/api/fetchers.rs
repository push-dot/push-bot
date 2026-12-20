use serde_json::json;

use crate::app::flow::{api, Next};
use crate::app::steps::Fetch;
use crate::features::chat::constants::*;
use crate::shared::infra::http::Method;
use crate::shared::utils::text::encode_uri_component;

fn bot_rest_path(id: &str, rest: &str) -> String {
    format!("bots/{}{rest}", encode_uri_component(id))
}

fn listed(path: &str, query: &[(&str, String)], limit: usize) -> Fetch {
    let fetch = query.iter().fold(Fetch::new(Method::Get, path), |f, (k, v)| f.query(k, v));
    fetch.query("limit", limit)
}

pub fn bookmarks(limit: usize) -> Fetch {
    listed("me/bookmarks", &[], limit)
}

pub fn documents() -> Fetch {
    listed("sources", &[("kind", UPLOAD_KIND.into())], UPLOAD_LIMIT)
}

pub fn need_fetch(need: &str) -> Fetch {
    match need {
        "bookmarks" => bookmarks(LIST_LIMIT),
        "recent" => listed("me/posting-views", &[], LIST_LIMIT),
        "applications" => listed("applications", &[], LIST_LIMIT),
        "offers" => listed("me/offers", &[("box", "received".into())], LIST_LIMIT),
        "follows" => listed("me/follows", &[], LIST_LIMIT),
        _ => Fetch::new(Method::Get, "me/profile"),
    }
}

fn change_path(id: &str) -> String {
    format!("me/profile/changes/{}", encode_uri_component(id))
}

pub fn get_bot(bot: &str) -> Fetch {
    Fetch::new(Method::Get, bot_rest_path(bot, ""))
}

pub fn get_matches(bot: &str, query: &str) -> Fetch {
    Fetch::new(Method::Get, bot_rest_path(bot, "/transcript/matches")).query("q", query)
}

pub fn get_billing() -> Fetch {
    Fetch::new(Method::Get, "billing")
}

pub fn get_consents() -> Fetch {
    Fetch::new(Method::Get, "me/consents")
}

pub fn post_profile(document: &str) -> Fetch {
    Fetch::new(Method::Post, format!("documents/{}/profile", encode_uri_component(document))).body(json!({}))
}

pub fn get_change(id: &str) -> Fetch {
    Fetch::new(Method::Get, change_path(id))
}

pub fn read_change(id: &str) -> Next {
    api(Method::Get, change_path(id), None)
}

pub fn post_undo(id: &str) -> Next {
    api(Method::Post, format!("{}/undo", change_path(id)), None)
}

pub fn get_links() -> Fetch {
    listed("me/links", &[], LINK_LIMIT)
}

pub fn get_hub_profile() -> Fetch {
    listed("documents", &[("kind", HUB_PROFILE_KIND.into())], 1)
}

pub fn report_message(message_id: &str, bot_id: &str, reason: &str, note: &str) -> Fetch {
    let mut body = json!({ "messageId": message_id, "botId": bot_id, "reason": reason });
    if !note.is_empty() {
        body["note"] = json!(note);
    }
    Fetch::new(Method::Post, "me/message-reports").body(body)
}
