use serde_json::{json, Value as Json};

use super::fixtures::{fixture, fixture_names, fixture_of, raw_fixture};
use crate::features::a2ui::utils::{resolve_string, resolve_todo_items};
use crate::features::a2ui::{parse_frame, ButtonAction, DocumentAction, Dyn, Node, NodeKind, CATALOG};
use crate::shared::api::contract::A2uiResultActionId;
use crate::shared::api::contract::A2uiVersion;

fn types_of(name: &str) -> Vec<String> {
    fixture(name).root.walk().iter().map(|n| format!("{}:{}", n.id, n.type_name())).collect()
}

fn only(name: &str, type_name: &str) -> Node {
    let surface = fixture(name);
    let found: Vec<Node> = surface.root.walk().into_iter().filter(|n| n.type_name() == type_name).cloned().collect();
    assert_eq!(found.len(), 1, "{name} has one {type_name}");
    found[0].clone()
}

fn frame(components: Json) -> Json {
    json!({
        "type": "a2ui",
        "kind": "result",
        "surfaceId": "s1",
        "messages": [
            { "version": "v0.9.1", "createSurface": { "surfaceId": "s1", "catalogId": "c" } },
            { "version": "v0.9.1", "updateComponents": { "surfaceId": "s1", "components": components } },
            { "version": "v0.9.1", "updateDataModel": { "surfaceId": "s1", "path": "/", "value": {} } },
        ],
    })
}

fn root_of(components: Json) -> Node {
    parse_frame(&frame(components)).unwrap().root
}

#[test]
fn the_catalog_registry_covers_the_25_catalog_components_plus_unsupported_as_the_26th_node_type() {
    assert_eq!(CATALOG.len(), 25);
    assert!(!CATALOG.contains(&"Unsupported"));
}

#[test]
fn every_fixture_of_both_versions_parses_into_a_tree_with_no_fallback_node_keeping_the_frame_kind_and_version() {
    assert!(fixture_names().len() >= 23);
    for version in A2uiVersion::ALL {
        for name in fixture_names() {
            let surface = fixture_of(&name, version);
            let raw = raw_fixture(&name, version);
            assert_eq!(surface.version, version);
            assert_eq!(surface.kind.as_str(), raw["kind"]);
            assert_eq!(surface.surface_id, raw["surfaceId"]);
            assert!(surface.root.walk().iter().all(|n| n.type_name() != "Unsupported"), "{name}");
        }
    }
}

#[test]
fn the_two_protocol_versions_of_a_fixture_normalize_to_the_same_tree_and_data_model() {
    for name in fixture_names() {
        let old = fixture_of(&name, A2uiVersion::V091);
        let next = fixture_of(&name, A2uiVersion::V1);
        assert_eq!((next.root, next.model), (old.root, old.model), "{name}");
    }
}

#[test]
fn each_card_kind_has_the_root_the_server_contract_names() {
    for (name, root) in [
        ("approval-tool", "Column"),
        ("approval-edit", "Column"),
        ("choice-single", "PushChoice"),
        ("diff", "PushDiff"),
        ("fit", "PushFit"),
        ("paper", "PushDocument"),
        ("plan-strategy", "PushPlan"),
        ("result", "Column"),
        ("todo", "PushTodo"),
    ] {
        assert_eq!(fixture(name).root.type_name(), root, "{name}");
    }
    assert_eq!(types_of("approval-edit"), ["root:Column", "title:Text", "diff:PushDiff", "choice:PushChoice"]);
}

#[test]
fn a_surface_title_reads_as_a_heading_in_both_versions_other_text_as_body() {
    for version in A2uiVersion::ALL {
        let surface = fixture_of("approval-site", version);
        let styles: Vec<(String, String)> = surface
            .root
            .walk()
            .into_iter()
            .filter_map(|n| match &n.kind {
                NodeKind::Text { style, .. } => Some((n.id.clone(), style.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(styles, [("title".into(), "heading".into()), ("detail".into(), "body".into())]);
    }
}

#[test]
fn bound_props_resolve_against_the_data_model() {
    let todo = fixture("todo");
    let NodeKind::PushTodo { items } = only("todo", "PushTodo").kind else {
        unreachable!()
    };
    assert_eq!(items, Dyn::Bind("/items".into()));
    let states: Vec<String> = resolve_todo_items(&items, &todo.model).into_iter().map(|i| i.state).collect();
    assert_eq!(states, ["done", "running", "waiting"]);
    let result = fixture("result");
    let summary = result.root.walk().into_iter().find(|n| n.id == "summary").cloned().unwrap();
    let NodeKind::Text { text, .. } = summary.kind else { unreachable!() };
    assert!(resolve_string(Some(&text), &result.model).unwrap().starts_with("다 됐어요!"));
}

#[test]
fn display_cards_keep_their_content() {
    let NodeKind::PushDiff(diff) = only("diff", "PushDiff").kind else {
        unreachable!()
    };
    assert_eq!(diff.lines.iter().map(|l| l.sign.as_str()).collect::<Vec<_>>(), ["-", "+"]);
    let NodeKind::PushDiff(edit) = only("approval-edit", "PushDiff").kind else {
        unreachable!()
    };
    assert_eq!(edit.document_id.as_deref(), Some("00000000-0000-4000-8000-00000000d0c1"));
    let NodeKind::PushFit(fit) = only("fit", "PushFit").kind else {
        unreachable!()
    };
    assert_eq!(
        (fit.score.as_str(), fit.locked, fit.missing.clone()),
        ("6.9", false, vec!["Kafka".into(), "MSA".into()])
    );
    assert_eq!(fit.items.len(), 5);
    let NodeKind::PushFit(locked) = only("fit-locked", "PushFit").kind else {
        unreachable!()
    };
    assert!(locked.locked && locked.items.is_empty());
    let NodeKind::PushFit(boost) = only("fit-boost", "PushFit").kind else {
        unreachable!()
    };
    assert_eq!(boost.rounds.len(), 1);
    let NodeKind::PushDocument(paper) = only("paper", "PushDocument").kind else {
        unreachable!()
    };
    assert_eq!((paper.status.as_str(), paper.share, paper.actions.len()), ("writing", false, 0));
    let NodeKind::PushDocument(failed) = only("result-save-failed", "PushDocument").kind else {
        unreachable!()
    };
    assert_eq!(
        failed.actions,
        [DocumentAction {
            id: A2uiResultActionId::RetrySave,
            label: "다시 저장하기".into()
        }]
    );
    let NodeKind::PushPlan(plan) = only("plan-feedback", "PushPlan").kind else {
        unreachable!()
    };
    assert_eq!(plan.rows.iter().map(|r| r.tone.as_str()).collect::<Vec<_>>(), ["accent", "accent"]);
}

#[test]
fn a_document_keeps_only_allowlisted_actions_and_drops_their_method_and_path() {
    let root = root_of(json!([{
        "id": "root", "component": "PushDocument", "status": "done", "title": "t", "name": "n",
        "actions": [
            { "id": "convert", "label": "변환", "method": "POST", "path": "/api/v1/documents/d1/profile" },
            { "id": "delete_account", "label": "x", "method": "DELETE", "path": "/api/v1/me" },
        ],
    }]));
    let NodeKind::PushDocument(doc) = root.kind else { unreachable!() };
    assert_eq!(
        doc.actions,
        [DocumentAction {
            id: A2uiResultActionId::Convert,
            label: "변환".into()
        }]
    );
}

#[test]
fn an_unknown_missing_self_containing_or_malformed_component_becomes_a_fallback_node_and_its_siblings_still_render() {
    let root = root_of(json!([
        { "id": "root", "component": "Column", "children": ["ok", "future", "ghost", "bad", "loop"] },
        { "id": "ok", "component": "Text", "text": "hi" },
        { "id": "future", "component": "PushQuiz", "question": "?" },
        { "id": "bad", "component": "PushFit", "score": 6.9, "sentence": "s" },
        { "id": "loop", "component": "Card", "child": "loop" },
    ]));
    let NodeKind::Column { children, .. } = &root.kind else { unreachable!() };
    let names: Vec<String> = children
        .iter()
        .map(|c| match &c.kind {
            NodeKind::Unsupported { component, .. } => format!("{}:{component}", c.id),
            _ => c.type_name().into(),
        })
        .collect();
    assert_eq!(names, ["Text", "future:PushQuiz", "ghost:", "bad:PushFit", "Card"]);
    let NodeKind::Card { child } = &children[4].kind else { unreachable!() };
    assert_eq!(child.type_name(), "Unsupported");
    let NodeKind::Unsupported { reason, .. } = &children[3].kind else {
        unreachable!()
    };
    assert_eq!(reason, "score: expected a string");
}

#[test]
fn template_children_fall_back_instead_of_guessing_per_item_scope() {
    let root = root_of(json!([{ "id": "root", "component": "List", "children": { "componentId": "row", "path": "/rows" } }]));
    assert_eq!(
        root.kind,
        NodeKind::Unsupported {
            component: "List".into(),
            reason: "children: template children are not supported".into()
        }
    );
}

#[test]
fn basic_catalog_components_normalize_their_bindings_and_child_references() {
    let root = root_of(json!([
        { "id": "root", "component": "Card", "child": "btn" },
        { "id": "btn", "component": "Button", "child": "label", "variant": "primary",
          "action": { "event": { "name": "go", "context": { "q": { "path": "/q" }, "n": 1 } } } },
        { "id": "label", "component": "Text", "text": { "path": "/label" }, "variant": "caption" },
    ]));
    let label = Node {
        id: "label".into(),
        weight: None,
        kind: NodeKind::Text {
            text: Dyn::Bind("/label".into()),
            style: "caption".into(),
        },
    };
    let button = Node {
        id: "btn".into(),
        weight: None,
        kind: NodeKind::Button {
            child: Box::new(label),
            variant: "primary".into(),
            action: ButtonAction {
                name: "go".into(),
                context: [("q".to_string(), Dyn::Bind("/q".into())), ("n".to_string(), Dyn::Lit(json!(1)))].into(),
            },
        },
    };
    assert_eq!(
        root,
        Node {
            id: "root".into(),
            weight: None,
            kind: NodeKind::Card { child: Box::new(button) }
        }
    );
}

#[test]
fn a_binding_uses_the_key_of_its_own_protocol_version() {
    let mut v1 = raw_fixture("todo", A2uiVersion::V1);
    let messages = v1["messages"].as_array_mut().unwrap();
    let update = messages.iter_mut().find(|m| m.get("updateComponents").is_some()).unwrap();
    update["updateComponents"]["components"][0]["items"] = json!({ "path": "/items" });
    assert_eq!(parse_frame(&v1).unwrap().root.type_name(), "Unsupported");
}

#[test]
fn frames_that_break_the_envelope_are_rejected_with_a_reason() {
    let base = frame(json!([]));
    let with = |key: &str, value: Json| {
        let mut f = base.clone();
        f[key] = value;
        f
    };
    let mut mixed = base["messages"].as_array().unwrap().clone();
    mixed.insert(0, json!({ "version": "1.0", "updateComponents": { "surfaceId": "s1", "components": [] } }));
    let bad = [
        ("not an object", json!("x")),
        ("another type", with("type", json!("token"))),
        ("unknown kind", with("kind", json!("quiz"))),
        ("no surfaceId", with("surfaceId", json!(""))),
        (
            "unknown version",
            with("messages", json!([{ "version": "2.0", "createSurface": { "surfaceId": "s1" } }])),
        ),
        ("mixed versions", with("messages", Json::Array(mixed))),
        (
            "other surface",
            with(
                "messages",
                json!([{ "version": "v0.9.1", "updateComponents": { "surfaceId": "s2", "components": [] } }]),
            ),
        ),
        (
            "no components",
            with(
                "messages",
                json!([{ "version": "v0.9.1", "createSurface": { "surfaceId": "s1", "catalogId": "c" } }]),
            ),
        ),
    ];
    for (label, input) in bad {
        assert!(parse_frame(&input).is_err(), "{label}");
    }
    assert_eq!(parse_frame(&with("kind", json!("quiz"))).unwrap_err(), "unknown card kind quiz");
}
