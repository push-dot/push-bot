mod session;
mod upload;

use exact_runner::{DataError, Store, Value};

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::code::api::{
    files as read_files, get_files, get_plugins, get_sessions, plugin as read_plugin, plugins as read_plugins, post_plugin_action, AttachmentWire,
};
use crate::features::code::constants::{FILES_EMPTY, FILES_GITHUB_EMPTY, PLUGINS_FAILED, PLUGIN_ACTION_FAILED, PLUGIN_MISSING};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
pub use session::Desk;
use session::{list_view, Send, Stop, Thread};
pub use upload::Upload;

pub const SOURCES: [&str; 11] = [
    "codePlugins",
    "codePluginInstall",
    "codePluginEnable",
    "codePluginDisable",
    "codePluginUninstall",
    "codeSessions",
    "codeThread",
    "codeSend",
    "codeStop",
    "codeFiles",
    "codeUpload",
];

fn text(args: &[Value]) -> String {
    args.first().and_then(Value::as_str).unwrap_or_default().to_string()
}

fn one(got: Vec<Fetched>) -> Fetched {
    got.into_iter().next().unwrap_or(Ok(None))
}

fn flow(steps: Steps) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(steps))))
}

fn failure_text(failure: &ApiFailure, fallback: &str) -> String {
    if failure.message.is_empty() {
        fallback.to_string()
    } else {
        failure.message.clone()
    }
}

fn plugin_shape(plugin: crate::features::code::api::PluginWire) -> shapes::CodePlugin {
    shapes::CodePlugin {
        id: plugin.id,
        name: plugin.name,
        description: plugin.description,
        kind: plugin.kind,
        installed: plugin.installed,
        enabled: plugin.enabled,
        ready: plugin.ready,
    }
}

fn plugins_view(got: Fetched) -> Result<Value, ApiFailure> {
    let (items, error) = match got {
        Ok(Some(body)) => (read_plugins(&body).into_iter().map(plugin_shape).collect(), String::new()),
        Ok(None) => (Vec::new(), String::new()),
        Err(failure) => (Vec::new(), failure_text(&failure, PLUGINS_FAILED)),
    };
    Ok(shapes::CodePlugins { loaded: true, items, error }.to_value())
}

fn files_view(body: Fetched) -> Result<Value, ApiFailure> {
    let (items, empty) = match body {
        Ok(Some(body)) => {
            let files = read_files(&body);
            let empty = if files.iter().any(|f| f.kind == "file") {
                String::new()
            } else {
                FILES_EMPTY.into()
            };
            (files, empty)
        }
        Ok(None) => (Vec::new(), FILES_EMPTY.into()),
        Err(failure) if failure.code == "GITHUB_NOT_CONNECTED" => (Vec::new(), FILES_GITHUB_EMPTY.into()),
        Err(_) => (Vec::new(), String::new()),
    };
    let items = items
        .into_iter()
        .filter(|f| f.kind == "file")
        .map(|f| shapes::MentionItem {
            id: f.path.clone(),
            kind: "file".into(),
            title: f.path,
            sub: String::new(),
            mark: String::new(),
            color: String::new(),
        })
        .collect();
    Ok(shapes::MentionView {
        open: true,
        empty,
        groups: vec![shapes::MentionGroup { title: "File".into(), items }],
        ..shapes::MentionView::default()
    }
    .to_value())
}

fn code_files(id: &str, query: &str) -> Steps {
    Steps::new(vec![get_files(id, query)], |_, _, _, got| files_view(one(got)))
}

fn action_view(got: Fetched) -> Result<Value, ApiFailure> {
    let reply = match got {
        Ok(Some(body)) if read_plugin(&body).is_some() => shapes::CodePluginReply {
            ok: true,
            error: String::new(),
        },
        Ok(Some(_)) | Ok(None) => shapes::CodePluginReply {
            ok: false,
            error: PLUGIN_ACTION_FAILED.into(),
        },
        Err(failure) => shapes::CodePluginReply {
            ok: false,
            error: failure_text(&failure, PLUGIN_ACTION_FAILED),
        },
    };
    Ok(reply.to_value())
}

fn list() -> Steps {
    Steps::new(vec![get_plugins()], |_, _, _, got| plugins_view(one(got)))
}

fn sessions() -> Steps {
    Steps::new(vec![get_sessions()], |_, _, _, got| list_view(one(got)))
}

fn action(id: &str, verb: &str) -> Steps {
    if id.is_empty() {
        return Steps::new(vec![], |_, _, _, _| {
            Ok(shapes::CodePluginReply {
                ok: false,
                error: PLUGIN_MISSING.into(),
            }
            .to_value())
        });
    }
    let fetch = post_plugin_action(id, verb);
    Steps::new(vec![fetch], |_, _, _, got| action_view(one(got)))
}

fn owned(flow_box: impl crate::app::flow::Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(flow_box))))
}

fn text_list(args: &[Value], at: usize) -> Vec<String> {
    match args.get(at) {
        Some(Value::List(items)) => items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

fn number_list(args: &[Value], at: usize) -> Vec<f64> {
    match args.get(at) {
        Some(Value::List(items)) => items.iter().filter_map(Value::as_number).collect(),
        _ => Vec::new(),
    }
}

fn attachment_files(ids: &[String], names: Vec<String>, kinds: Vec<String>, sizes: Vec<f64>) -> Vec<AttachmentWire> {
    ids.iter()
        .enumerate()
        .map(|(i, id)| AttachmentWire {
            id: id.clone(),
            name: names.get(i).cloned().unwrap_or_default(),
            media_type: String::new(),
            kind: kinds.get(i).cloned().unwrap_or_default(),
            size_bytes: sizes.get(i).copied().unwrap_or_default(),
            created_at: String::new(),
        })
        .collect()
}

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    let id = text(args);
    let text_at = |at| args.get(at).and_then(Value::as_str).unwrap_or_default().to_string();
    match source {
        "codePlugins" => flow(list()),
        "codePluginInstall" => flow(action(&id, "install")),
        "codePluginEnable" => flow(action(&id, "enable")),
        "codePluginDisable" => flow(action(&id, "disable")),
        "codePluginUninstall" => flow(action(&id, "uninstall")),
        "codeSessions" => flow(sessions()),
        "codeThread" => owned(Thread::new(&id)),
        "codeSend" => {
            let ids = text_list(args, 3);
            let files = attachment_files(&ids, text_list(args, 4), text_list(args, 5), number_list(args, 6));
            owned(Send::new(&id, &text_at(1), &text_at(2), ids, files))
        }
        "codeStop" => owned(Stop::new(&id)),
        "codeFiles" => flow(code_files(&id, &text_at(1))),
        "codeUpload" => {
            let boundary = format!("----pushbot{}", app.auth.key(store));
            owned(Upload::new(
                &id,
                &text_at(1),
                &text_at(2),
                args.get(3).and_then(Value::as_number).unwrap_or_default(),
                boundary,
            ))
        }
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|failure| data_failed(&failure.message)),
        _ => Err(data_failed("not a code answer")),
    }
}
