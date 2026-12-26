use std::collections::HashSet;

use serde_json::{json, Value as Json};
use url::Url;

use super::answer::{can_submit, choice_state, respond, selection_path, submit_label, ChoiceInput, ChoiceOutcome};
use super::local_action::{apply_button, local_effect, LocalAction, LocalContext, LocalEffect};
use super::model::{path_of, read_pointer, resolve_boolean, resolve_json, resolve_string, resolve_todo_items, write_pointer};
use super::parse::parse_frame;
use crate::features::a2ui::constants::{CONTAINER_TYPES, DISTRIBUTED, ICONS, LOCAL_NAMES, LOCAL_PATH, MAX_DEPTH, MEDIA_ORIGINS, MINUS_SIGN, UNKNOWN_ICON};
use crate::features::a2ui::types::{ButtonAction, ChoiceOption, DiffLine, Dyn, Node, NodeKind, PushChoice, Surface};
use crate::shared::api::contract::{A2uiAnswerContext, A2uiKind, A2uiResultActionId};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::{js_number, to_fixed};
use crate::shared::utils::text::keep_hangul_words;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    String,
    Number,
    Boolean,
    Json,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEdit {
    pub path: String,
    pub kind: EditKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectView {
    pub effect_type: String,
    pub document_id: String,
    pub posting_id: String,
    pub text: String,
    pub name: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressKind {
    Answer,
    Select,
    Local,
    Ignore,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PressView {
    pub kind: PressKind,
    pub option_id: String,
    pub option_ids: Vec<String>,
    pub edits: Vec<ModelEdit>,
    pub effect: EffectView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutView {
    pub direction: String,
    pub justify: String,
    pub align: String,
    pub gap: f64,
    pub scroll: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextView {
    pub text: String,
    pub style: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaView {
    pub url: String,
    pub description: String,
    pub fit: String,
    pub variant: String,
    pub poster: String,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ButtonView {
    pub variant: String,
    pub label: String,
    pub press: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldView {
    pub label: String,
    pub name: String,
    pub value: String,
    pub placeholder: String,
    pub field_type: String,
    pub multiline: bool,
    pub min: String,
    pub max: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckView {
    pub label: String,
    pub value: bool,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickerOptionView {
    pub label: String,
    pub value: String,
    pub on: bool,
    pub press: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickerView {
    pub label: String,
    pub multiple: bool,
    pub chips: bool,
    pub options: Vec<PickerOptionView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliderView {
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub value: f64,
    pub step: f64,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OptionView {
    pub id: String,
    pub label: String,
    pub desc: String,
    pub recommended: bool,
    pub change: bool,
    pub on: bool,
    pub dim: bool,
    pub primary: bool,
    pub press: PressView,
    pub change_press: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuestionView {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub options: Vec<OptionView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FooterButtonView {
    pub label: String,
    pub enabled: bool,
    pub press: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceView {
    pub form: String,
    pub open: bool,
    pub live: bool,
    pub answered: String,
    pub picked_label: String,
    pub questions: Vec<QuestionView>,
    pub buttons: Vec<OptionView>,
    pub secondary: Vec<FooterButtonView>,
    pub submit: Vec<FooterButtonView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TodoItemView {
    pub text: String,
    pub state: String,
    pub n: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffLineView {
    pub sign: String,
    pub mark: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffView {
    pub caption: String,
    pub title: String,
    pub lines: Vec<DiffLineView>,
    pub review: Vec<PressView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanRowView {
    pub tag: String,
    pub tone: String,
    pub label: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanView {
    pub caption: String,
    pub title: String,
    pub rows: Vec<PlanRowView>,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarView {
    pub label: String,
    pub percent: f64,
    pub number: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FitView {
    pub score: String,
    pub sentence: String,
    pub summary: String,
    pub locked: bool,
    pub bars: Vec<BarView>,
    pub rounds: Vec<String>,
    pub missing: String,
    pub upgrade: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocumentActionView {
    pub label: String,
    pub primary: bool,
    pub press: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocumentView {
    pub status: String,
    pub title: String,
    pub lines: Vec<String>,
    pub name: String,
    pub meta: String,
    pub open: Vec<PressView>,
    pub share: Vec<PressView>,
    pub actions: Vec<DocumentActionView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JobView {
    pub company: String,
    pub title: String,
    pub meta: String,
    pub image_url: String,
    pub initial: String,
    pub bookmarked: bool,
    pub press: PressView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnsupportedView {
    pub component: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeView {
    pub id: String,
    pub node_type: String,
    pub children: Vec<String>,
    pub grow: bool,
    pub layout: Vec<LayoutView>,
    pub text: Vec<TextView>,
    pub media: Vec<MediaView>,
    pub tabs: Vec<String>,
    pub button: Vec<ButtonView>,
    pub field: Vec<FieldView>,
    pub check: Vec<CheckView>,
    pub picker: Vec<PickerView>,
    pub slider: Vec<SliderView>,
    pub choice: Vec<ChoiceView>,
    pub todo: Vec<TodoItemView>,
    pub diff: Vec<DiffView>,
    pub plan: Vec<PlanView>,
    pub fit: Vec<FitView>,
    pub document: Vec<DocumentView>,
    pub job: Vec<JobView>,
    pub unsupported: Vec<UnsupportedView>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfaceView {
    pub ok: bool,
    pub reason: String,
    pub surface_id: String,
    pub kind: String,
    pub root: String,
    pub nodes: Vec<NodeView>,
}

pub struct ViewContext<'a> {
    pub surface: &'a Surface,
    pub model: Json,
    pub interactive: bool,
    pub local: LocalContext,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardInput {
    pub surface_id: String,
    pub kind: String,
    pub messages: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewInput {
    pub card: CardInput,
    pub edits: Vec<ModelEdit>,
    pub interactive: bool,
    pub busy: bool,
    pub newest_result: String,
    pub language: String,
}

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

fn json_edit(path: &str, value: Option<&Json>) -> ModelEdit {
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

fn input_path<T>(value: Option<&Dyn<T>>, id: &str) -> String {
    path_of(value, &format!("{LOCAL_PATH}/{id}"))
}

fn input_value<T: Clone + Into<Json>>(value: Option<&Dyn<T>>, id: &str, model: &Json) -> Option<Json> {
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

fn local_press(ctx: &ViewContext, action: LocalAction) -> PressView {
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

fn choice_press(ctx: &ViewContext, choice: &PushChoice, input: ChoiceInput) -> PressView {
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

fn button_press(ctx: &ViewContext, action: &ButtonAction) -> PressView {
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

fn icon_name(language: &str, name: &str) -> String {
    match name {
        "accountCircle" => catalog_text(language, "a2ui.icon.accountCircle", &[]),
        "add" => catalog_text(language, "a2ui.icon.add", &[]),
        "arrowBack" => catalog_text(language, "a2ui.icon.arrowBack", &[]),
        "arrowForward" => catalog_text(language, "a2ui.icon.arrowForward", &[]),
        "arrowUpward" => catalog_text(language, "a2ui.icon.arrowUpward", &[]),
        "arrowDownward" => catalog_text(language, "a2ui.icon.arrowDownward", &[]),
        "attachFile" => catalog_text(language, "a2ui.icon.attachFile", &[]),
        "calendarToday" => catalog_text(language, "a2ui.icon.calendarToday", &[]),
        "call" => catalog_text(language, "a2ui.icon.call", &[]),
        "camera" => catalog_text(language, "a2ui.icon.camera", &[]),
        "check" => catalog_text(language, "a2ui.icon.check", &[]),
        "close" => catalog_text(language, "a2ui.icon.close", &[]),
        "delete" => catalog_text(language, "a2ui.icon.delete", &[]),
        "download" => catalog_text(language, "a2ui.icon.download", &[]),
        "edit" => catalog_text(language, "a2ui.icon.edit", &[]),
        "event" => catalog_text(language, "a2ui.icon.event", &[]),
        "error" => catalog_text(language, "a2ui.icon.error", &[]),
        "favorite" => catalog_text(language, "a2ui.icon.favorite", &[]),
        "favoriteOff" => catalog_text(language, "a2ui.icon.favoriteOff", &[]),
        "folder" => catalog_text(language, "a2ui.icon.folder", &[]),
        "help" => catalog_text(language, "a2ui.icon.help", &[]),
        "home" => catalog_text(language, "a2ui.icon.home", &[]),
        "info" => catalog_text(language, "a2ui.icon.info", &[]),
        "locationOn" => catalog_text(language, "a2ui.icon.locationOn", &[]),
        "lock" => catalog_text(language, "a2ui.icon.lock", &[]),
        "lockOpen" => catalog_text(language, "a2ui.icon.lockOpen", &[]),
        "mail" => catalog_text(language, "a2ui.icon.mail", &[]),
        "menu" => catalog_text(language, "a2ui.icon.menu", &[]),
        "moreVert" => catalog_text(language, "a2ui.icon.moreVert", &[]),
        "moreHoriz" => catalog_text(language, "a2ui.icon.moreHoriz", &[]),
        "notifications" => catalog_text(language, "a2ui.icon.notifications", &[]),
        "notificationsOff" => catalog_text(language, "a2ui.icon.notificationsOff", &[]),
        "pause" => catalog_text(language, "a2ui.icon.pause", &[]),
        "payment" => catalog_text(language, "a2ui.icon.payment", &[]),
        "person" => catalog_text(language, "a2ui.icon.person", &[]),
        "phone" => catalog_text(language, "a2ui.icon.phone", &[]),
        "photo" => catalog_text(language, "a2ui.icon.photo", &[]),
        "play" => catalog_text(language, "a2ui.icon.play", &[]),
        "print" => catalog_text(language, "a2ui.icon.print", &[]),
        "priorityHigh" => catalog_text(language, "a2ui.icon.priorityHigh", &[]),
        "refresh" => catalog_text(language, "a2ui.icon.refresh", &[]),
        "search" => catalog_text(language, "a2ui.icon.search", &[]),
        "send" => catalog_text(language, "a2ui.icon.send", &[]),
        "settings" => catalog_text(language, "a2ui.icon.settings", &[]),
        "share" => catalog_text(language, "a2ui.icon.share", &[]),
        "shoppingCart" => catalog_text(language, "a2ui.icon.shoppingCart", &[]),
        "star" => catalog_text(language, "a2ui.icon.star", &[]),
        "starOff" => catalog_text(language, "a2ui.icon.starOff", &[]),
        "stop" => catalog_text(language, "a2ui.icon.stop", &[]),
        "upload" => catalog_text(language, "a2ui.icon.upload", &[]),
        "visibility" => catalog_text(language, "a2ui.icon.visibility", &[]),
        "visibilityOff" => catalog_text(language, "a2ui.icon.visibilityOff", &[]),
        "warning" => catalog_text(language, "a2ui.icon.warning", &[]),
        _ => name.into(),
    }
}

fn icon_symbol(name: &str) -> String {
    let symbol = ICONS.iter().find(|(key, _)| *key == name).map(|(_, symbol)| *symbol);
    format!("symbol:sf/{}", symbol.unwrap_or(if name.is_empty() { UNKNOWN_ICON } else { name }))
}

fn str_of(value: Option<&Dyn<String>>, model: &Json) -> String {
    resolve_string(value, model).unwrap_or_default()
}

fn label_of(language: &str, node: &Node, model: &Json) -> String {
    node.walk()
        .into_iter()
        .map(|n| match &n.kind {
            NodeKind::Text { text, .. } => str_of(Some(text), model),
            NodeKind::Image { description, .. } => str_of(description.as_ref(), model),
            NodeKind::Icon { name } => icon_name(language, &str_of(Some(name), model)),
            _ => String::new(),
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn css_justify(justify: &str) -> &'static str {
    match justify {
        "center" => "center",
        "end" => "flex-end",
        "spaceBetween" => "space-between",
        "spaceAround" => "space-around",
        "spaceEvenly" => "space-evenly",
        _ => "flex-start",
    }
}

fn css_align(align: &str) -> &'static str {
    match align {
        "start" => "flex-start",
        "center" => "center",
        "end" => "flex-end",
        _ => "stretch",
    }
}

fn layout(direction: &str, justify: Option<&str>, align: Option<&str>) -> LayoutView {
    let justify = justify.unwrap_or("start");
    LayoutView {
        direction: direction.into(),
        justify: css_justify(justify).into(),
        align: css_align(align.unwrap_or("stretch")).into(),
        gap: if DISTRIBUTED.contains(&justify) { 0.0 } else { 8.0 },
        scroll: false,
    }
}

fn trusted(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| MEDIA_ORIGINS.contains(&u.origin().ascii_serialization().as_str()))
}

fn remote(media: MediaView) -> Vec<MediaView> {
    if !trusted(&media.url) {
        return vec![];
    }
    let poster = if trusted(&media.poster) { media.poster.clone() } else { String::new() };
    vec![MediaView { poster, ..media }]
}

fn date_type(date: bool, time: bool) -> &'static str {
    match (date, time) {
        (true, true) => "datetime-local",
        (false, true) => "time",
        _ => "date",
    }
}

fn fit_examples(language: &str) -> [(String, f64); 3] {
    [
        (catalog_text(language, "a2ui.fit.skill", &[]), 8.0),
        (catalog_text(language, "a2ui.fit.experience", &[]), 6.5),
        (catalog_text(language, "a2ui.fit.domain", &[]), 5.0),
    ]
}

fn date_field_name(language: &str, kind: &str) -> String {
    match kind {
        "time" => catalog_text(language, "a2ui.date.time", &[]),
        "datetime-local" => catalog_text(language, "a2ui.date.datetime", &[]),
        _ => catalog_text(language, "a2ui.date.date", &[]),
    }
}

fn field_type(variant: &str) -> &'static str {
    match variant {
        "number" => "number",
        "obscured" => "password",
        _ => "text",
    }
}

fn option_view(ctx: &ViewContext, choice: &PushChoice, question_id: &str, c: &ChoiceOption) -> OptionView {
    let state = choice_state(choice, &ctx.model);
    let on = if state.open {
        state.selected.get(question_id).is_some_and(|ids| ids.contains(&c.id))
    } else {
        state.picked.contains(&c.id)
    };
    let tap = ChoiceInput::Tap {
        question_id: question_id.into(),
        option_id: c.id.clone(),
    };
    OptionView {
        id: c.id.clone(),
        label: c.label.clone(),
        desc: c.desc.clone().unwrap_or_default(),
        recommended: c.recommended,
        change: c.change,
        on,
        dim: !state.open && !on,
        primary: false,
        press: choice_press(ctx, choice, tap),
        change_press: if c.change && state.open && ctx.interactive {
            local_press(ctx, LocalAction::Change { option_id: c.id.clone() })
        } else {
            ignore_press()
        },
    }
}

fn choice_view(ctx: &ViewContext, choice: &PushChoice) -> ChoiceView {
    let state = choice_state(choice, &ctx.model);
    let live = state.open && ctx.interactive;
    let buttons = match choice.questions.first() {
        Some(first) if choice.form == "buttons" => first
            .choices
            .iter()
            .take(2)
            .enumerate()
            .map(|(i, c)| OptionView {
                primary: i == 1,
                dim: !live,
                ..option_view(ctx, choice, &first.id, c)
            })
            .collect(),
        _ => vec![],
    };
    let show_submit = choice.submit.is_some() || choice.questions.last().is_some_and(|q| q.multiple);
    let picked = if choice.form == "buttons" {
        state.picked.first().cloned().unwrap_or_default()
    } else {
        String::new()
    };
    let picked_label = choice
        .questions
        .iter()
        .flat_map(|q| q.choices.iter())
        .find(|c| c.id == picked)
        .map(|c| c.label.clone())
        .unwrap_or_default();
    let answered = if choice.form != "buttons" || state.open {
        String::new()
    } else if picked == "approve" {
        "approved".into()
    } else if picked == "reject" {
        "closed".into()
    } else if !picked.is_empty() && !picked_label.is_empty() {
        "picked".into()
    } else {
        "resolved".into()
    };
    let picked_label = match answered.as_str() {
        "approved" | "closed" => choice
            .questions
            .iter()
            .flat_map(|q| q.choices.iter())
            .find(|c| c.id == "approve" && ctx.surface.kind == A2uiKind::Approval)
            .map(|c| c.label.clone())
            .unwrap_or_default(),
        _ => picked_label,
    };
    ChoiceView {
        form: choice.form.clone(),
        open: state.open,
        live,
        answered,
        picked_label,
        questions: choice
            .questions
            .iter()
            .map(|q| QuestionView {
                id: q.id.clone(),
                title: q.title.clone().unwrap_or_default(),
                detail: q.detail.clone().unwrap_or_default(),
                options: q.choices.iter().map(|c| option_view(ctx, choice, &q.id, c)).collect(),
            })
            .collect(),
        buttons,
        secondary: choice
            .secondary
            .iter()
            .map(|s| FooterButtonView {
                label: s.label.clone(),
                enabled: live,
                press: choice_press(ctx, choice, ChoiceInput::Secondary),
            })
            .collect(),
        submit: if show_submit {
            vec![FooterButtonView {
                label: submit_label(choice, &state.selected),
                enabled: live && can_submit(choice, &state.selected),
                press: choice_press(ctx, choice, ChoiceInput::Submit),
            }]
        } else {
            vec![]
        },
    }
}

fn bar(label: &str, score: f64, numbers: bool) -> BarView {
    BarView {
        label: label.into(),
        percent: (score / 10.0).clamp(0.0, 1.0) * 100.0,
        number: if numbers { to_fixed(score, 1) } else { String::new() },
    }
}

fn payload(node: &Node, ctx: &ViewContext, view: &mut NodeView) {
    let model = &ctx.model;
    match &node.kind {
        NodeKind::Text { text, style } => {
            view.text = vec![TextView {
                text: str_of(Some(text), model),
                style: style.clone(),
            }]
        }
        NodeKind::Image {
            url,
            description,
            fit,
            variant,
        } => {
            view.media = remote(MediaView {
                url: str_of(Some(url), model),
                description: str_of(description.as_ref(), model),
                fit: fit.clone().unwrap_or_else(|| "cover".into()),
                variant: variant.clone().unwrap_or_default(),
                ..MediaView::default()
            })
        }
        NodeKind::Icon { name } => {
            let name = str_of(Some(name), model);
            view.media = vec![MediaView {
                description: icon_name(&ctx.language, &name),
                symbol: icon_symbol(&name),
                ..MediaView::default()
            }]
        }
        NodeKind::Video { url, poster_url } => {
            view.media = remote(MediaView {
                url: str_of(Some(url), model),
                poster: str_of(poster_url.as_ref(), model),
                ..MediaView::default()
            })
        }
        NodeKind::AudioPlayer { url, description } => {
            view.media = remote(MediaView {
                url: str_of(Some(url), model),
                description: str_of(description.as_ref(), model),
                ..MediaView::default()
            })
        }
        NodeKind::Row { justify, align, .. } => view.layout = vec![layout("row", justify.as_deref(), align.as_deref())],
        NodeKind::Column { justify, align, .. } => view.layout = vec![layout("column", justify.as_deref(), align.as_deref())],
        NodeKind::List { direction, align, .. } => {
            let horizontal = direction == "horizontal";
            view.layout = vec![LayoutView {
                gap: if horizontal { 12.0 } else { 8.0 },
                scroll: true,
                ..layout(if horizontal { "row" } else { "column" }, Some("start"), align.as_deref())
            }]
        }
        NodeKind::Card { .. } | NodeKind::Modal { .. } => view.layout = vec![layout("column", None, None)],
        NodeKind::Tabs { tabs } => {
            view.layout = vec![LayoutView {
                gap: 12.0,
                ..layout("column", None, None)
            }];
            view.tabs = tabs.iter().map(|t| str_of(Some(&t.title), model)).collect();
        }
        NodeKind::Divider { axis } => view.layout = vec![layout(if axis == "vertical" { "column" } else { "row" }, None, None)],
        NodeKind::Button { child, variant, action } => {
            view.layout = vec![layout("row", Some("center"), Some("center"))];
            view.button = vec![ButtonView {
                variant: variant.clone(),
                label: label_of(&ctx.language, child, model),
                press: button_press(ctx, action),
            }];
        }
        NodeKind::TextField {
            label,
            value,
            placeholder,
            variant,
        } => {
            let current = input_value(value.as_ref(), &node.id, model);
            let label = str_of(Some(label), model);
            let placeholder = str_of(placeholder.as_ref(), model);
            view.field = vec![FieldView {
                name: field_name(&label, &placeholder),
                label,
                value: current.and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                placeholder,
                field_type: field_type(variant).into(),
                multiline: variant == "longText",
                min: String::new(),
                max: String::new(),
                path: input_path(value.as_ref(), &node.id),
            }];
        }
        NodeKind::CheckBox { label, value } => {
            view.check = vec![CheckView {
                label: str_of(Some(label), model),
                value: input_value(Some(value), &node.id, model) == Some(Json::Bool(true)),
                path: input_path(Some(value), &node.id),
            }]
        }
        NodeKind::ChoicePicker {
            label,
            variant,
            options,
            value,
            display_style,
            ..
        } => {
            let path = input_path(Some(value), &node.id);
            let picked: Vec<String> = input_value(Some(value), &node.id, model)
                .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
                .unwrap_or_default();
            let multiple = variant == "multipleSelection";
            view.picker = vec![PickerView {
                label: str_of(label.as_ref(), model),
                multiple,
                chips: display_style == "chips",
                options: options
                    .iter()
                    .map(|o| {
                        let on = picked.contains(&o.value);
                        let next: Vec<String> = match (multiple, on) {
                            (true, true) => picked.iter().filter(|v| **v != o.value).cloned().collect(),
                            (true, false) => picked.iter().cloned().chain([o.value.clone()]).collect(),
                            (false, _) => vec![o.value.clone()],
                        };
                        PickerOptionView {
                            label: str_of(Some(&o.label), model),
                            value: o.value.clone(),
                            on,
                            press: PressView {
                                kind: PressKind::Select,
                                edits: vec![json_edit(&path, Some(&json!(next)))],
                                ..ignore_press()
                            },
                        }
                    })
                    .collect(),
            }];
        }
        NodeKind::Slider { label, min, max, value, steps } => {
            let current = input_value(Some(value), &node.id, model).and_then(|v| v.as_f64());
            view.slider = vec![SliderView {
                label: str_of(label.as_ref(), model),
                min: *min,
                max: *max,
                value: current.unwrap_or(*min),
                step: match steps {
                    Some(s) if *s > 0.0 => (max - min) / s,
                    _ => 1.0,
                },
                path: input_path(Some(value), &node.id),
            }];
        }
        NodeKind::DateTimeInput {
            value,
            enable_date,
            enable_time,
            min,
            max,
            label,
        } => {
            let current = input_value(Some(value), &node.id, model);
            let kind = date_type(*enable_date, *enable_time);
            let label = str_of(label.as_ref(), model);
            view.field = vec![FieldView {
                name: if label.is_empty() {
                    date_field_name(&ctx.language, kind)
                } else {
                    label.clone()
                },
                label,
                value: current.and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                placeholder: String::new(),
                field_type: kind.into(),
                multiline: false,
                min: str_of(min.as_ref(), model),
                max: str_of(max.as_ref(), model),
                path: input_path(Some(value), &node.id),
            }];
        }
        NodeKind::PushChoice(choice) => view.choice = vec![choice_view(ctx, choice)],
        NodeKind::PushTodo { items } => {
            view.todo = resolve_todo_items(items, model)
                .into_iter()
                .enumerate()
                .map(|(i, item)| TodoItemView {
                    text: item.text,
                    state: item.state,
                    n: i + 1,
                })
                .collect()
        }
        NodeKind::PushDiff(d) => {
            view.diff = vec![DiffView {
                caption: d.caption.clone().unwrap_or_default(),
                title: d.title.clone(),
                lines: d
                    .lines
                    .iter()
                    .map(|l| DiffLineView {
                        sign: l.sign.clone(),
                        mark: if l.sign == "-" { MINUS_SIGN.into() } else { l.sign.clone() },
                        text: l.text.clone(),
                    })
                    .collect(),
                review: d
                    .document_id
                    .iter()
                    .filter(|id| !id.is_empty())
                    .map(|id| local_press(ctx, LocalAction::OpenReview { document_id: id.clone() }))
                    .collect(),
            }]
        }
        NodeKind::PushPlan(p) => {
            view.plan = vec![PlanView {
                caption: p.caption.clone().unwrap_or_default(),
                title: p.title.clone(),
                rows: p
                    .rows
                    .iter()
                    .map(|r| PlanRowView {
                        tag: r.tag.clone(),
                        tone: r.tone.clone(),
                        label: r.label.clone(),
                        note: r.note.clone(),
                    })
                    .collect(),
                keywords: p.keywords.clone(),
            }]
        }
        NodeKind::PushFit(f) => {
            view.fit = vec![FitView {
                score: f.score.clone(),
                sentence: f.sentence.clone(),
                summary: f.summary.clone().unwrap_or_default(),
                locked: f.locked,
                bars: if f.locked {
                    fit_examples(&ctx.language).iter().map(|(label, score)| bar(label, *score, false)).collect()
                } else {
                    f.items.iter().map(|i| bar(&i.label, i.score, true)).collect()
                },
                rounds: f.rounds.clone(),
                missing: if f.missing.is_empty() {
                    String::new()
                } else {
                    std::iter::once(catalog_text(&ctx.language, "a2ui.fit.missingPrefix", &[]))
                        .chain(f.missing.iter().cloned())
                        .collect::<Vec<_>>()
                        .join(" · ")
                },
                upgrade: if f.locked { local_press(ctx, LocalAction::OpenPlan) } else { ignore_press() },
            }]
        }
        NodeKind::PushDocument(d) => {
            let document_id = d.document_id.clone().filter(|id| !id.is_empty());
            view.document = vec![DocumentView {
                status: d.status.clone(),
                title: d.title.clone(),
                lines: d.lines.clone(),
                name: d.name.clone(),
                meta: d.meta.clone().unwrap_or_default(),
                open: document_id
                    .iter()
                    .map(|id| local_press(ctx, LocalAction::OpenReview { document_id: id.clone() }))
                    .collect(),
                share: document_id
                    .iter()
                    .filter(|_| d.share)
                    .map(|id| local_press(ctx, LocalAction::Share { document_id: id.clone() }))
                    .collect(),
                actions: if d.status == "writing" {
                    vec![]
                } else {
                    d.actions
                        .iter()
                        .enumerate()
                        .map(|(i, a)| DocumentActionView {
                            label: match a.id {
                                A2uiResultActionId::Apply => apply_button(&ctx.language, &a.label),
                                _ => a.label.clone(),
                            },
                            primary: i == 0,
                            press: local_press(ctx, LocalAction::ResultAction { id: a.id }),
                        })
                        .collect()
                },
            }]
        }
        NodeKind::PushJobCard(j) => {
            view.job = vec![JobView {
                company: j.company.clone(),
                title: j.title.clone(),
                meta: j.meta.clone().unwrap_or_default(),
                image_url: j.image_url.clone().unwrap_or_default(),
                initial: j.company.encode_utf16().take(1).map(|u| String::from_utf16_lossy(&[u])).collect(),
                bookmarked: resolve_boolean(Some(&j.bookmarked), model) == Some(true),
                press: local_press(
                    ctx,
                    LocalAction::OpenPosting {
                        posting_id: j.posting_id.clone(),
                    },
                ),
            }]
        }
        NodeKind::Unsupported { component, reason } => {
            view.unsupported = vec![UnsupportedView {
                component: component.clone(),
                reason: reason.clone(),
            }]
        }
    }
}

fn is_container(node: &Node) -> bool {
    CONTAINER_TYPES.contains(&node.type_name())
}

fn too_deep(node: &Node) -> Node {
    Node {
        id: node.id.clone(),
        weight: None,
        kind: NodeKind::Unsupported {
            component: node.type_name().into(),
            reason: format!("nested deeper than {MAX_DEPTH}"),
        },
    }
}

fn node_view(node: &Node, ctx: &ViewContext) -> NodeView {
    let mut view = NodeView {
        id: node.id.clone(),
        node_type: node.type_name().into(),
        children: node.children().iter().map(|c| c.id.clone()).collect(),
        grow: node.weight.is_some(),
        ..NodeView::default()
    };
    payload(node, ctx, &mut view);
    view
}

pub fn flatten(ctx: &ViewContext) -> Vec<NodeView> {
    fn visit(node: &Node, depth: usize, ctx: &ViewContext, seen: &mut HashSet<String>, out: &mut Vec<NodeView>) {
        if !seen.insert(node.id.clone()) {
            return;
        }
        let deep;
        let drawn = if depth >= MAX_DEPTH && is_container(node) {
            deep = too_deep(node);
            &deep
        } else {
            node
        };
        out.push(node_view(drawn, ctx));
        for child in drawn.children() {
            visit(child, depth + 1, ctx, seen, out);
        }
    }
    let mut out = vec![];
    visit(&ctx.surface.root, 1, ctx, &mut HashSet::new(), &mut out);
    out
}

pub fn surface_of(card: &CardInput) -> Result<Surface, String> {
    let messages: Json = serde_json::from_str(&card.messages).map_err(|_| "messages are not JSON".to_string())?;
    parse_frame(&json!({ "type": "a2ui", "kind": card.kind, "surfaceId": card.surface_id, "messages": messages }))
}

fn k(text: &str) -> String {
    keep_hangul_words(text)
}

fn keep_option(o: OptionView) -> OptionView {
    OptionView {
        label: k(&o.label),
        desc: k(&o.desc),
        ..o
    }
}

pub fn keep_node_words(n: NodeView) -> NodeView {
    NodeView {
        text: n.text.into_iter().map(|t| TextView { text: k(&t.text), ..t }).collect(),
        tabs: n.tabs.iter().map(|t| k(t)).collect(),
        button: n.button.into_iter().map(|b| ButtonView { label: k(&b.label), ..b }).collect(),
        field: n
            .field
            .into_iter()
            .map(|f| FieldView {
                label: k(&f.label),
                name: k(&f.name),
                placeholder: k(&f.placeholder),
                ..f
            })
            .collect(),
        check: n.check.into_iter().map(|c| CheckView { label: k(&c.label), ..c }).collect(),
        picker: n
            .picker
            .into_iter()
            .map(|p| PickerView {
                label: k(&p.label),
                options: p.options.into_iter().map(|o| PickerOptionView { label: k(&o.label), ..o }).collect(),
                ..p
            })
            .collect(),
        slider: n.slider.into_iter().map(|s| SliderView { label: k(&s.label), ..s }).collect(),
        choice: n
            .choice
            .into_iter()
            .map(|c| ChoiceView {
                picked_label: k(&c.picked_label),
                questions: c
                    .questions
                    .into_iter()
                    .map(|q| QuestionView {
                        title: k(&q.title),
                        detail: k(&q.detail),
                        options: q.options.into_iter().map(keep_option).collect(),
                        ..q
                    })
                    .collect(),
                buttons: c.buttons.into_iter().map(keep_option).collect(),
                secondary: c.secondary.into_iter().map(|s| FooterButtonView { label: k(&s.label), ..s }).collect(),
                submit: c.submit.into_iter().map(|s| FooterButtonView { label: k(&s.label), ..s }).collect(),
                ..c
            })
            .collect(),
        todo: n.todo.into_iter().map(|t| TodoItemView { text: k(&t.text), ..t }).collect(),
        diff: n
            .diff
            .into_iter()
            .map(|d| DiffView {
                caption: k(&d.caption),
                title: k(&d.title),
                lines: d.lines.into_iter().map(|l| DiffLineView { text: k(&l.text), ..l }).collect(),
                ..d
            })
            .collect(),
        plan: n
            .plan
            .into_iter()
            .map(|p| PlanView {
                caption: k(&p.caption),
                title: k(&p.title),
                rows: p
                    .rows
                    .into_iter()
                    .map(|r| PlanRowView {
                        tag: k(&r.tag),
                        label: k(&r.label),
                        note: k(&r.note),
                        ..r
                    })
                    .collect(),
                keywords: p.keywords.iter().map(|w| k(w)).collect(),
            })
            .collect(),
        fit: n
            .fit
            .into_iter()
            .map(|f| FitView {
                sentence: k(&f.sentence),
                summary: k(&f.summary),
                bars: f.bars.into_iter().map(|b| BarView { label: k(&b.label), ..b }).collect(),
                rounds: f.rounds.iter().map(|r| k(r)).collect(),
                missing: k(&f.missing),
                ..f
            })
            .collect(),
        document: n
            .document
            .into_iter()
            .map(|d| DocumentView {
                title: k(&d.title),
                lines: d.lines.iter().map(|l| k(l)).collect(),
                name: k(&d.name),
                meta: k(&d.meta),
                actions: d.actions.into_iter().map(|a| DocumentActionView { label: k(&a.label), ..a }).collect(),
                ..d
            })
            .collect(),
        job: n
            .job
            .into_iter()
            .map(|j| JobView {
                company: k(&j.company),
                title: k(&j.title),
                meta: k(&j.meta),
                ..j
            })
            .collect(),
        ..n
    }
}

pub fn surface_view(input: &ViewInput) -> SurfaceView {
    let surface = match surface_of(&input.card) {
        Ok(surface) => surface,
        Err(reason) => {
            return SurfaceView {
                reason,
                ..SurfaceView::default()
            }
        }
    };
    let ctx = ViewContext {
        surface: &surface,
        model: apply_edits(&surface.model, &input.edits),
        interactive: input.interactive,
        local: LocalContext {
            busy: input.busy,
            newest_result_surface_id: (!input.newest_result.is_empty()).then(|| input.newest_result.clone()),
        },
        language: input.language.clone(),
    };
    SurfaceView {
        ok: true,
        reason: String::new(),
        surface_id: surface.surface_id.clone(),
        kind: surface.kind.as_str().into(),
        root: surface.root.id.clone(),
        nodes: flatten(&ctx).into_iter().map(keep_node_words).collect(),
    }
}
