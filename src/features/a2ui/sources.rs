use exact_runner::{DataError, Value};
use serde_json::{json, Value as Json};

use crate::features::a2ui::{
    surface_view, with_model, ButtonView, CardInput, ChoiceView, DiffView, DocumentView, EditKind, EffectView, FitView, FooterButtonView, JobView, ModelEdit,
    NodeView, OptionView, PickerView, PlanView, PressKind, PressView, SurfaceView, ViewInput,
};
use crate::features::auth::failed;
use crate::shapes::{self, ContractValue};

fn edit_kind(kind: EditKind) -> &'static str {
    match kind {
        EditKind::String => "string",
        EditKind::Number => "number",
        EditKind::Boolean => "boolean",
        EditKind::Json => "json",
    }
}

pub fn edit_of(e: &shapes::A2uiEdit) -> ModelEdit {
    ModelEdit {
        path: e.path.clone(),
        kind: match e.kind.as_str() {
            "number" => EditKind::Number,
            "boolean" => EditKind::Boolean,
            "json" => EditKind::Json,
            _ => EditKind::String,
        },
        value: e.value.clone(),
    }
}

pub fn edit(e: &ModelEdit) -> shapes::A2uiEdit {
    shapes::A2uiEdit {
        path: e.path.clone(),
        kind: edit_kind(e.kind).into(),
        value: e.value.clone(),
    }
}

fn effect(e: &EffectView) -> shapes::A2uiEffect {
    shapes::A2uiEffect {
        r#type: e.effect_type.clone(),
        document_id: e.document_id.clone(),
        posting_id: e.posting_id.clone(),
        text: e.text.clone(),
        name: e.name.clone(),
        lines: e
            .lines
            .iter()
            .map(|l| shapes::A2uiDiffLine {
                sign: l.sign.clone(),
                text: l.text.clone(),
            })
            .collect(),
    }
}

fn press(p: &PressView) -> shapes::A2uiPress {
    shapes::A2uiPress {
        kind: match p.kind {
            PressKind::Answer => "answer",
            PressKind::Select => "select",
            PressKind::Local => "local",
            PressKind::Ignore => "ignore",
        }
        .into(),
        option_id: p.option_id.clone(),
        option_ids: p.option_ids.clone(),
        edits: p.edits.iter().map(edit).collect(),
        effect: effect(&p.effect),
    }
}

fn option(o: &OptionView) -> shapes::A2uiOption {
    shapes::A2uiOption {
        id: o.id.clone(),
        label: o.label.clone(),
        desc: o.desc.clone(),
        recommended: o.recommended,
        change: o.change,
        on: o.on,
        dim: o.dim,
        primary: o.primary,
        press: press(&o.press),
        change_press: press(&o.change_press),
    }
}

fn footer(b: &FooterButtonView) -> shapes::A2uiFooterButton {
    shapes::A2uiFooterButton {
        label: b.label.clone(),
        enabled: b.enabled,
        press: press(&b.press),
    }
}

fn choice(c: &ChoiceView) -> shapes::A2uiChoice {
    shapes::A2uiChoice {
        form: c.form.clone(),
        open: c.open,
        live: c.live,
        answered: c.answered.clone(),
        picked_label: c.picked_label.clone(),
        questions: c
            .questions
            .iter()
            .map(|q| shapes::A2uiQuestion {
                id: q.id.clone(),
                title: q.title.clone(),
                detail: q.detail.clone(),
                options: q.options.iter().map(option).collect(),
            })
            .collect(),
        buttons: c.buttons.iter().map(option).collect(),
        secondary: c.secondary.iter().map(footer).collect(),
        submit: c.submit.iter().map(footer).collect(),
    }
}

fn button(b: &ButtonView) -> shapes::A2uiButtonView {
    shapes::A2uiButtonView {
        variant: b.variant.clone(),
        label: b.label.clone(),
        press: press(&b.press),
    }
}

fn picker(p: &PickerView) -> shapes::A2uiPicker {
    shapes::A2uiPicker {
        label: p.label.clone(),
        multiple: p.multiple,
        chips: p.chips,
        options: p
            .options
            .iter()
            .map(|o| shapes::A2uiPickerOption {
                label: o.label.clone(),
                value: o.value.clone(),
                on: o.on,
                press: press(&o.press),
            })
            .collect(),
    }
}

fn diff(d: &DiffView) -> shapes::A2uiDiff {
    shapes::A2uiDiff {
        caption: d.caption.clone(),
        title: d.title.clone(),
        lines: d
            .lines
            .iter()
            .map(|l| shapes::A2uiDiffLineView {
                sign: l.sign.clone(),
                mark: l.mark.clone(),
                text: l.text.clone(),
            })
            .collect(),
        review: d.review.iter().map(press).collect(),
    }
}

fn plan(p: &PlanView) -> shapes::A2uiPlan {
    shapes::A2uiPlan {
        caption: p.caption.clone(),
        title: p.title.clone(),
        rows: p
            .rows
            .iter()
            .map(|r| shapes::A2uiPlanRow {
                tag: r.tag.clone(),
                tone: r.tone.clone(),
                label: r.label.clone(),
                note: r.note.clone(),
            })
            .collect(),
        keywords: p.keywords.clone(),
    }
}

fn fit(f: &FitView) -> shapes::A2uiFit {
    shapes::A2uiFit {
        score: f.score.clone(),
        sentence: f.sentence.clone(),
        summary: f.summary.clone(),
        locked: f.locked,
        bars: f
            .bars
            .iter()
            .map(|b| shapes::A2uiBar {
                label: b.label.clone(),
                percent: b.percent,
                number: b.number.clone(),
            })
            .collect(),
        rounds: f.rounds.clone(),
        missing: f.missing.clone(),
        upgrade: press(&f.upgrade),
    }
}

fn document(d: &DocumentView) -> shapes::A2uiDocument {
    shapes::A2uiDocument {
        status: d.status.clone(),
        title: d.title.clone(),
        lines: d.lines.clone(),
        name: d.name.clone(),
        meta: d.meta.clone(),
        open: d.open.iter().map(press).collect(),
        share: d.share.iter().map(press).collect(),
        actions: d
            .actions
            .iter()
            .map(|a| shapes::A2uiDocumentAction {
                label: a.label.clone(),
                primary: a.primary,
                press: press(&a.press),
            })
            .collect(),
    }
}

fn job(j: &JobView) -> shapes::A2uiJob {
    shapes::A2uiJob {
        company: j.company.clone(),
        title: j.title.clone(),
        meta: j.meta.clone(),
        image_url: j.image_url.clone(),
        initial: j.initial.clone(),
        bookmarked: j.bookmarked,
        press: press(&j.press),
    }
}

fn node(n: &NodeView) -> shapes::A2uiNode {
    shapes::A2uiNode {
        id: n.id.clone(),
        r#type: n.node_type.clone(),
        children: n.children.clone(),
        grow: n.grow,
        layout: n
            .layout
            .iter()
            .map(|l| shapes::A2uiLayout {
                direction: l.direction.clone(),
                justify: l.justify.clone(),
                align: l.align.clone(),
                gap: l.gap,
                scroll: l.scroll,
            })
            .collect(),
        text: n
            .text
            .iter()
            .map(|t| shapes::A2uiTextView {
                text: t.text.clone(),
                style: t.style.clone(),
            })
            .collect(),
        media: n
            .media
            .iter()
            .map(|m| shapes::A2uiMedia {
                url: m.url.clone(),
                description: m.description.clone(),
                fit: m.fit.clone(),
                variant: m.variant.clone(),
                poster: m.poster.clone(),
                symbol: m.symbol.clone(),
            })
            .collect(),
        tabs: n.tabs.clone(),
        button: n.button.iter().map(button).collect(),
        field: n
            .field
            .iter()
            .map(|f| shapes::A2uiField {
                label: f.label.clone(),
                name: f.name.clone(),
                value: f.value.clone(),
                placeholder: f.placeholder.clone(),
                r#type: f.field_type.clone(),
                multiline: f.multiline,
                min: f.min.clone(),
                max: f.max.clone(),
                path: f.path.clone(),
            })
            .collect(),
        check: n
            .check
            .iter()
            .map(|c| shapes::A2uiCheck {
                label: c.label.clone(),
                value: c.value,
                path: c.path.clone(),
            })
            .collect(),
        picker: n.picker.iter().map(picker).collect(),
        slider: n
            .slider
            .iter()
            .map(|s| shapes::A2uiSlider {
                label: s.label.clone(),
                min: s.min,
                max: s.max,
                value: s.value,
                step: s.step,
                path: s.path.clone(),
            })
            .collect(),
        choice: n.choice.iter().map(choice).collect(),
        todo: n
            .todo
            .iter()
            .map(|t| shapes::A2uiTodoItem {
                text: t.text.clone(),
                state: t.state.clone(),
                n: t.n as f64,
            })
            .collect(),
        diff: n.diff.iter().map(diff).collect(),
        plan: n.plan.iter().map(plan).collect(),
        fit: n.fit.iter().map(fit).collect(),
        document: n.document.iter().map(document).collect(),
        job: n.job.iter().map(job).collect(),
        unsupported: n
            .unsupported
            .iter()
            .map(|u| shapes::A2uiUnsupported {
                component: u.component.clone(),
                reason: u.reason.clone(),
            })
            .collect(),
    }
}

pub fn view(v: &SurfaceView) -> shapes::A2uiView {
    shapes::A2uiView {
        ok: v.ok,
        reason: v.reason.clone(),
        surface_id: v.surface_id.clone(),
        kind: v.kind.clone(),
        root: v.root.clone(),
        nodes: v.nodes.iter().map(node).collect(),
    }
}

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
}

pub const SOURCES: [&str; 3] = ["a2uiView", "a2uiPreviewFrame", "a2uiPreviewAnswered"];

pub fn answer(language: &str, source: &str, args: &[Value]) -> Option<Result<Value, DataError>> {
    Some(match source {
        "a2uiView" => {
            let edits = args.get(3).and_then(Vec::<shapes::A2uiEdit>::from_value).unwrap_or_default();
            let input = ViewInput {
                card: CardInput {
                    surface_id: text(args, 0),
                    kind: text(args, 1),
                    messages: text(args, 2),
                },
                edits: edits.iter().map(edit_of).collect(),
                interactive: flag(args, 4),
                busy: flag(args, 5),
                newest_result: text(args, 6),
                language: language.into(),
            };
            Ok(view(&surface_view(&input)).to_value())
        }
        "a2uiPreviewFrame" => Ok(shapes::A2uiFrame::default().to_value()),
        "a2uiPreviewAnswered" => {
            let picked = args.get(2).and_then(Vec::<String>::from_value).unwrap_or_default();
            serde_json::from_str::<Json>(&text(args, 1)).map_err(|e| failed(&e.to_string())).map(|parsed| {
                let messages = parsed.as_array().cloned().unwrap_or_default();
                let patched = with_model(&messages, &text(args, 0), &[("open", json!(false)), ("picked", json!(picked))]);
                shapes::A2uiPatched {
                    messages: Json::Array(patched).to_string(),
                }
                .to_value()
            })
        }
        _ => return None,
    })
}
