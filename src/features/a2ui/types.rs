use std::collections::BTreeMap;

use serde_json::Value as Json;

use crate::shared::api::contract::{A2uiKind, A2uiResultActionId, A2uiVersion};

#[derive(Debug, Clone, PartialEq)]
pub enum Dyn<T> {
    Lit(T),
    Bind(String),
}

impl<T> Dyn<T> {
    pub fn path(&self) -> Option<&str> {
        match self {
            Dyn::Bind(path) => Some(path),
            Dyn::Lit(_) => None,
        }
    }
}

pub type Selection = indexmap::IndexMap<String, Vec<String>>;

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub title: Dyn<String>,
    pub child: Node,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ButtonAction {
    pub name: String,
    pub context: BTreeMap<String, Dyn<Json>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickerOption {
    pub label: Dyn<String>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceOption {
    pub id: String,
    pub label: String,
    pub desc: Option<String>,
    pub recommended: bool,
    pub change: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceQuestion {
    pub id: String,
    pub title: Option<String>,
    pub detail: Option<String>,
    pub multiple: bool,
    pub answerable: bool,
    pub choices: Vec<ChoiceOption>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceSubmit {
    pub label: String,
    pub labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceSecondary {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PushChoice {
    pub form: String,
    pub questions: Vec<ChoiceQuestion>,
    pub answer: String,
    pub submit: Option<ChoiceSubmit>,
    pub secondary: Option<ChoiceSecondary>,
    pub open: Dyn<bool>,
    pub picked: Dyn<Vec<String>>,
    pub selected: Option<Dyn<Selection>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TodoItem {
    pub text: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffLine {
    pub sign: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PushDiff {
    pub caption: Option<String>,
    pub title: String,
    pub lines: Vec<DiffLine>,
    pub document_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanRow {
    pub tag: String,
    pub tone: String,
    pub label: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PushPlan {
    pub caption: Option<String>,
    pub title: String,
    pub rows: Vec<PlanRow>,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FitItem {
    pub label: String,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PushFit {
    pub score: String,
    pub sentence: String,
    pub summary: Option<String>,
    pub items: Vec<FitItem>,
    pub missing: Vec<String>,
    pub rounds: Vec<String>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocumentAction {
    pub id: A2uiResultActionId,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PushDocument {
    pub status: String,
    pub title: String,
    pub name: String,
    pub meta: Option<String>,
    pub lines: Vec<String>,
    pub document_id: Option<String>,
    pub share: bool,
    pub actions: Vec<DocumentAction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PushJobCard {
    pub posting_id: String,
    pub company: String,
    pub title: String,
    pub meta: Option<String>,
    pub image_url: Option<String>,
    pub bookmarked: Dyn<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    Text {
        text: Dyn<String>,
        style: String,
    },
    Image {
        url: Dyn<String>,
        description: Option<Dyn<String>>,
        fit: Option<String>,
        variant: Option<String>,
    },
    Icon {
        name: Dyn<String>,
    },
    Video {
        url: Dyn<String>,
        poster_url: Option<Dyn<String>>,
    },
    AudioPlayer {
        url: Dyn<String>,
        description: Option<Dyn<String>>,
    },
    Row {
        children: Vec<Node>,
        justify: Option<String>,
        align: Option<String>,
    },
    Column {
        children: Vec<Node>,
        justify: Option<String>,
        align: Option<String>,
    },
    List {
        children: Vec<Node>,
        direction: String,
        align: Option<String>,
    },
    Card {
        child: Box<Node>,
    },
    Tabs {
        tabs: Vec<Tab>,
    },
    Modal {
        trigger: Box<Node>,
        content: Box<Node>,
    },
    Divider {
        axis: String,
    },
    Button {
        child: Box<Node>,
        variant: String,
        action: ButtonAction,
    },
    TextField {
        label: Dyn<String>,
        value: Option<Dyn<String>>,
        placeholder: Option<Dyn<String>>,
        variant: String,
    },
    CheckBox {
        label: Dyn<String>,
        value: Dyn<bool>,
    },
    ChoicePicker {
        label: Option<Dyn<String>>,
        variant: String,
        options: Vec<PickerOption>,
        value: Dyn<Vec<String>>,
        display_style: String,
        filterable: bool,
    },
    Slider {
        label: Option<Dyn<String>>,
        min: f64,
        max: f64,
        value: Dyn<f64>,
        steps: Option<f64>,
    },
    DateTimeInput {
        value: Dyn<String>,
        enable_date: bool,
        enable_time: bool,
        min: Option<Dyn<String>>,
        max: Option<Dyn<String>>,
        label: Option<Dyn<String>>,
    },
    PushChoice(PushChoice),
    PushTodo {
        items: Dyn<Vec<TodoItem>>,
    },
    PushDiff(PushDiff),
    PushPlan(PushPlan),
    PushFit(PushFit),
    PushDocument(PushDocument),
    PushJobCard(PushJobCard),
    Unsupported {
        component: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub weight: Option<f64>,
    pub kind: NodeKind,
}

impl Node {
    pub fn type_name(&self) -> &'static str {
        match &self.kind {
            NodeKind::Text { .. } => "Text",
            NodeKind::Image { .. } => "Image",
            NodeKind::Icon { .. } => "Icon",
            NodeKind::Video { .. } => "Video",
            NodeKind::AudioPlayer { .. } => "AudioPlayer",
            NodeKind::Row { .. } => "Row",
            NodeKind::Column { .. } => "Column",
            NodeKind::List { .. } => "List",
            NodeKind::Card { .. } => "Card",
            NodeKind::Tabs { .. } => "Tabs",
            NodeKind::Modal { .. } => "Modal",
            NodeKind::Divider { .. } => "Divider",
            NodeKind::Button { .. } => "Button",
            NodeKind::TextField { .. } => "TextField",
            NodeKind::CheckBox { .. } => "CheckBox",
            NodeKind::ChoicePicker { .. } => "ChoicePicker",
            NodeKind::Slider { .. } => "Slider",
            NodeKind::DateTimeInput { .. } => "DateTimeInput",
            NodeKind::PushChoice(_) => "PushChoice",
            NodeKind::PushTodo { .. } => "PushTodo",
            NodeKind::PushDiff(_) => "PushDiff",
            NodeKind::PushPlan(_) => "PushPlan",
            NodeKind::PushFit(_) => "PushFit",
            NodeKind::PushDocument(_) => "PushDocument",
            NodeKind::PushJobCard(_) => "PushJobCard",
            NodeKind::Unsupported { .. } => "Unsupported",
        }
    }

    pub fn children(&self) -> Vec<&Node> {
        match &self.kind {
            NodeKind::Row { children, .. } | NodeKind::Column { children, .. } | NodeKind::List { children, .. } => children.iter().collect(),
            NodeKind::Card { child } | NodeKind::Button { child, .. } => vec![child],
            NodeKind::Tabs { tabs } => tabs.iter().map(|t| &t.child).collect(),
            NodeKind::Modal { trigger, content } => vec![trigger, content],
            _ => vec![],
        }
    }

    pub fn walk(&self) -> Vec<&Node> {
        let mut out = vec![self];
        for child in self.children() {
            out.extend(child.walk());
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub surface_id: String,
    pub kind: A2uiKind,
    pub version: A2uiVersion,
    pub root: Node,
    pub model: Json,
}
