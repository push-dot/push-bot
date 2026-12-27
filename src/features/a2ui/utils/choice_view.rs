use super::answer::{can_submit, choice_state, submit_label, ChoiceInput};
use super::local_action::LocalAction;
use super::view::{choice_press, ignore_press, local_press, ChoiceView, FooterButtonView, OptionView, QuestionView, ViewContext};
use crate::features::a2ui::types::{ChoiceOption, PushChoice};
use crate::shared::api::contract::A2uiKind;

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

pub(super) fn choice_view(ctx: &ViewContext, choice: &PushChoice) -> ChoiceView {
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
