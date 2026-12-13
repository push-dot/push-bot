use serde_json::Value as Json;

use crate::shared::api::contract::read::{flag, text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginWire {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub installed: bool,
    pub enabled: bool,
    pub ready: bool,
}

pub fn plugin(v: &Json) -> Option<PluginWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(PluginWire {
        id,
        name: text(v, "name"),
        description: text(v, "description"),
        kind: text(v, "kind"),
        installed: flag(v, "installed"),
        enabled: flag(v, "enabled"),
        ready: flag(v, "ready"),
    })
}

pub fn plugins(body: &Json) -> Vec<PluginWire> {
    body.as_array().map(|items| items.iter().filter_map(plugin).collect()).unwrap_or_default()
}
