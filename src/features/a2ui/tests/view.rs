use std::collections::HashSet;

use serde_json::{json, Value as Json};

use super::fixtures::{card, card_of_frame, fixture_names, raw_fixture};
use crate::features::a2ui::{
    apply_edits, ignore_press, surface_view, with_model, CardInput, ChoiceView, EditKind, ModelEdit, NodeView, OptionView, PressKind, PressView, ViewInput,
};
use crate::shared::api::contract::A2uiVersion;
use crate::shared::utils::constants::WORD_JOINER;
use crate::shared::utils::text::keep_hangul_words;

const V091: A2uiVersion = A2uiVersion::V091;

fn input_of(card: CardInput) -> ViewInput {
    ViewInput {
        card,
        edits: vec![],
        interactive: true,
        busy: false,
        newest_result: String::new(),
        language: "ko".into(),
    }
}

fn input(name: &str, version: A2uiVersion) -> ViewInput {
    input_of(card(name, version))
}

fn nodes(input: &ViewInput) -> Vec<NodeView> {
    surface_view(input).nodes
}

fn node(nodes: &[NodeView], node_type: &str) -> NodeView {
    nodes
        .iter()
        .find(|n| n.node_type == node_type)
        .cloned()
        .unwrap_or_else(|| panic!("no {node_type}"))
}

fn choice_of(input: &ViewInput) -> ChoiceView {
    node(&nodes(input), "PushChoice").choice[0].clone()
}

fn option(input: &ViewInput, id: &str) -> OptionView {
    choice_of(input)
        .questions
        .into_iter()
        .flat_map(|q| q.options)
        .find(|o| o.id == id)
        .unwrap_or_else(|| panic!("no option {id}"))
}

fn frame_card(components: Json) -> ViewInput {
    let frame = json!({
        "type": "a2ui", "kind": "result", "surfaceId": "s",
        "messages": [{ "version": "v0.9.1", "updateComponents": { "surfaceId": "s", "components": components } }],
    });
    input_of(card_of_frame(&frame))
}

#[test]
fn every_fixture_in_both_versions_flattens_root_first_every_child_id_present_with_one_payload_per_node() {
    for version in A2uiVersion::ALL {
        for name in fixture_names() {
            let view = surface_view(&input(&name, version));
            assert!(view.ok, "{name}");
            assert_eq!(view.nodes[0].id, view.root);
            let ids: HashSet<&str> = view.nodes.iter().map(|n| n.id.as_str()).collect();
            for n in &view.nodes {
                assert!(n.children.iter().all(|c| ids.contains(c.as_str())), "{name}");
            }
            assert!(view.nodes.iter().all(|n| n.node_type != "Unsupported"), "{name}");
        }
    }
}

#[test]
fn a_tap_that_picks_writes_the_selection_applying_its_edits_gives_the_next_view() {
    let tap = option(&input("choice-multiple", V091), "cover_letter").press;
    assert_eq!(tap.kind, PressKind::Select);
    let next = ViewInput {
        edits: tap.edits.clone(),
        ..input("choice-multiple", V091)
    };
    assert!(option(&next, "cover_letter").on);
    let submit = choice_of(&next).submit[0].clone();
    assert!(submit.enabled);
    assert_eq!(
        (submit.press.kind, submit.press.option_id.as_str(), submit.press.option_ids.len()),
        (PressKind::Answer, "cover_letter", 0)
    );
}

#[test]
fn an_answer_press_carries_the_body_the_closing_patch_the_chat_appends_shows_the_pick() {
    let press = option(&input("choice-single", V091), "ready").press;
    assert_eq!(
        press,
        PressView {
            kind: PressKind::Answer,
            option_id: "ready".into(),
            ..ignore_press()
        }
    );
    let base = card("choice-single", V091);
    let messages: Vec<Json> = serde_json::from_str(&base.messages).unwrap();
    let closed_messages = with_model(&messages, &base.surface_id, &[("open", json!(false)), ("picked", json!(["ready"]))]);
    let closed = choice_of(&input_of(CardInput {
        messages: Json::Array(closed_messages).to_string(),
        ..base
    }));
    assert!(!closed.open);
    let options: Vec<(String, bool, bool)> = closed.questions[0].options.iter().map(|o| (o.id.clone(), o.on, o.dim)).collect();
    assert_eq!(options, [("ready".into(), true, false), ("cancel".into(), false, true)]);
}

#[test]
fn nothing_answers_on_a_surface_the_chat_has_not_made_interactive() {
    let still = ViewInput {
        interactive: false,
        ..input("approval-tool", V091)
    };
    assert_eq!(option(&still, "approve").press.kind, PressKind::Ignore);
    assert!(!choice_of(&still).live);
}

fn local_presses_carry_the_effect_the_chat_acts_on(version: A2uiVersion) {
    let diff = node(&nodes(&input("approval-edit", version)), "PushDiff").diff[0].clone();
    assert_eq!(diff.review[0].effect.effect_type, "openReview");
    assert_eq!(diff.review[0].effect.lines.len(), 4);
    let doc = node(&nodes(&input("result", version)), "PushDocument").document[0].clone();
    assert_eq!(
        (doc.share[0].effect.effect_type.as_str(), doc.share[0].effect.document_id.as_str()),
        ("share", "00000000-0000-4000-8000-00000000d0c1")
    );
    assert!(node(&nodes(&input("paper", version)), "PushDocument").document[0].actions.is_empty());
    let fit = node(&nodes(&input("fit-locked", version)), "PushFit").fit[0].clone();
    assert_eq!(fit.upgrade.effect.effect_type, "openPlan");
    assert_eq!(fit.bars.iter().map(|b| b.number.as_str()).collect::<Vec<_>>(), ["", "", ""]);
    let failed = raw_fixture("result-save-failed", version);
    let retry = |newest_result: &str| {
        let view = ViewInput {
            newest_result: newest_result.into(),
            ..input("result-save-failed", version)
        };
        node(&nodes(&view), "PushDocument").document[0].actions[0].press.clone()
    };
    let sent = retry(failed["surfaceId"].as_str().unwrap()).effect;
    assert_eq!((sent.effect_type.as_str(), sent.text.as_str()), ("send", "내 서류에 저장해 줘"));
    assert_eq!(retry("newer").kind, PressKind::Ignore);
}

#[test]
fn local_presses_carry_the_effect_the_chat_acts_on_v1_0() {
    local_presses_carry_the_effect_the_chat_acts_on(A2uiVersion::V1);
}

#[test]
fn local_presses_carry_the_effect_the_chat_acts_on_v0_9_1() {
    local_presses_carry_the_effect_the_chat_acts_on(V091);
}

#[test]
fn edits_replay_in_order_and_an_edit_without_a_path_or_with_a_bad_value_is_skipped() {
    let edit = |path: &str, kind, value: &str| ModelEdit {
        path: path.into(),
        kind,
        value: value.into(),
    };
    let edits = [
        edit("/a", EditKind::Number, "2"),
        edit("/b", EditKind::Boolean, "true"),
        edit("/a", EditKind::String, "x"),
        edit("", EditKind::String, "lost"),
        edit("/c", EditKind::Json, "{"),
        edit("/d", EditKind::Json, "[\"p\"]"),
    ];
    assert_eq!(apply_edits(&json!({ "a": 1 }), &edits), json!({ "a": "x", "b": true, "d": ["p"] }));
}

#[test]
fn a_frame_that_does_not_parse_is_a_view_with_the_reason_and_a_container_below_the_depth_limit_is_unsupported() {
    let broken = CardInput {
        messages: "{".into(),
        ..card("todo", V091)
    };
    let view = surface_view(&input_of(broken));
    assert_eq!((view.ok, view.reason.as_str()), (false, "messages are not JSON"));
    let mut components: Vec<Json> = (0..4)
        .map(|i| {
            let id = if i == 0 { "root".to_string() } else { format!("c{i}") };
            let child = if i < 3 { format!("c{}", i + 1) } else { "t".into() };
            json!({ "id": id, "component": "Column", "children": [child] })
        })
        .collect();
    components.push(json!({ "id": "t", "component": "Text", "text": "hi" }));
    let types: Vec<String> = nodes(&frame_card(Json::Array(components))).into_iter().map(|n| n.node_type).collect();
    assert_eq!(types, ["Column", "Column", "Column", "Unsupported"]);
}

#[test]
fn an_image_video_or_audio_draws_only_from_push_be_over_https_any_other_source_leaves_the_node_empty() {
    const PUSH: &str = "https://push-be.youngjoon568.workers.dev/api/v1/files/f1";
    let media_of = |url: &str, poster: &str| {
        let components = json!([
            { "id": "root", "component": "Column", "children": ["i", "v", "a"] },
            { "id": "i", "component": "Image", "url": url },
            { "id": "v", "component": "Video", "url": url, "posterUrl": poster },
            { "id": "a", "component": "AudioPlayer", "url": url },
        ]);
        nodes(&frame_card(components))
            .into_iter()
            .filter(|n| n.node_type != "Column")
            .map(|n| n.media.into_iter().map(|m| (m.url, m.poster)).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let p = || PUSH.to_string();
    assert_eq!(media_of(PUSH, PUSH), [vec![(p(), String::new())], vec![(p(), p())], vec![(p(), String::new())]]);
    assert_eq!(media_of(PUSH, "https://tracker.example/p.gif")[1][0].1, "");
    assert!(media_of("http://127.0.0.1:8787/api/v1/files/f1", "")[0].is_empty());
    for url in [
        "https://tracker.example/p.gif",
        "http://push-be.youngjoon568.workers.dev/f",
        "//push-be.youngjoon568.workers.dev/f",
        "file:///etc/hosts",
        "",
    ] {
        assert!(media_of(url, "").iter().all(Vec::is_empty), "{url}");
    }
}

#[test]
fn a_card_draws_its_korean_words_whole_while_what_it_sends_types_or_picks_keeps_the_server_words() {
    for version in A2uiVersion::ALL {
        for name in fixture_names() {
            let nodes = nodes(&input(&name, version));
            let mut sent: Vec<PressView> = vec![];
            let mut values: Vec<String> = vec![];
            for n in &nodes {
                sent.extend(n.button.iter().map(|b| b.press.clone()));
                for c in &n.choice {
                    sent.extend(
                        c.questions
                            .iter()
                            .flat_map(|q| q.options.iter().flat_map(|o| [o.press.clone(), o.change_press.clone()])),
                    );
                    sent.extend(c.submit.iter().map(|s| s.press.clone()));
                }
                for d in &n.document {
                    sent.extend(d.open.iter().chain(&d.share).cloned());
                    sent.extend(d.actions.iter().map(|a| a.press.clone()));
                }
                sent.extend(n.diff.iter().flat_map(|d| d.review.clone()));
                values.extend(n.field.iter().map(|f| f.value.clone()));
                values.extend(n.picker.iter().flat_map(|p| p.options.iter().map(|o| o.value.clone())));
            }
            assert!(!format!("{sent:?}{values:?}").contains(WORD_JOINER), "{name}");
            for n in &nodes {
                for t in &n.text {
                    assert_eq!(t.text, keep_hangul_words(&t.text.replace(WORD_JOINER, "")));
                }
            }
        }
    }
    let save = node(&nodes(&input("result-save-failed", V091)), "PushDocument").document[0].clone();
    assert_eq!(save.title, keep_hangul_words("내 서류에 저장하지 못했어요. 네트워크를 확인해 주세요."));
}

#[test]
fn a_buttons_name_is_its_words_image_descriptions_and_icon_names_so_an_icon_only_button_has_one() {
    let components = json!([
        { "id": "root", "component": "Column", "children": ["b1", "b2"] },
        { "id": "b1", "component": "Button", "child": "ic", "action": { "event": { "name": "share" } } },
        { "id": "ic", "component": "Icon", "name": "share" },
        { "id": "b2", "component": "Button", "child": "row", "action": { "event": { "name": "open" } } },
        { "id": "row", "component": "Row", "children": ["img", "tx"] },
        { "id": "img", "component": "Image", "url": "https://push-be.youngjoon568.workers.dev/api/v1/files/f1", "description": "로고" },
        { "id": "tx", "component": "Text", "text": "열기" },
    ]);
    let labels: Vec<String> = nodes(&frame_card(components))
        .into_iter()
        .flat_map(|n| n.button.into_iter().map(|b| b.label))
        .collect();
    assert_eq!(labels, ["공유", "로고 열기"].map(keep_hangul_words));
}

#[test]
fn a_field_is_named_by_its_label_else_by_its_placeholder_a_date_or_time_field_without_a_label_by_what_it_asks_for() {
    let components = json!([
        { "id": "root", "component": "Column", "children": ["a", "b", "c", "d", "e"] },
        { "id": "a", "component": "TextField", "label": "회사", "value": { "path": "/a" } },
        { "id": "b", "component": "TextField", "label": "", "placeholder": "메모를 남겨 주세요", "value": { "path": "/b" } },
        { "id": "c", "component": "DateTimeInput", "label": "", "enableDate": true, "value": { "path": "/c" } },
        { "id": "d", "component": "DateTimeInput", "label": "", "enableTime": true, "value": { "path": "/d" } },
        { "id": "e", "component": "DateTimeInput", "label": "면접일", "enableDate": true, "enableTime": true, "value": { "path": "/e" } },
    ]);
    let names: Vec<String> = nodes(&frame_card(components))
        .into_iter()
        .flat_map(|n| n.field.into_iter().map(|f| f.name))
        .collect();
    assert_eq!(names, ["회사", "메모를 남겨 주세요", "날짜", "시간", "면접일"].map(keep_hangul_words));
}

#[test]
fn a_closed_button_choice_shows_its_answer_and_no_buttons() {
    for version in A2uiVersion::ALL {
        let approved = choice_of(&input("approval-tool-answered", version));
        assert!(!approved.open);
        assert_eq!(approved.answered, "approved");
        assert_eq!(approved.picked_label, keep_hangul_words("실행"));
        let edit = choice_of(&input("approval-edit-answered", version));
        assert!(!edit.open);
        assert_eq!(edit.answered, "picked");
        assert_eq!(edit.picked_label, keep_hangul_words("되돌리기"));
        let open = choice_of(&input("approval-tool", version));
        assert_eq!(open.answered, "");
        assert_eq!(open.picked_label, "");
    }
}

#[test]
fn a_button_choice_is_dim_and_ignores_presses_while_it_is_not_interactive() {
    let still = ViewInput {
        interactive: false,
        ..input("approval-tool", V091)
    };
    let choice = choice_of(&still);
    assert!(choice.open);
    assert!(!choice.live);
    assert!(choice.buttons.iter().all(|o| o.dim));
    assert!(choice.buttons.iter().all(|o| o.press.kind == PressKind::Ignore));
}
