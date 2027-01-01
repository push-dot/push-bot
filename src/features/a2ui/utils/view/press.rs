use super::super::answer::{respond, selection_path, ChoiceInput, ChoiceOutcome};
use super::super::local_action::{local_effect, LocalAction, LocalEffect};
use super::super::model::{path_of, read_pointer, resolve_json, write_pointer};
use super::{EditKind, EffectView, ModelEdit, PressKind, PressView, ViewContext};
use crate::features::a2ui::constants::{LOCAL_NAMES, LOCAL_PATH};
use crate::features::a2ui::types::{ButtonAction, Dyn, PushChoice};
use crate::shared::api::contract::{A2uiAnswerContext, A2uiResultActionId};
use crate::shared::utils::number::js_number;
use serde_json::Value as Json;

pub fn field_name(label: &str, placeholder: &str) -> String {
    if label.is_empty() { placeholder } else { label }.to_string()
}

pub fn ignore_press() -> PressView {
    PressView {
        kind: PressKind::Ignore,
        option_id: String::new(),
        option_ids: vec![],
        edits: vec![],
        effect: EffectView {
            effect_type: "none".into(),
            ..EffectView::default()
        },
    }
}

pub(super) fn json_edit(path: &str, value: Option<&Json>) -> ModelEdit {
    ModelEdit {
        path: path.into(),
        kind: EditKind::Json,
        value: value.unwrap_or(&Json::Null).to_string(),
    }
}

fn read_edit(edit: &ModelEdit) -> Option<Json> {
    match edit.kind {
        EditKind::String => Some(Json::String(edit.value.clone())),
        EditKind::Boolean => Some(Json::Bool(edit.value == "true")),
        EditKind::Number => {
            let n = js_number(&edit.value);
            n.is_finite().then(|| crate::shared::utils::number::json_number(n))
        }
        EditKind::Json => serde_json::from_str(&edit.value).ok(),
    }
}

pub fn apply_edits(model: &Json, edits: &[ModelEdit]) -> Json {
    edits.iter().fold(model.clone(), |m, edit| match read_edit(edit) {
        Some(value) if edit.path.starts_with('/') => write_pointer(&m, &edit.path, Some(&value)),
        _ => m,
    })
}

pub(super) fn input_path<T>(value: Option<&Dyn<T>>, id: &str) -> String {
    path_of(value, &format!("{LOCAL_PATH}/{id}"))
}

pub(super) fn input_value<T: Clone + Into<Json>>(value: Option<&Dyn<T>>, id: &str, model: &Json) -> Option<Json> {
    match value {
        Some(Dyn::Bind(path)) => read_pointer(model, path).cloned(),
        _ => read_pointer(model, &input_path(value, id))
            .filter(|v| !v.is_null())
            .cloned()
            .or_else(|| match value {
                Some(Dyn::Lit(lit)) => Some(lit.clone().into()),
                _ => None,
            }),
    }
}

fn effect_view(effect: &LocalEffect) -> EffectView {
    let mut view = EffectView {
        effect_type: effect.type_name().into(),
        ..EffectView::default()
    };
    match effect {
        LocalEffect::OpenReview { lines } => view.lines = lines.clone(),
        LocalEffect::OpenDocument { document_id } | LocalEffect::Convert { document_id } => view.document_id = document_id.clone(),
        LocalEffect::Share { document_id, name } => {
            view.document_id = document_id.clone();
            view.name = name.clone().unwrap_or_default();
        }
        LocalEffect::OpenPosting { posting_id } => view.posting_id = posting_id.clone(),
        LocalEffect::Change { label } => view.text = label.clone(),
        LocalEffect::Send { text } => view.text = text.clone(),
        LocalEffect::OpenPlan | LocalEffect::None => {}
    }
    view
}

pub(in crate::features::a2ui::utils) fn local_press(ctx: &ViewContext, action: LocalAction) -> PressView {
    match local_effect(&ctx.language, ctx.surface, &action, &ctx.local) {
        LocalEffect::None => ignore_press(),
        effect => PressView {
            kind: PressKind::Local,
            effect: effect_view(&effect),
            ..ignore_press()
        },
    }
}

fn answer_press(body: A2uiAnswerContext) -> PressView {
    PressView {
        kind: PressKind::Answer,
        option_id: body.option_id,
        option_ids: body.option_ids.unwrap_or_default(),
        ..ignore_press()
    }
}

pub(in crate::features::a2ui::utils) fn choice_press(ctx: &ViewContext, choice: &PushChoice, input: ChoiceInput) -> PressView {
    match respond(choice, &ctx.model, ctx.interactive, &input) {
        ChoiceOutcome::Answer(body) => answer_press(body),
        ChoiceOutcome::Select(model) => {
            let path = selection_path(choice);
            PressView {
                kind: PressKind::Select,
                edits: vec![json_edit(&path, read_pointer(&model, &path))],
                ..ignore_press()
            }
        }
        ChoiceOutcome::Ignore => ignore_press(),
    }
}

fn string_in(context: &[(String, Option<Json>)], key: &str) -> Option<String> {
    context
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| v.as_ref()?.as_str().map(str::to_string))
}

fn to_local_action(name: &str, context: &[(String, Option<Json>)]) -> Option<LocalAction> {
    let present = |key: &str| string_in(context, key).filter(|s| !s.is_empty());
    match name {
        "open_review" => present("documentId").map(|document_id| LocalAction::OpenReview { document_id }),
        "share" => present("documentId").map(|document_id| LocalAction::Share { document_id }),
        "result_action" => string_in(context, "id")
            .and_then(|id| A2uiResultActionId::of(&id))
            .map(|id| LocalAction::ResultAction { id }),
        "open_plan" => Some(LocalAction::OpenPlan),
        "change" => present("optionId").map(|option_id| LocalAction::Change { option_id }),
        "open_posting" => present("postingId").map(|posting_id| LocalAction::OpenPosting { posting_id }),
        _ => None,
    }
}

pub(super) fn button_press(ctx: &ViewContext, action: &ButtonAction) -> PressView {
    let context: Vec<(String, Option<Json>)> = action.context.iter().map(|(k, v)| (k.clone(), resolve_json(v, &ctx.model))).collect();
    if action.name == "answer" {
        let option_id = string_in(&context, "optionId").filter(|id| !id.is_empty());
        let option_ids: Option<Vec<String>> = context.iter().find(|(k, _)| k == "optionIds").and_then(|(_, v)| {
            v.as_ref()?
                .as_array()
                .map(|ids| ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect())
        });
        let Some(option_id) = option_id.filter(|_| ctx.interactive) else {
            return ignore_press();
        };
        return answer_press(A2uiAnswerContext {
            option_id,
            option_ids: option_ids.filter(|ids| !ids.is_empty()),
        });
    }
    let local = if LOCAL_NAMES.contains(&action.name.as_str()) {
        to_local_action(&action.name, &context)
    } else {
        None
    };
    local.map_or_else(ignore_press, |local| local_press(ctx, local))
}
