use serde_json::json;

use crate::app::steps::Fetch;
use crate::shared::infra::http::Method;
use crate::shared::utils::text::encode_uri_component;

pub fn plugin_action_path(id: &str, action: &str) -> String {
    format!("code/plugins/{}/{}", encode_uri_component(id), action)
}

pub fn get_plugins() -> Fetch {
    Fetch::new(Method::Get, "code/plugins")
}

pub fn sessions_path() -> &'static str {
    "code/sessions"
}

pub fn get_sessions() -> Fetch {
    Fetch::new(Method::Get, sessions_path())
}

pub fn session_path(id: &str) -> String {
    format!("code/sessions/{}", encode_uri_component(id))
}

pub fn message_stream_path(id: &str) -> String {
    format!("{}/messages/stream", session_path(id))
}

pub fn files_path(id: &str) -> String {
    format!("{}/files", session_path(id))
}

pub fn get_files(id: &str, query: &str) -> Fetch {
    Fetch::new(Method::Get, files_path(id)).query("query", query)
}

pub fn active_stream_path(id: &str) -> String {
    format!("{}/stream/active", session_path(id))
}

pub fn publish_path(id: &str) -> String {
    format!("{}/publish", session_path(id))
}

pub fn approve_path(id: &str) -> String {
    format!("{}/approve", publish_path(id))
}

pub fn discard_path(id: &str) -> String {
    format!("{}/discard", publish_path(id))
}

pub fn get_publish(id: &str) -> Fetch {
    Fetch::new(Method::Get, publish_path(id))
}

pub fn actions_path(id: &str) -> String {
    format!("{}/actions", session_path(id))
}

pub fn action_path(id: &str, action_id: &str) -> String {
    format!("{}/{}", actions_path(id), encode_uri_component(action_id))
}

pub fn action_approve_path(id: &str, action_id: &str) -> String {
    format!("{}/approve", action_path(id, action_id))
}

pub fn action_discard_path(id: &str, action_id: &str) -> String {
    format!("{}/discard", action_path(id, action_id))
}

pub fn seq_text(after: f64) -> String {
    if after.fract() == 0.0 && after >= 0.0 && after < 9_007_199_254_740_992.0 {
        format!("{}", after as u64)
    } else {
        format!("{after}")
    }
}

pub fn cancel_path(id: &str) -> String {
    format!("{}/stream/cancel", session_path(id))
}

pub fn post_plugin_action(id: &str, action: &str) -> Fetch {
    Fetch::new(Method::Post, plugin_action_path(id, action)).body(json!({}))
}
