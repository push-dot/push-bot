use serde_json::Value as Json;

use super::fixtures::{fixture, fixture_of};
use crate::features::a2ui::{can_submit, choice_state, find_choice, respond, submit_label, ChoiceInput, ChoiceOutcome, PushChoice, Selection, Surface};
use crate::shared::api::contract::{A2uiAnswerContext, A2uiVersion};

fn choice_of(surface: &Surface) -> PushChoice {
    find_choice(surface)
        .cloned()
        .unwrap_or_else(|| panic!("{} has no PushChoice", surface.surface_id))
}

fn play(surface: &Surface, inputs: &[ChoiceInput], interactive: bool) -> (ChoiceOutcome, Json) {
    let choice = choice_of(surface);
    let mut model = surface.model.clone();
    for input in inputs {
        match respond(&choice, &model, interactive, input) {
            ChoiceOutcome::Select(next) => model = next,
            outcome => return (outcome, model),
        }
    }
    (ChoiceOutcome::Ignore, model)
}

fn tap(option_id: &str) -> ChoiceInput {
    tap_in(option_id, "q")
}

fn tap_in(option_id: &str, question_id: &str) -> ChoiceInput {
    ChoiceInput::Tap {
        question_id: question_id.into(),
        option_id: option_id.into(),
    }
}

fn body(option_id: &str, option_ids: Option<&[&str]>) -> ChoiceOutcome {
    ChoiceOutcome::Answer(A2uiAnswerContext {
        option_id: option_id.into(),
        option_ids: option_ids.map(|ids| ids.iter().map(|s| s.to_string()).collect()),
    })
}

#[test]
fn the_input_that_answers_each_open_fixture_produces_the_body_its_answered_fixture_records_in_both_versions() {
    let cases: [(&str, Vec<ChoiceInput>); 5] = [
        ("approval-tool", vec![tap("approve")]),
        ("approval-edit", vec![tap("skip")]),
        ("choice-single", vec![tap("ready")]),
        ("choice-multiple", vec![tap("cover_letter"), tap("resume"), ChoiceInput::Submit]),
        ("choice-sections", vec![tap_in("m_github", "materials"), ChoiceInput::Submit]),
    ];
    for version in A2uiVersion::ALL {
        for (name, inputs) in &cases {
            let open = fixture_of(name, version);
            let answered = fixture_of(&format!("{name}-answered"), version);
            let ChoiceOutcome::Answer(sent) = play(&open, inputs, true).0 else {
                panic!("{name} did not answer")
            };
            let recorded = choice_state(&choice_of(&answered), &answered.model);
            assert_eq!(sent.option_ids.unwrap_or(vec![sent.option_id]), recorded.picked, "{name}");
        }
    }
}

#[test]
fn the_answer_bodies_match_the_approvals_contract() {
    assert_eq!(play(&fixture("approval-tool"), &[tap("approve")], true).0, body("approve", None));
    assert_eq!(
        play(&fixture("choice-multiple"), &[tap("cover_letter"), tap("resume"), ChoiceInput::Submit], true).0,
        body("resume", Some(&["resume", "cover_letter"]))
    );
    assert_eq!(
        play(&fixture("choice-sections"), &[ChoiceInput::Submit], true).0,
        body("submit", Some(&["submit", "resume", "m_file", "m_github", "preserve"]))
    );
    assert_eq!(play(&fixture("choice-templates"), &[ChoiceInput::Secondary], true).0, body("cancel", None));
}

#[test]
fn picks_write_the_bound_selection_unpicking_a_multiple_pick_and_replacing_a_single_pick() {
    let sections = fixture("choice-sections");
    let (_, model) = play(
        &sections,
        &[tap_in("m_github", "materials"), tap_in("portfolio", "targets"), tap_in("concise", "tone")],
        true,
    );
    let selected = choice_state(&choice_of(&sections), &model).selected;
    let expected: Selection = [
        ("targets".to_string(), vec!["resume".to_string(), "portfolio".to_string()]),
        ("materials".to_string(), vec!["m_file".to_string()]),
        ("tone".to_string(), vec!["concise".to_string()]),
    ]
    .into();
    assert_eq!(selected, expected);
    let written: Vec<(&String, Vec<&str>)> = model["selected"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k, v.as_array().unwrap().iter().filter_map(|i| i.as_str()).collect()))
        .collect();
    let wanted: Vec<(&String, Vec<&str>)> = expected.iter().map(|(k, v)| (k, v.iter().map(String::as_str).collect())).collect();
    assert_eq!(written, wanted);
}

#[test]
fn the_submit_label_follows_the_picked_template_and_a_pick_form_submit_needs_a_pick() {
    let templates = fixture("choice-templates");
    let choice = choice_of(&templates);
    let label_after = |inputs: &[ChoiceInput]| {
        let model = play(&templates, inputs, true).1;
        submit_label(&choice, &choice_state(&choice, &model).selected)
    };
    assert_eq!(label_after(&[]), "클래식으로 만들기");
    assert_eq!(label_after(&[tap_in("MODERN", "template")]), "모던으로 만들기");
    assert_eq!(label_after(&[tap_in("ATS", "template")]), "만들기");
    let multiple = choice_of(&fixture("choice-multiple"));
    assert!(!can_submit(&multiple, &Selection::new()));
    assert_eq!(play(&fixture("choice-multiple"), &[ChoiceInput::Submit], true).0, ChoiceOutcome::Ignore);
}

#[test]
fn nothing_answers_on_an_answered_surface_a_non_interactive_one_a_display_row_or_a_material_row() {
    assert_eq!(play(&fixture("approval-tool-answered"), &[tap("approve")], true).0, ChoiceOutcome::Ignore);
    assert_eq!(play(&fixture("approval-tool"), &[tap("approve")], false).0, ChoiceOutcome::Ignore);
    assert_eq!(play(&fixture("approval-tool"), &[tap("nope")], true).0, ChoiceOutcome::Ignore);
    let surface = fixture("choice-sections");
    let mut choice = choice_of(&surface);
    for (i, q) in choice.questions.iter_mut().enumerate() {
        q.answerable = i != 0;
        let change = q.id == "materials";
        for c in &mut q.choices {
            c.change = change;
        }
    }
    assert_eq!(respond(&choice, &surface.model, true, &tap_in("portfolio", "targets")), ChoiceOutcome::Ignore);
    assert_eq!(respond(&choice, &surface.model, true, &tap_in("m_file", "materials")), ChoiceOutcome::Ignore);
    assert_eq!(
        respond(&choice, &surface.model, true, &ChoiceInput::Submit),
        body("submit", Some(&["submit", "m_file", "m_github", "preserve"]))
    );
}
