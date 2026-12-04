use serde_json::{json, Map, Value as Json};

use super::model::{path_of, read_pointer, resolve_boolean, resolve_strings, selection_of, write_pointer};
use crate::shared::api::contract::A2uiAnswerContext;
use crate::shared::utils::text::encode_uri_component;
use crate::features::a2ui::constants::{MODEL_SELECTED, SUBMIT_OPTION_ID};
use crate::features::a2ui::types::{ChoiceQuestion, Dyn, NodeKind, PushChoice, Selection, Surface};

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceState {
    pub open: bool,
    pub picked: Vec<String>,
    pub selected: Selection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceInput {
    Tap { question_id: String, option_id: String },
    Submit,
    Secondary,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChoiceOutcome {
    Answer(A2uiAnswerContext),
    Select(Json),
    Ignore,
}

pub fn find_choice(surface: &Surface) -> Option<&PushChoice> {
    surface.root.walk().into_iter().find_map(|n| match &n.kind {
        NodeKind::PushChoice(choice) => Some(choice),
        _ => None,
    })
}

pub fn is_open_card(surface: &Surface) -> bool {
    find_choice(surface).is_some_and(|choice| choice_state(choice, &surface.model).open)
}

pub fn selection_path(choice: &PushChoice) -> String {
    path_of(choice.selected.as_ref(), MODEL_SELECTED)
}

pub fn choice_state(choice: &PushChoice, model: &Json) -> ChoiceState {
    let stored = read_pointer(model, &selection_path(choice)).and_then(selection_of);
    let literal = match &choice.selected {
        Some(Dyn::Lit(selected)) => Some(selected.clone()),
        _ => None,
    };
    ChoiceState {
        open: resolve_boolean(Some(&choice.open), model) == Some(true),
        picked: resolve_strings(Some(&choice.picked), model).unwrap_or_default(),
        selected: stored.or(literal).unwrap_or_default(),
    }
}

fn pick_body(ids: &[String]) -> Option<A2uiAnswerContext> {
    let first = ids.first()?;
    Some(A2uiAnswerContext {
        option_id: first.clone(),
        option_ids: (ids.len() > 1).then(|| ids.to_vec()),
    })
}

fn submit_body(ids: &[String]) -> A2uiAnswerContext {
    A2uiAnswerContext {
        option_id: SUBMIT_OPTION_ID.into(),
        option_ids: Some(std::iter::once(SUBMIT_OPTION_ID.to_string()).chain(ids.iter().cloned()).collect()),
    }
}

fn in_choice_order(question: &ChoiceQuestion, ids: &[String]) -> Vec<String> {
    question.choices.iter().map(|c| c.id.clone()).filter(|id| ids.contains(id)).collect()
}

pub fn answer_ids(choice: &PushChoice, selected: &Selection) -> Vec<String> {
    choice
        .questions
        .iter()
        .filter(|q| q.answerable)
        .flat_map(|q| in_choice_order(q, selected.get(&q.id).map(Vec::as_slice).unwrap_or_default()))
        .collect()
}

pub fn submit_label(choice: &PushChoice, selected: &Selection) -> String {
    if let Some(labels) = choice.submit.as_ref().map(|s| &s.labels) {
        for q in &choice.questions {
            let id = if q.multiple { None } else { selected.get(&q.id).and_then(|ids| ids.first()) };
            if let Some(label) = id.and_then(|id| labels.get(id)) {
                return label.clone();
            }
        }
    }
    choice.submit.as_ref().map(|s| s.label.clone()).unwrap_or_default()
}

pub fn can_submit(choice: &PushChoice, selected: &Selection) -> bool {
    choice.answer == "submit" || !answer_ids(choice, selected).is_empty()
}

fn answer(body: Option<A2uiAnswerContext>) -> ChoiceOutcome {
    body.map_or(ChoiceOutcome::Ignore, ChoiceOutcome::Answer)
}

fn selection_json(selected: &Selection) -> Json {
    Json::Object(selected.iter().map(|(k, ids)| (k.clone(), json!(ids))).collect())
}

fn tap(choice: &PushChoice, state: &ChoiceState, model: &Json, question_id: &str, option_id: &str) -> ChoiceOutcome {
    let Some(question) = choice.questions.iter().find(|q| q.id == question_id) else {
        return ChoiceOutcome::Ignore;
    };
    let Some(option) = question.choices.iter().find(|c| c.id == option_id) else {
        return ChoiceOutcome::Ignore;
    };
    if choice.form == "buttons" {
        return answer(pick_body(&[option.id.clone()]));
    }
    if !question.answerable || option.change {
        return ChoiceOutcome::Ignore;
    }
    if !question.multiple && choice.submit.is_none() && choice.questions.len() == 1 {
        return answer(pick_body(&[option.id.clone()]));
    }
    let current = state.selected.get(&question.id).cloned().unwrap_or_default();
    let next = if question.multiple {
        let toggled: Vec<String> = if current.contains(&option.id) {
            current.into_iter().filter(|id| *id != option.id).collect()
        } else {
            current.into_iter().chain([option.id.clone()]).collect()
        };
        in_choice_order(question, &toggled)
    } else {
        vec![option.id.clone()]
    };
    let mut selected = state.selected.clone();
    selected.insert(question.id.clone(), next);
    ChoiceOutcome::Select(write_pointer(model, &selection_path(choice), Some(&selection_json(&selected))))
}

pub fn respond(choice: &PushChoice, model: &Json, interactive: bool, input: &ChoiceInput) -> ChoiceOutcome {
    let state = choice_state(choice, model);
    if !interactive || !state.open {
        return ChoiceOutcome::Ignore;
    }
    match input {
        ChoiceInput::Tap { question_id, option_id } => tap(choice, &state, model, question_id, option_id),
        ChoiceInput::Submit => {
            let ids = answer_ids(choice, &state.selected);
            answer(if choice.answer == "submit" {
                Some(submit_body(&ids))
            } else {
                pick_body(&ids)
            })
        }
        ChoiceInput::Secondary => answer(choice.secondary.as_ref().and_then(|s| pick_body(&[s.id.clone()]))),
    }
}

pub fn approval_path(bot_id: &str, card_id: &str) -> String {
    format!("bots/{}/approvals/{}", encode_uri_component(bot_id), encode_uri_component(card_id))
}

pub fn answer_body(option_id: &str, option_ids: &[String]) -> A2uiAnswerContext {
    A2uiAnswerContext {
        option_id: option_id.into(),
        option_ids: (!option_ids.is_empty()).then(|| option_ids.to_vec()),
    }
}

pub fn with_model(messages: &[Json], surface_id: &str, values: &[(&str, Json)]) -> Vec<Json> {
    let version = messages.first().and_then(Json::as_object).and_then(|m| m.get("version")).cloned();
    let patches = values.iter().map(|(key, value)| {
        let mut message = Map::new();
        if let Some(version) = &version {
            message.insert("version".into(), version.clone());
        }
        message.insert(
            "updateDataModel".into(),
            json!({ "surfaceId": surface_id, "path": format!("/{key}"), "value": value }),
        );
        Json::Object(message)
    });
    messages.iter().cloned().chain(patches).collect()
}
