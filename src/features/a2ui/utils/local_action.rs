use crate::features::a2ui::constants::APPLY_LABELS;
use crate::features::a2ui::types::{DiffLine, NodeKind, PushDocument, Surface};
use crate::shared::api::contract::A2uiResultActionId;
use crate::shared::utils::catalog::catalog_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalAction {
    OpenReview { document_id: String },
    Share { document_id: String },
    ResultAction { id: A2uiResultActionId },
    OpenPlan,
    Change { option_id: String },
    OpenPosting { posting_id: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LocalEffect {
    OpenReview { lines: Vec<DiffLine> },
    OpenDocument { document_id: String },
    Share { document_id: String, name: Option<String> },
    OpenPlan,
    OpenPosting { posting_id: String },
    Change { label: String },
    Convert { document_id: String },
    Send { text: String },
    None,
}

impl LocalEffect {
    pub fn type_name(&self) -> &'static str {
        match self {
            LocalEffect::OpenReview { .. } => "openReview",
            LocalEffect::OpenDocument { .. } => "openDocument",
            LocalEffect::Share { .. } => "share",
            LocalEffect::OpenPlan => "openPlan",
            LocalEffect::OpenPosting { .. } => "openPosting",
            LocalEffect::Change { .. } => "change",
            LocalEffect::Convert { .. } => "convert",
            LocalEffect::Send { .. } => "send",
            LocalEffect::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalContext {
    pub busy: bool,
    pub newest_result_surface_id: Option<String>,
}

fn document_of(surface: &Surface) -> Option<&PushDocument> {
    surface.root.walk().into_iter().find_map(|n| match &n.kind {
        NodeKind::PushDocument(doc) => Some(doc),
        _ => None,
    })
}

fn diff_lines(surface: &Surface, document_id: &str) -> Option<Vec<DiffLine>> {
    surface.root.walk().into_iter().find_map(|n| match &n.kind {
        NodeKind::PushDiff(diff) if diff.document_id.as_deref() == Some(document_id) => Some(diff.lines.clone()),
        _ => None,
    })
}

fn option_label(surface: &Surface, option_id: &str) -> Option<String> {
    surface.root.walk().into_iter().find_map(|n| match &n.kind {
        NodeKind::PushChoice(choice) => choice
            .questions
            .iter()
            .flat_map(|q| &q.choices)
            .find(|c| c.id == option_id)
            .map(|c| c.label.clone()),
        _ => None,
    })
}

pub fn apply_company(label: Option<&str>) -> Option<String> {
    let label = label?;
    APPLY_LABELS
        .iter()
        .find_map(|(prefix, suffix)| label.strip_prefix(prefix)?.strip_suffix(suffix))
        .filter(|company| !company.is_empty())
        .map(str::to_string)
}

pub fn apply_button(language: &str, label: &str) -> String {
    match apply_company(Some(label)) {
        Some(company) => catalog_text(language, "a2ui.apply.button", &[("company", &company)]),
        None => catalog_text(language, "a2ui.apply.buttonPlain", &[]),
    }
}

pub fn apply_text(language: &str, company: Option<&str>) -> String {
    match company.filter(|c| !c.is_empty()) {
        Some(company) => catalog_text(language, "a2ui.apply.to", &[("company", company)]),
        None => catalog_text(language, "a2ui.apply.plain", &[]),
    }
}

fn result_effect(language: &str, surface: &Surface, id: A2uiResultActionId, ctx: &LocalContext) -> LocalEffect {
    let doc = document_of(surface);
    let document_id = doc.and_then(|d| d.document_id.clone()).filter(|d| !d.is_empty());
    match id {
        A2uiResultActionId::Apply if ctx.busy => LocalEffect::None,
        A2uiResultActionId::Apply => {
            let label = doc
                .and_then(|d| d.actions.iter().find(|a| a.id == A2uiResultActionId::Apply))
                .map(|a| a.label.as_str());
            LocalEffect::Send {
                text: apply_text(language, apply_company(label).as_deref()),
            }
        }
        A2uiResultActionId::Convert => document_id.map_or(LocalEffect::None, |document_id| LocalEffect::Convert { document_id }),
        A2uiResultActionId::View => document_id.map_or(LocalEffect::None, |document_id| LocalEffect::OpenDocument { document_id }),
        A2uiResultActionId::RetrySave => {
            if !ctx.busy && ctx.newest_result_surface_id.as_deref() == Some(surface.surface_id.as_str()) {
                LocalEffect::Send {
                    text: catalog_text(language, "a2ui.saveRetry", &[]),
                }
            } else {
                LocalEffect::None
            }
        }
    }
}

pub fn local_effect(language: &str, surface: &Surface, action: &LocalAction, ctx: &LocalContext) -> LocalEffect {
    match action {
        LocalAction::OpenReview { document_id } => match diff_lines(surface, document_id) {
            Some(lines) => LocalEffect::OpenReview { lines },
            None => LocalEffect::OpenDocument {
                document_id: document_id.clone(),
            },
        },
        LocalAction::Share { document_id } => LocalEffect::Share {
            document_id: document_id.clone(),
            name: document_of(surface).map(|d| d.name.clone()),
        },
        LocalAction::OpenPlan => LocalEffect::OpenPlan,
        LocalAction::OpenPosting { posting_id } => LocalEffect::OpenPosting {
            posting_id: posting_id.clone(),
        },
        LocalAction::Change { option_id } => match option_label(surface, option_id).filter(|l| !l.is_empty()) {
            Some(label) => LocalEffect::Change { label },
            None => LocalEffect::None,
        },
        LocalAction::ResultAction { id } => result_effect(language, surface, *id, ctx),
    }
}
