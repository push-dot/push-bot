#[cfg(test)]
mod attachment_tests;
pub mod keys;
mod session;
mod upload;

use exact_runner::{DataError, Store, Value};

use crate::app::diagnostics::{note_dropped, DropLog};
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::chat::{inline_lines, line_shape};
use crate::features::code::api::{
    code_limits, files as read_files, get_code_limits, get_consents, get_files, get_plugins, get_publish, get_sessions, plugin as read_plugin,
    plugins as read_plugins, post_plugin_action, publish as read_publish, ActionWire, AttachmentWire, PublishWire,
};
use crate::features::code::constants::{
    FILES_EMPTY, FILES_GITHUB_EMPTY, NO_PUBLISH, PLUGINS_FAILED, PLUGIN_ACTION_FAILED, PLUGIN_MISSING, PUBLISH_LOAD_FAILED,
};
use crate::features::code::utils::{block_shape, retry_ms, row_shape};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{transfer_notice, TransferNotice};
use crate::shared::api::errors::{failure_text, ApiFailure};
use crate::shared::utils::catalog::catalog_text;
pub use session::Desk;
use session::{list_view_counted, ActionDecision, DeleteSession, PublishAction, Retry, Send, Stop, Thread};
pub use upload::{CancelReading, DropPicked, ReadingProgress, Upload};

pub const SOURCES: [&str; 35] = [
    "codePlugins",
    "codePluginInstall",
    "codePluginEnable",
    "codePluginDisable",
    "codePluginUninstall",
    "codeSessions",
    "codeConsents",
    "codeModels",
    "codeLimits",
    "codeFlag",
    "codeThread",
    "codeSend",
    "codeStop",
    "codeFiles",
    "codePublish",
    "codeApprove",
    "codeDiscard",
    "codeActionApprove",
    "codeActionDiscard",
    "codeRetrySession",
    "codeUpload",
    "codeScanProgress",
    "codeCancel",
    "codeDropFile",
    "codeDraft",
    "codeSaveDraft",
    "codeClearDraft",
    "codeDelete",
    "codeKeys",
    "codeKeyRuns",
    "codeKeyDelete",
    "codeKeySave",
    "codeKeyNotice",
    "codeCost",
    "codeKeyAgree",
];

fn text(args: &[Value]) -> String {
    args.first().and_then(Value::as_str).unwrap_or_default().to_string()
}

fn one(got: Vec<Fetched>) -> Fetched {
    got.into_iter().next().unwrap_or(Ok(None))
}

fn flow(flow: impl crate::app::flow::Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(flow))))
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
        version: plugin.version,
        permissions: plugin.permissions,
        added_permissions: plugin.added_permissions,
        reapproval_required: plugin.reapproval_required,
    }
}

fn plugins_view(language: &str, got: Fetched) -> Result<Value, ApiFailure> {
    let mut unavailable = false;
    let mut plan_required = false;
    let (items, error) = match got {
        Ok(Some(body)) => (read_plugins(&body).into_iter().map(plugin_shape).collect(), String::new()),
        Ok(None) => (Vec::new(), String::new()),
        Err(failure) => {
            plan_required = failure.code == "PLAN_REQUIRED";
            unavailable = plan_required || failure.code == "CODE_UNAVAILABLE";
            let fallback = if failure.code == "CODE_UNAVAILABLE" {
                "code.unavailable"
            } else {
                PLUGINS_FAILED
            };
            (Vec::new(), failure_text(language, &failure, fallback))
        }
    };
    Ok(shapes::CodePlugins {
        loaded: true,
        items,
        error,
        unavailable,
        plan_required,
    }
    .to_value())
}

fn files_view(language: &str, body: Fetched) -> Result<Value, ApiFailure> {
    let (items, empty) = match body {
        Ok(Some(body)) => {
            let files = read_files(&body);
            let empty = if files.iter().any(|f| f.kind == "file") {
                String::new()
            } else {
                catalog_text(language, FILES_EMPTY, &[])
            };
            (files, empty)
        }
        Ok(None) => (Vec::new(), catalog_text(language, FILES_EMPTY, &[])),
        Err(failure) if failure.code == "GITHUB_NOT_CONNECTED" => (Vec::new(), catalog_text(language, FILES_GITHUB_EMPTY, &[])),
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

fn code_files(language: &str, id: &str, query: &str) -> Steps {
    Steps::new(vec![get_files(id, query)], |app, _, _, got| files_view(&app.language, one(got)))
}

pub fn publish_shape(publish: &PublishWire) -> shapes::CodePublish {
    shapes::CodePublish {
        id: publish.id.clone(),
        status: publish.status.clone(),
        repo: publish.repo.clone(),
        branch: publish.branch.clone(),
        base_branch: publish.base_branch.clone(),
        commit_sha: publish.commit_sha.clone(),
        title: publish.title.clone(),
        summary: publish.summary.clone(),
        summary_lines: inline_lines(&publish.summary).into_iter().map(line_shape).collect(),
        files: publish
            .files
            .iter()
            .map(|file| shapes::CodePublishFile {
                path: file.path.clone(),
                status: file.status.clone(),
                added: file.added,
                removed: file.removed,
            })
            .collect(),
        totals: shapes::CodePublishTotals {
            files: publish.totals.files,
            added: publish.totals.added,
            removed: publish.totals.removed,
        },
        diff: publish.diff.clone(),
        diff_truncated: publish.diff_truncated,
        pull_request: shapes::CodePullRequest {
            number: publish.pull_request.number,
            url: publish.pull_request.url.clone(),
        },
        published_as: publish.published_as.clone(),
        error: shapes::CodePublishError {
            code: publish.error.code.clone(),
            message: publish.error.message.clone(),
        },
        created_at: publish.created_at.clone(),
        published_at: publish.published_at.clone(),
    }
}

pub fn action_shape(action: &ActionWire) -> shapes::CodeAction {
    shapes::CodeAction {
        id: action.id.clone(),
        kind: action.kind.clone(),
        status: action.status.clone(),
        repo: action.repo.clone(),
        target: shapes::CodeActionTarget {
            kind: action.target.kind.clone(),
            number: action.target.number,
            url: action.target.url.clone(),
        },
        title: action.title.clone(),
        body: action.body.clone(),
        merge: shapes::CodeActionMerge {
            pr: shapes::CodeActionMergePr {
                number: action.merge.pr.number,
                url: action.merge.pr.url.clone(),
            },
            method: action.merge.method.clone(),
            mergeable: action.merge.mergeable.clone(),
            checks: shapes::CodeActionChecks {
                state: action.merge.checks.state.clone(),
                passed: action.merge.checks.passed,
                failed: action.merge.checks.failed,
                pending: action.merge.checks.pending,
            },
        },
        result: shapes::CodeActionResult {
            url: action.result.url.clone(),
            number: action.result.number,
            sha: action.result.sha.clone(),
            comment_id: action.result.comment_id,
        },
        acted_as: action.acted_as.clone(),
        error: shapes::CodeActionError {
            code: action.error.code.clone(),
            message: action.error.message.clone(),
        },
        created_at: action.created_at.clone(),
        decided_at: action.decided_at.clone(),
        client_error: action.client_error.clone(),
    }
}

fn publish_sheet_view(language: &str, got: Fetched) -> Result<Value, ApiFailure> {
    let (found, publish, error) = match got {
        Ok(Some(body)) => match read_publish(&body) {
            Some(publish) => (true, publish, String::new()),
            None => (false, PublishWire::default(), String::new()),
        },
        Ok(None) => (false, PublishWire::default(), String::new()),
        Err(failure) if failure.status == 404 || failure.code == NO_PUBLISH => (false, PublishWire::default(), String::new()),
        Err(failure) => (false, PublishWire::default(), failure_text(language, &failure, PUBLISH_LOAD_FAILED)),
    };
    Ok(shapes::CodePublishSheet {
        loaded: true,
        found,
        error,
        publish: publish_shape(&publish),
    }
    .to_value())
}

fn publish_sheet(language: &str, id: &str) -> Steps {
    Steps::new(vec![get_publish(id)], |app, _, _, got| publish_sheet_view(&app.language, one(got)))
}

fn action_view(language: &str, got: Fetched) -> Result<Value, ApiFailure> {
    let reply = match got {
        Ok(Some(body)) if read_plugin(&body).is_some() => shapes::CodePluginReply {
            ok: true,
            error: String::new(),
        },
        Ok(Some(_)) | Ok(None) => shapes::CodePluginReply {
            ok: false,
            error: catalog_text(language, PLUGIN_ACTION_FAILED, &[]),
        },
        Err(failure) => shapes::CodePluginReply {
            ok: false,
            error: failure_text(language, &failure, PLUGIN_ACTION_FAILED),
        },
    };
    Ok(reply.to_value())
}

fn list(language: &str) -> Steps {
    Steps::new(vec![get_plugins()], |app, _, _, got| plugins_view(&app.language, one(got)))
}

fn sessions() -> Steps {
    Steps::new(vec![get_sessions()], |app, _, _, got| {
        let (value, dropped) = list_view_counted(&app.language, one(got))?;
        if dropped > 0 {
            note_dropped(app, "code", dropped);
        }
        Ok(value)
    })
}

fn action(language: &str, id: &str, verb: &str) -> Steps {
    if id.is_empty() {
        let missing = catalog_text(language, PLUGIN_MISSING, &[]);
        return Steps::new(vec![], move |_, _, _, _| {
            Ok(shapes::CodePluginReply {
                ok: false,
                error: missing.clone(),
            }
            .to_value())
        });
    }
    let fetch = post_plugin_action(id, verb);
    Steps::new(vec![fetch], |app, _, _, got| action_view(&app.language, one(got)))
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
            original_removed_reason: None,
        })
        .collect()
}

fn is_used_up(block: Option<&crate::features::code::api::CodeLimitBlockWire>) -> bool {
    block.is_some_and(|block| block.reason == "USED")
}

fn code_limits_value(language: &str, zone: crate::shared::utils::time::Zone, now: f64, own: bool, got: Fetched) -> Result<Value, ApiFailure> {
    let body = got?.unwrap_or_default();
    let wire = code_limits(&body);
    let chosen = if own {
        wire.own_key.as_ref().and_then(|own| own.blocked.clone())
    } else {
        wire.blocked.clone()
    };
    let blocked = chosen.as_ref().map(|blocked| block_shape(language, now, zone, blocked));
    Ok(shapes::CodeLimits {
        limits: wire.limits.iter().map(|row| row_shape(language, now, zone, row)).collect(),
        own_limits: wire
            .own_key
            .iter()
            .flat_map(|own| &own.limits)
            .map(|row| row_shape(language, now, zone, row))
            .collect(),
        blocked,
        purchased_credits: wire.purchased_micro_credits,
        retry_ms: retry_ms(&chosen, now, zone),
        other_side_free: if own {
            !is_used_up(wire.blocked.as_ref())
        } else {
            wire.own_key.as_ref().is_some_and(|own| !is_used_up(own.blocked.as_ref()))
        },
    }
    .to_value())
}

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    if let Some(flow) = crate::app::drafts::start(source, args) {
        return Some(Ok(Start::Flow(flow)));
    }
    let id = text(args);
    let text_at = |at| args.get(at).and_then(Value::as_str).unwrap_or_default().to_string();
    match source {
        "codePlugins" => flow(list(&app.language)),
        "codePluginInstall" => flow(action(&app.language, &id, "install")),
        "codePluginEnable" => flow(action(&app.language, &id, "enable")),
        "codePluginDisable" => flow(action(&app.language, &id, "disable")),
        "codePluginUninstall" => flow(action(&app.language, &id, "uninstall")),
        "codeSessions" => flow(DropLog::new(sessions())),
        "codeConsents" => flow(Steps::new(vec![get_consents()], |_, _, _, mut got| {
            let consents = got.remove(0)?.unwrap_or_default();
            let off = transfer_notice(&consents) == TransferNotice::Required;
            Ok(shapes::CodeConsent { off }.to_value())
        })),
        "codeModels" => Some(Ok(Start::Now(crate::features::code::utils::shapes().to_value()))),
        "codeLimits" => {
            let at = args.first().and_then(Value::as_number).unwrap_or_default();
            let own = args.get(2).and_then(Value::as_bool).unwrap_or_default();
            flow(Steps::new(vec![get_code_limits()], move |app, store, now, mut got| {
                let zone = app.time_zone(store);
                code_limits_value(&app.language, zone, now.max(at), own, got.remove(0))
            }))
        }
        "codeFlag" => flow(Steps::new(vec![get_code_limits()], |_, _, _, mut got| {
            let body = got.remove(0)?.unwrap_or_default();
            Ok(shapes::CodeFlag {
                known: true,
                enabled: body.get("codeEnabled").and_then(serde_json::Value::as_bool) != Some(false),
            }
            .to_value())
        })),
        "codeKeys" => flow(keys::list()),
        "codeKeyRuns" => flow(keys::runs(id)),
        "codeKeyDelete" => flow(keys::delete(&app.language, &id)),
        "codeKeySave" => flow(keys::Save::new(id, text_at(1), args.get(2).and_then(Value::as_bool).unwrap_or_default())),
        "codeKeyAgree" => flow(keys::Save::agreement(id)),
        "codeKeyNotice" => Some(Ok(Start::Now(keys::notice(app)))),
        "codeCost" => Some(Ok(Start::Now(
            shapes::CodeCost {
                key_source: app.code().key_source(&id),
                used_own_key: app.code().used_own_key(&id),
                model_name: crate::features::code::utils::display_name(&app.code().model(&id)),
            }
            .to_value(),
        ))),
        "codeThread" => owned(Thread::new(&id)),
        "codeSend" => {
            let ids = text_list(args, 3);
            let files = attachment_files(&ids, text_list(args, 4), text_list(args, 5), number_list(args, 6));
            owned(Send::new(&id, &text_at(1), &text_at(2), ids, files).on_key_source(&text_at(7)))
        }
        "codeStop" => owned(Stop::new(&id)),
        "codeDelete" => owned(DeleteSession::new(
            &id,
            args.get(1).and_then(Value::as_bool).unwrap_or_default(),
            args.get(2).and_then(Value::as_bool).unwrap_or_default(),
        )),
        "codeFiles" => flow(code_files(&app.language, &id, &text_at(1))),
        "codePublish" => flow(publish_sheet(&app.language, &id)),
        "codeApprove" => owned(PublishAction::approve(&id)),
        "codeDiscard" => owned(PublishAction::discard(&id)),
        "codeActionApprove" => owned(ActionDecision::approve(&id, &text_at(1))),
        "codeActionDiscard" => owned(ActionDecision::discard(&id, &text_at(1))),
        "codeRetrySession" => owned(Retry::new(&id)),
        "codeUpload" => {
            let boundary = format!("----pushbot{}", app.auth.key(store));
            let size = args.get(3).and_then(Value::as_number).unwrap_or_default();
            let upload = Upload::new(&id, &text_at(1), &text_at(2), size, boundary).reading(&text_at(4));
            owned(DropPicked::after(upload))
        }
        "codeScanProgress" => flow(ReadingProgress { id }),
        "codeCancel" => flow(CancelReading { id }),
        "codeDropFile" => flow(DropPicked::only(&id)),
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|failure| data_failed(&failure.message)),
        _ => Err(data_failed("not a code answer")),
    }
}
