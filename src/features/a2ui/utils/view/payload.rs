use super::super::choice_view::choice_view;
use super::super::local_action::{apply_button, LocalAction};
use super::super::model::{resolve_boolean, resolve_todo_items};
use super::{
    button_press, date_field_name, date_type, field_name, field_type, fit_examples, icon_name, icon_symbol, ignore_press, input_path, input_value, json_edit,
    label_of, layout, local_press, remote, str_of, BarView, ButtonView, CheckView, DiffLineView, DiffView, DocumentActionView, DocumentView, FieldView,
    FitView, JobView, LayoutView, MediaView, NodeView, PickerOptionView, PickerView, PlanRowView, PlanView, PressKind, PressView, SliderView, TextView,
    TodoItemView, UnsupportedView, ViewContext,
};
use crate::features::a2ui::constants::MINUS_SIGN;
use crate::features::a2ui::types::{Node, NodeKind};
use crate::shared::api::contract::A2uiResultActionId;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::to_fixed;
use serde_json::{json, Value as Json};

fn bar(label: &str, score: f64, numbers: bool) -> BarView {
    BarView {
        label: label.into(),
        percent: (score / 10.0).clamp(0.0, 1.0) * 100.0,
        number: if numbers { to_fixed(score, 1) } else { String::new() },
    }
}

pub(super) fn payload(node: &Node, ctx: &ViewContext, view: &mut NodeView) {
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
