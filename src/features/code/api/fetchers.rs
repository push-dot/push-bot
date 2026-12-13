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

pub fn post_plugin_action(id: &str, action: &str) -> Fetch {
    Fetch::new(Method::Post, plugin_action_path(id, action)).body(json!({}))
}
