use std::collections::HashMap;

use serde_json::{Map, Value as Json};

use super::model::write_pointer;
use super::read::{js_string, number, optional, string, Read};
use super::registry::{parse_kind, BuildContext, CATALOG};
use crate::shared::api::contract::{A2uiKind, A2uiVersion};
use crate::features::a2ui::constants::ROOT_ID;
use crate::features::a2ui::types::{Node, NodeKind, Surface};

const MESSAGE_KEYS: [&str; 3] = ["createSurface", "updateComponents", "updateDataModel"];

fn binding_key(version: A2uiVersion) -> &'static str {
    match version {
        A2uiVersion::V1 => "@path",
        A2uiVersion::V091 => "path",
    }
}

fn unsupported(id: &str, component: String, reason: String) -> Node {
    Node {
        id: id.into(),
        weight: None,
        kind: NodeKind::Unsupported { component, reason },
    }
}

struct Tree<'a> {
    by_id: HashMap<&'a str, &'a Map<String, Json>>,
    key: &'static str,
}

struct Ctx<'t, 'a> {
    tree: &'t Tree<'a>,
    trail: Vec<String>,
}

impl BuildContext for Ctx<'_, '_> {
    fn binding_key(&self) -> &str {
        self.tree.key
    }

    fn child(&self, value: Option<&Json>, at: &str) -> Read<Node> {
        Ok(self.tree.build(&string(value, at)?, &self.trail))
    }
}

impl Tree<'_> {
    fn build(&self, id: &str, trail: &[String]) -> Node {
        let Some(props) = self.by_id.get(id) else {
            return unsupported(id, String::new(), format!("component {id} is missing"));
        };
        let component = props.get("component");
        if trail.iter().any(|t| t == id) {
            return unsupported(id, js_string(component), format!("component {id} contains itself"));
        }
        let Some(kind) = component.and_then(Json::as_str).filter(|k| CATALOG.contains(k)) else {
            let name = js_string(component);
            return unsupported(id, name.clone(), format!("component type {name} is not in the catalog"));
        };
        let mut inner = trail.to_vec();
        inner.push(id.to_string());
        let ctx = Ctx { tree: self, trail: inner };
        let parsed = optional(props.get("weight"), "weight", number).and_then(|weight| parse_kind(kind, props, &ctx, id).map(|kind| (weight, kind)));
        match parsed {
            Ok((weight, kind)) => Node { id: id.into(), weight, kind },
            Err(error) => unsupported(id, kind.into(), error.0),
        }
    }
}

fn build_tree(components: &[Json], version: A2uiVersion) -> Node {
    let mut by_id = HashMap::new();
    for component in components {
        if let Some(map) = component.as_object() {
            if let Some(id) = map.get("id").and_then(Json::as_str) {
                by_id.insert(id, map);
            }
        }
    }
    Tree {
        by_id,
        key: binding_key(version),
    }
    .build(ROOT_ID, &[])
}

pub fn parse_frame(frame: &Json) -> Result<Surface, String> {
    let Some(frame) = frame.as_object().filter(|f| f.get("type").and_then(Json::as_str) == Some("a2ui")) else {
        return Err("not an a2ui frame".into());
    };
    let kind_value = frame.get("kind");
    let Some(kind) = kind_value.and_then(Json::as_str).and_then(A2uiKind::of) else {
        return Err(format!("unknown card kind {}", js_string(kind_value)));
    };
    let Some(surface_id) = frame.get("surfaceId").and_then(Json::as_str).filter(|s| !s.is_empty()) else {
        return Err("surfaceId is missing".into());
    };
    let Some(messages) = frame.get("messages").and_then(Json::as_array).filter(|m| !m.is_empty()) else {
        return Err("messages are missing".into());
    };
    let version_value = messages[0].as_object().and_then(|m| m.get("version"));
    let Some(version) = version_value.and_then(Json::as_str).and_then(A2uiVersion::of) else {
        return Err(format!("unknown version {}", js_string(version_value)));
    };
    let mut components: Option<&Vec<Json>> = None;
    let mut model = Json::Object(Map::new());
    for message in messages {
        let Some(message) = message
            .as_object()
            .filter(|m| m.get("version").and_then(Json::as_str) == Some(version.as_str()))
        else {
            return Err("messages mix versions".into());
        };
        let Some((key, body)) = MESSAGE_KEYS
            .iter()
            .find_map(|k| message.get(*k).and_then(Json::as_object).map(|body| (*k, body)))
        else {
            return Err("unknown message".into());
        };
        if body.get("surfaceId").and_then(Json::as_str) != Some(surface_id) {
            return Err(format!("{key} names another surface"));
        }
        if key == "updateComponents" {
            let Some(list) = body.get("components").and_then(Json::as_array) else {
                return Err("updateComponents has no components".into());
            };
            components = Some(list);
        }
        if key == "updateDataModel" {
            let path = match body.get("path") {
                None | Some(Json::Null) => "/",
                Some(Json::String(path)) => path,
                Some(_) => return Err("updateDataModel path is not a string".into()),
            };
            model = write_pointer(&model, path, body.get("value"));
        }
    }
    let Some(components) = components else {
        return Err("no updateComponents".into());
    };
    Ok(Surface {
        surface_id: surface_id.into(),
        kind,
        version,
        root: build_tree(components, version),
        model,
    })
}
