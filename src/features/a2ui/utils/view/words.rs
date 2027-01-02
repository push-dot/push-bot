use super::{
    BarView, ButtonView, CheckView, ChoiceView, DiffLineView, DiffView, DocumentActionView, DocumentView, FieldView, FitView, FooterButtonView, JobView,
    NodeView, OptionView, PickerOptionView, PickerView, PlanRowView, PlanView, QuestionView, SliderView, TextView, TodoItemView,
};
use crate::shared::utils::text::keep_hangul_words;

pub(super) fn k(text: &str) -> String {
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
