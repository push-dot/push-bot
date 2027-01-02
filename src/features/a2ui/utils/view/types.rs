use super::super::local_action::LocalContext;
use crate::features::a2ui::types::{DiffLine, Surface};
use serde_json::Value as Json;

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
