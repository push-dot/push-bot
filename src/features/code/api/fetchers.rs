use exact_runner::Outcome;
use serde_json::json;

use crate::app::steps::Fetch;
use crate::features::code::constants::SEND_FAILED;
use crate::shared::api::errors::{failure_from, ApiFailure};
use crate::shared::infra::http::{json_of, Method};
use crate::shared::utils::text::encode_uri_component;

pub fn outcome_failure(outcome: &Outcome) -> Option<ApiFailure> {
    match outcome {
        Outcome::Response(response) => Some(failure_from(response.status, json_of(&response.body).as_ref(), SEND_FAILED)),
        _ => None,
    }
}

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
