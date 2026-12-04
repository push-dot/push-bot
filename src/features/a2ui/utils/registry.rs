use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};

use super::read::{boolean, fail, flag, list, number, one_of, opt_string, optional, raw, string, strings, with_default, InvalidProp, Read};
use crate::shared::api::contract::A2uiResultActionId;
use crate::features::a2ui::constants::{ALIGN, HEADING_TEXT_ID, JUSTIFY};
use crate::features::a2ui::types::{
    ButtonAction, ChoiceOption, ChoiceQuestion, ChoiceSecondary, ChoiceSubmit, DiffLine, DocumentAction, Dyn, FitItem, Node, NodeKind, PickerOption, PlanRow,
    PushChoice, PushDiff, PushDocument, PushFit, PushJobCard, PushPlan, Selection, Tab, TodoItem,
};

pub const CATALOG: [&str; 25] = [
    "Text",
    "Image",
    "Icon",
    "Video",
    "AudioPlayer",
    "Row",
    "Column",
    "List",
    "Card",
    "Tabs",
    "Modal",
    "Divider",
    "Button",
    "TextField",
    "CheckBox",
    "ChoicePicker",
    "Slider",
    "DateTimeInput",
    "PushChoice",
    "PushTodo",
    "PushDiff",
    "PushPlan",
    "PushFit",
    "PushDocument",
    "PushJobCard",
];

pub trait BuildContext {
    fn binding_key(&self) -> &str;
    fn child(&self, value: Option<&Json>, at: &str) -> Read<Node>;

    fn dyn_of<T>(&self, value: Option<&Json>, at: &str, literal: impl FnOnce(Option<&Json>, &str) -> Read<T>) -> Read<Dyn<T>> {
        match value {
            Some(Json::Object(map)) if map.contains_key(self.binding_key()) => Ok(Dyn::Bind(string(map.get(self.binding_key()), at)?)),
            _ => literal(value, at).map(Dyn::Lit),
        }
    }

    fn dyn_string(&self, value: Option<&Json>, at: &str) -> Read<Dyn<String>> {
        self.dyn_of(value, at, string)
    }

    fn opt_dyn_string(&self, value: Option<&Json>, at: &str) -> Read<Option<Dyn<String>>> {
        optional(value, at, |v, at| self.dyn_string(v, at))
    }

    fn children(&self, value: Option<&Json>, at: &str) -> Read<Vec<Node>> {
        match value {
            Some(Json::Array(items)) => items.iter().enumerate().map(|(i, v)| self.child(Some(v), &format!("{at}[{i}]"))).collect(),
            _ => Err(InvalidProp(format!("{at}: template children are not supported"))),
        }
    }
}

fn is_heading_variant(variant: &str) -> bool {
    matches!(variant.as_bytes(), [b'h', b'1'..=b'5'])
}

fn text_style(variant: Option<&str>, id: &str) -> String {
    match variant {
        Some("caption") => "caption".into(),
        Some(v) if is_heading_variant(v) => "heading".into(),
        _ if id == HEADING_TEXT_ID => "heading".into(),
        _ => "body".into(),
    }
}

fn record_strings(value: Option<&Json>, at: &str) -> Read<BTreeMap<String, String>> {
    raw(value, at)?
        .iter()
        .map(|(k, v)| Ok((k.clone(), string(Some(v), &format!("{at}.{k}"))?)))
        .collect()
}

fn record_of_strings(value: Option<&Json>, at: &str) -> Read<Selection> {
    raw(value, at)?
        .iter()
        .map(|(k, v)| Ok((k.clone(), strings(Some(v), &format!("{at}.{k}"))?)))
        .collect()
}

fn choice_option(value: &Json, at: &str) -> Read<ChoiceOption> {
    let o = raw(Some(value), at)?;
    Ok(ChoiceOption {
        id: string(o.get("id"), &format!("{at}.id"))?,
        label: string(o.get("label"), &format!("{at}.label"))?,
        desc: opt_string(o.get("desc"), &format!("{at}.desc"))?,
        recommended: flag(o.get("recommended"), &format!("{at}.recommended"))?,
        change: flag(o.get("change"), &format!("{at}.change"))?,
    })
}

fn choice_question(value: &Json, at: &str) -> Read<ChoiceQuestion> {
    let q = raw(Some(value), at)?;
    Ok(ChoiceQuestion {
        id: string(q.get("id"), &format!("{at}.id"))?,
        title: opt_string(q.get("title"), &format!("{at}.title"))?,
        detail: opt_string(q.get("detail"), &format!("{at}.detail"))?,
        multiple: flag(q.get("multiple"), &format!("{at}.multiple"))?,
        answerable: with_default(q.get("answerable"), &format!("{at}.answerable"), true, boolean)?,
        choices: list(q.get("choices"), &format!("{at}.choices"), choice_option)?,
    })
}

fn diff_line(value: &Json, at: &str) -> Read<DiffLine> {
    let l = raw(Some(value), at)?;
    Ok(DiffLine {
        sign: with_default(l.get("sign"), &format!("{at}.sign"), String::new(), |v, at| one_of(&["+", "-", ""], v, at))?,
        text: with_default(l.get("text"), &format!("{at}.text"), String::new(), string)?,
    })
}

fn plan_row(value: &Json, at: &str) -> Read<PlanRow> {
    let r = raw(Some(value), at)?;
    Ok(PlanRow {
        tag: string(r.get("tag"), &format!("{at}.tag"))?,
        tone: one_of(&["accent", "green", "orange"], r.get("tone"), &format!("{at}.tone"))?,
        label: string(r.get("label"), &format!("{at}.label"))?,
        note: with_default(r.get("note"), &format!("{at}.note"), String::new(), string)?,
    })
}

fn fit_item(value: &Json, at: &str) -> Read<FitItem> {
    let i = raw(Some(value), at)?;
    Ok(FitItem {
        label: string(i.get("label"), &format!("{at}.label"))?,
        score: number(i.get("score"), &format!("{at}.score"))?,
    })
}

fn todo_item(value: &Json, at: &str) -> Read<TodoItem> {
    let i = raw(Some(value), at)?;
    Ok(TodoItem {
        text: string(i.get("text"), &format!("{at}.text"))?,
        state: one_of(&["done", "running", "waiting"], i.get("state"), &format!("{at}.state"))?,
    })
}

fn document_actions(value: Option<&Json>, at: &str) -> Read<Vec<DocumentAction>> {
    let actions = list(value, at, |v, at| raw(Some(v), at).cloned())?;
    let mut out = vec![];
    for (i, a) in actions.iter().enumerate() {
        if let Some(id) = a.get("id").and_then(Json::as_str).and_then(A2uiResultActionId::of) {
            out.push(DocumentAction {
                id,
                label: string(a.get("label"), &format!("{at}[{i}].label"))?,
            });
        }
    }
    Ok(out)
}

fn button_action(value: Option<&Json>, at: &str, ctx: &impl BuildContext) -> Read<ButtonAction> {
    let event = raw(raw(value, at)?.get("event"), &format!("{at}.event"))?;
    let name = string(event.get("name"), &format!("{at}.event.name"))?;
    let at_context = format!("{at}.event.context");
    let empty = Map::new();
    let context = match event.get("context") {
        None => &empty,
        some => raw(some, &at_context)?,
    };
    let context = context
        .iter()
        .map(|(k, v)| {
            Ok((
                k.clone(),
                ctx.dyn_of(Some(v), &format!("{at_context}.{k}"), |v, _| Ok(v.cloned().unwrap_or(Json::Null)))?,
            ))
        })
        .collect::<Read<_>>()?;
    Ok(ButtonAction { name, context })
}

fn layout(p: &Map<String, Json>, ctx: &impl BuildContext, row: bool) -> Read<NodeKind> {
    let children = ctx.children(p.get("children"), "children")?;
    let justify = optional(p.get("justify"), "justify", |v, at| one_of(&JUSTIFY, v, at))?;
    let align = optional(p.get("align"), "align", |v, at| one_of(&ALIGN, v, at))?;
    Ok(if row {
        NodeKind::Row { children, justify, align }
    } else {
        NodeKind::Column { children, justify, align }
    })
}

fn child(ctx: &impl BuildContext, p: &Map<String, Json>, key: &str) -> Read<Box<Node>> {
    ctx.child(p.get(key), key).map(Box::new)
}

pub fn parse_kind(kind: &str, p: &Map<String, Json>, ctx: &impl BuildContext, id: &str) -> Read<NodeKind> {
    let g = |key: &str| p.get(key);
    let one = |values: &[&str], key: &str| optional(g(key), key, |v, at| one_of(values, v, at));
    let one_or = |values: &[&str], key: &str, fallback: &str| with_default(g(key), key, fallback.to_string(), |v, at| one_of(values, v, at));
    Ok(match kind {
        "Text" => {
            let text = ctx.dyn_string(g("text"), "text")?;
            NodeKind::Text {
                text,
                style: text_style(opt_string(g("variant"), "variant")?.as_deref(), id),
            }
        }
        "Image" => NodeKind::Image {
            url: ctx.dyn_string(g("url"), "url")?,
            description: ctx.opt_dyn_string(g("description"), "description")?,
            fit: one(&["contain", "cover", "fill", "none", "scaleDown"], "fit")?,
            variant: one(&["icon", "avatar", "smallFeature", "mediumFeature", "largeFeature", "header"], "variant")?,
        },
        "Icon" => NodeKind::Icon {
            name: ctx.dyn_string(g("name"), "name")?,
        },
        "Video" => NodeKind::Video {
            url: ctx.dyn_string(g("url"), "url")?,
            poster_url: ctx.opt_dyn_string(g("posterUrl"), "posterUrl")?,
        },
        "AudioPlayer" => NodeKind::AudioPlayer {
            url: ctx.dyn_string(g("url"), "url")?,
            description: ctx.opt_dyn_string(g("description"), "description")?,
        },
        "Row" => layout(p, ctx, true)?,
        "Column" => layout(p, ctx, false)?,
        "List" => NodeKind::List {
            children: ctx.children(g("children"), "children")?,
            direction: one_or(&["vertical", "horizontal"], "direction", "vertical")?,
            align: one(&ALIGN, "align")?,
        },
        "Card" => NodeKind::Card {
            child: child(ctx, p, "child")?,
        },
        "Tabs" => NodeKind::Tabs {
            tabs: list(g("tabs"), "tabs", |v, at| {
                let tab = raw(Some(v), at)?;
                Ok(Tab {
                    title: ctx.dyn_string(tab.get("title"), &format!("{at}.title"))?,
                    child: ctx.child(tab.get("child"), &format!("{at}.child"))?,
                })
            })?,
        },
        "Modal" => NodeKind::Modal {
            trigger: child(ctx, p, "trigger")?,
            content: child(ctx, p, "content")?,
        },
        "Divider" => NodeKind::Divider {
            axis: one_or(&["horizontal", "vertical"], "axis", "horizontal")?,
        },
        "Button" => NodeKind::Button {
            child: child(ctx, p, "child")?,
            variant: one_or(&["default", "primary", "borderless"], "variant", "default")?,
            action: button_action(g("action"), "action", ctx)?,
        },
        "TextField" => NodeKind::TextField {
            label: ctx.dyn_string(g("label"), "label")?,
            value: ctx.opt_dyn_string(g("value"), "value")?,
            placeholder: ctx.opt_dyn_string(g("placeholder"), "placeholder")?,
            variant: one_or(&["longText", "number", "shortText", "obscured"], "variant", "shortText")?,
        },
        "CheckBox" => NodeKind::CheckBox {
            label: ctx.dyn_string(g("label"), "label")?,
            value: ctx.dyn_of(g("value"), "value", boolean)?,
        },
        "ChoicePicker" => NodeKind::ChoicePicker {
            label: ctx.opt_dyn_string(g("label"), "label")?,
            variant: one_or(&["multipleSelection", "mutuallyExclusive"], "variant", "mutuallyExclusive")?,
            options: list(g("options"), "options", |v, at| {
                let o = raw(Some(v), at)?;
                Ok(PickerOption {
                    label: ctx.dyn_string(o.get("label"), &format!("{at}.label"))?,
                    value: string(o.get("value"), &format!("{at}.value"))?,
                })
            })?,
            value: ctx.dyn_of(g("value"), "value", strings)?,
            display_style: one_or(&["checkbox", "chips"], "displayStyle", "checkbox")?,
            filterable: flag(g("filterable"), "filterable")?,
        },
        "Slider" => NodeKind::Slider {
            label: ctx.opt_dyn_string(g("label"), "label")?,
            min: with_default(g("min"), "min", 0.0, number)?,
            max: number(g("max"), "max")?,
            value: ctx.dyn_of(g("value"), "value", number)?,
            steps: optional(g("steps"), "steps", number)?,
        },
        "DateTimeInput" => NodeKind::DateTimeInput {
            value: ctx.dyn_string(g("value"), "value")?,
            enable_date: flag(g("enableDate"), "enableDate")?,
            enable_time: flag(g("enableTime"), "enableTime")?,
            min: ctx.opt_dyn_string(g("min"), "min")?,
            max: ctx.opt_dyn_string(g("max"), "max")?,
            label: ctx.opt_dyn_string(g("label"), "label")?,
        },
        "PushChoice" => NodeKind::PushChoice(PushChoice {
            form: one_or(&["list", "buttons"], "form", "list")?,
            questions: list(g("questions"), "questions", choice_question)?,
            answer: one_of(&["pick", "submit"], g("answer"), "answer")?,
            submit: optional(g("submit"), "submit", |v, at| {
                let s = raw(v, at)?;
                Ok(ChoiceSubmit {
                    label: with_default(s.get("label"), &format!("{at}.label"), String::new(), string)?,
                    labels: with_default(s.get("labels"), &format!("{at}.labels"), BTreeMap::new(), record_strings)?,
                })
            })?,
            secondary: optional(g("secondary"), "secondary", |v, at| {
                let s = raw(v, at)?;
                Ok(ChoiceSecondary {
                    id: string(s.get("id"), &format!("{at}.id"))?,
                    label: with_default(s.get("label"), &format!("{at}.label"), String::new(), string)?,
                })
            })?,
            open: ctx.dyn_of(g("open"), "open", boolean)?,
            picked: ctx.dyn_of(g("picked"), "picked", strings)?,
            selected: optional(g("selected"), "selected", |v, at| ctx.dyn_of(v, at, record_of_strings))?,
        }),
        "PushTodo" => NodeKind::PushTodo {
            items: ctx.dyn_of(g("items"), "items", |v, at| list(v, at, todo_item))?,
        },
        "PushDiff" => NodeKind::PushDiff(PushDiff {
            caption: opt_string(g("caption"), "caption")?,
            title: string(g("title"), "title")?,
            lines: list(g("lines"), "lines", diff_line)?,
            document_id: opt_string(g("documentId"), "documentId")?,
        }),
        "PushPlan" => NodeKind::PushPlan(PushPlan {
            caption: opt_string(g("caption"), "caption")?,
            title: string(g("title"), "title")?,
            rows: list(g("rows"), "rows", plan_row)?,
            keywords: with_default(g("keywords"), "keywords", vec![], strings)?,
        }),
        "PushFit" => NodeKind::PushFit(PushFit {
            score: string(g("score"), "score")?,
            sentence: string(g("sentence"), "sentence")?,
            summary: opt_string(g("summary"), "summary")?,
            items: with_default(g("items"), "items", vec![], |v, at| list(v, at, fit_item))?,
            missing: with_default(g("missing"), "missing", vec![], strings)?,
            rounds: with_default(g("rounds"), "rounds", vec![], strings)?,
            locked: flag(g("locked"), "locked")?,
        }),
        "PushDocument" => NodeKind::PushDocument(PushDocument {
            status: one_of(&["done", "writing", "failed"], g("status"), "status")?,
            title: string(g("title"), "title")?,
            name: string(g("name"), "name")?,
            meta: opt_string(g("meta"), "meta")?,
            lines: with_default(g("lines"), "lines", vec![], strings)?,
            document_id: opt_string(g("documentId"), "documentId")?,
            share: flag(g("share"), "share")?,
            actions: with_default(g("actions"), "actions", vec![], document_actions)?,
        }),
        "PushJobCard" => NodeKind::PushJobCard(PushJobCard {
            posting_id: string(g("postingId"), "postingId")?,
            company: string(g("company"), "company")?,
            title: string(g("title"), "title")?,
            meta: opt_string(g("meta"), "meta")?,
            image_url: opt_string(g("imageUrl"), "imageUrl")?,
            bookmarked: with_default(g("bookmarked"), "bookmarked", Dyn::Lit(false), |v, at| ctx.dyn_of(v, at, boolean))?,
        }),
        other => return fail(other, "a catalog type"),
    })
}
