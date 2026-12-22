use serde_json::Value as Json;

use crate::shared::api::contract::read::{flag, list, number, opt_text, text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginWire {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub installed: bool,
    pub enabled: bool,
    pub ready: bool,
    pub version: String,
    pub permissions: Vec<String>,
    pub added_permissions: Vec<String>,
    pub reapproval_required: bool,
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
        version: text(v, "version"),
        permissions: list(v.get("permissions"), |p| p.as_str().map(str::to_string)),
        added_permissions: list(v.get("addedPermissions"), |p| p.as_str().map(str::to_string)),
        reapproval_required: flag(v, "reapprovalRequired"),
    })
}

pub fn plugins(body: &Json) -> Vec<PluginWire> {
    body.as_array().map(|items| items.iter().filter_map(plugin).collect()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionWire {
    pub id: String,
    pub title: String,
    pub status: String,
    pub outcome: Option<String>,
    pub model: Option<String>,
    pub conversation_id: Option<String>,
    pub approval_id: Option<String>,
}

impl SessionWire {
    pub fn is_bot_plan(&self) -> bool {
        self.conversation_id.is_some() && self.approval_id.is_none()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentWire {
    pub id: String,
    pub name: String,
    pub media_type: String,
    pub kind: String,
    pub size_bytes: f64,
    pub created_at: String,
    pub original_removed_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageWire {
    pub id: String,
    pub role: String,
    pub body: String,
    pub attachments: Vec<AttachmentWire>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventWire {
    pub seq: f64,
    pub kind: String,
    pub text: String,
    pub phase: String,
}

pub fn session(v: &Json) -> Option<SessionWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(SessionWire {
        id,
        title: text(v, "title"),
        status: text(v, "status"),
        outcome: opt_text(v, "outcome").filter(|outcome| !outcome.is_empty()),
        model: v.get("model").and_then(Json::as_str).map(str::to_string),
        conversation_id: opt_text(v, "conversationId"),
        approval_id: opt_text(v, "approvalId"),
    })
}

pub fn sessions_counted(body: &Json) -> (Vec<SessionWire>, usize) {
    let mut kept = Vec::new();
    let mut dropped = 0;
    for item in body.as_array().into_iter().flatten() {
        match session(item) {
            Some(value) => kept.push(value),
            None => dropped += 1,
        }
    }
    (kept, dropped)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileWire {
    pub path: String,
    pub kind: String,
}

pub fn file(v: &Json) -> Option<FileWire> {
    let path = text(v, "path");
    if path.is_empty() {
        return None;
    }
    Some(FileWire { path, kind: text(v, "kind") })
}

pub fn files(body: &Json) -> Vec<FileWire> {
    body.as_array().map(|items| items.iter().filter_map(file).collect()).unwrap_or_default()
}

pub fn attachment(v: &Json) -> Option<AttachmentWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(AttachmentWire {
        id,
        name: text(v, "name"),
        media_type: text(v, "mediaType"),
        kind: text(v, "kind"),
        size_bytes: v.get("sizeBytes").and_then(Json::as_f64).unwrap_or_default(),
        created_at: text(v, "createdAt"),
        original_removed_reason: v.get("originalRemovedReason").and_then(Json::as_str).map(str::to_string),
    })
}

pub fn message(v: &Json) -> Option<MessageWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    let attachments = v
        .get("attachments")
        .and_then(Json::as_array)
        .map(|items| items.iter().filter_map(attachment).collect())
        .unwrap_or_default();
    Some(MessageWire {
        id,
        role: text(v, "role"),
        body: text(v, "body"),
        attachments,
    })
}

pub fn messages(body: &Json) -> Vec<MessageWire> {
    body.get("messages")
        .and_then(Json::as_array)
        .map(|items| items.iter().filter_map(message).collect())
        .unwrap_or_default()
}

pub fn events(body: &Json) -> Vec<EventWire> {
    body.get("events")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| {
                    let seq = v.get("seq").and_then(Json::as_f64)?;
                    let kind = text(v, "kind");
                    if kind.is_empty() {
                        return None;
                    }
                    let payload = v.get("payload");
                    let text = payload.and_then(|p| p.get("text")).and_then(Json::as_str).unwrap_or_default().to_string();
                    let phase = payload.and_then(|p| p.get("phase")).and_then(Json::as_str).unwrap_or_default().to_string();
                    Some(EventWire { seq, kind, text, phase })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublishFileWire {
    pub path: String,
    pub status: String,
    pub added: f64,
    pub removed: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublishTotalsWire {
    pub files: f64,
    pub added: f64,
    pub removed: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PullRequestWire {
    pub number: f64,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublishErrorWire {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublishWire {
    pub id: String,
    pub status: String,
    pub repo: String,
    pub branch: String,
    pub base_branch: String,
    pub commit_sha: String,
    pub title: String,
    pub summary: String,
    pub files: Vec<PublishFileWire>,
    pub totals: PublishTotalsWire,
    pub diff: String,
    pub diff_truncated: bool,
    pub pull_request: PullRequestWire,
    pub published_as: String,
    pub error: PublishErrorWire,
    pub created_at: String,
    pub published_at: String,
}

impl PublishWire {
    pub fn pending(id: String, files: Vec<PublishFileWire>, totals: PublishTotalsWire) -> PublishWire {
        PublishWire {
            id,
            status: "PENDING".into(),
            files,
            totals,
            ..PublishWire::default()
        }
    }
}

pub fn publish_file(v: &Json) -> Option<PublishFileWire> {
    let path = text(v, "path");
    if path.is_empty() {
        return None;
    }
    Some(PublishFileWire {
        path,
        status: text(v, "status"),
        added: number(v, "added"),
        removed: number(v, "removed"),
    })
}

pub fn publish_files(v: Option<&Json>) -> Vec<PublishFileWire> {
    v.and_then(Json::as_array)
        .map(|items| items.iter().filter_map(publish_file).collect())
        .unwrap_or_default()
}

pub fn publish_totals(v: Option<&Json>) -> PublishTotalsWire {
    let Some(v) = v else {
        return PublishTotalsWire::default();
    };
    PublishTotalsWire {
        files: number(v, "files"),
        added: number(v, "added"),
        removed: number(v, "removed"),
    }
}

pub fn pull_request(v: &Json) -> PullRequestWire {
    PullRequestWire {
        number: number(v, "number"),
        url: text(v, "url"),
    }
}

pub fn publish_error(v: &Json) -> PublishErrorWire {
    PublishErrorWire {
        code: text(v, "code"),
        message: text(v, "message"),
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionTargetWire {
    pub kind: String,
    pub number: f64,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionMergePrWire {
    pub number: f64,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionChecksWire {
    pub state: String,
    pub passed: f64,
    pub failed: f64,
    pub pending: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionMergeWire {
    pub pr: ActionMergePrWire,
    pub method: String,
    pub mergeable: String,
    pub checks: ActionChecksWire,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionResultWire {
    pub url: String,
    pub number: f64,
    pub sha: String,
    pub comment_id: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionErrorWire {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionWire {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub repo: String,
    pub target: ActionTargetWire,
    pub title: String,
    pub body: String,
    pub merge: ActionMergeWire,
    pub result: ActionResultWire,
    pub acted_as: String,
    pub error: ActionErrorWire,
    pub created_at: String,
    pub decided_at: String,
    pub client_error: String,
}

pub fn action_target(v: &Json) -> ActionTargetWire {
    ActionTargetWire {
        kind: text(v, "kind"),
        number: number(v, "number"),
        url: text(v, "url"),
    }
}

pub fn action_merge(v: &Json) -> ActionMergeWire {
    ActionMergeWire {
        pr: v.get("pr").filter(|p| p.is_object()).map(action_merge_pr).unwrap_or_default(),
        method: text(v, "method"),
        mergeable: text(v, "mergeable"),
        checks: v.get("checks").filter(|c| c.is_object()).map(action_checks).unwrap_or_default(),
    }
}

pub fn action_merge_pr(v: &Json) -> ActionMergePrWire {
    ActionMergePrWire {
        number: number(v, "number"),
        url: text(v, "url"),
    }
}

pub fn action_checks(v: &Json) -> ActionChecksWire {
    ActionChecksWire {
        state: text(v, "state"),
        passed: number(v, "passed"),
        failed: number(v, "failed"),
        pending: number(v, "pending"),
    }
}

pub fn action_result(v: &Json) -> ActionResultWire {
    ActionResultWire {
        url: text(v, "url"),
        number: number(v, "number"),
        sha: text(v, "sha"),
        comment_id: number(v, "commentId"),
    }
}

pub fn action_error(v: &Json) -> ActionErrorWire {
    ActionErrorWire {
        code: text(v, "code"),
        message: text(v, "message"),
    }
}

pub fn action(v: &Json) -> Option<ActionWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(ActionWire {
        id,
        kind: text(v, "type"),
        status: text(v, "status"),
        repo: text(v, "repo"),
        target: v.get("target").filter(|t| t.is_object()).map(action_target).unwrap_or_default(),
        title: text(v, "title"),
        body: text(v, "body"),
        merge: v.get("merge").filter(|m| m.is_object()).map(action_merge).unwrap_or_default(),
        result: v.get("result").filter(|r| r.is_object()).map(action_result).unwrap_or_default(),
        acted_as: text(v, "actedAs"),
        error: v.get("error").filter(|e| e.is_object()).map(action_error).unwrap_or_default(),
        created_at: text(v, "createdAt"),
        decided_at: text(v, "decidedAt"),
        client_error: String::new(),
    })
}

pub fn actions(body: &Json) -> Vec<ActionWire> {
    body.as_array().map(|items| items.iter().filter_map(action).collect()).unwrap_or_default()
}

pub fn pending_action(v: &Json) -> Option<ActionWire> {
    let id = text(v, "actionId");
    if id.is_empty() {
        return None;
    }
    Some(ActionWire {
        id,
        kind: text(v, "actionType"),
        status: "PENDING".into(),
        repo: text(v, "repo"),
        target: v.get("target").filter(|t| t.is_object()).map(action_target).unwrap_or_default(),
        title: text(v, "title"),
        ..ActionWire::default()
    })
}

pub fn publish(v: &Json) -> Option<PublishWire> {
    let id = text(v, "id");
    if id.is_empty() {
        return None;
    }
    Some(PublishWire {
        id,
        status: text(v, "status"),
        repo: text(v, "repo"),
        branch: text(v, "branch"),
        base_branch: text(v, "baseBranch"),
        commit_sha: text(v, "commitSha"),
        title: text(v, "title"),
        summary: text(v, "summary"),
        files: publish_files(v.get("files")),
        totals: publish_totals(v.get("totals")),
        diff: text(v, "diff"),
        diff_truncated: flag(v, "diffTruncated"),
        pull_request: v.get("pullRequest").filter(|p| p.is_object()).map(pull_request).unwrap_or_default(),
        published_as: text(v, "publishedAs"),
        error: v.get("error").filter(|e| e.is_object()).map(publish_error).unwrap_or_default(),
        created_at: text(v, "createdAt"),
        published_at: text(v, "publishedAt"),
    })
}
