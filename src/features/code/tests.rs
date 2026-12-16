use serde_json::json;

use super::api::{message, messages, plugin_action_path, plugins};

#[test]
fn messages_keep_their_attachments_and_default_to_none() {
    let body = json!({"messages": [
        {"id": "m1", "role": "user", "body": "x", "attachments": [
            {"id": "a1", "name": "r.pdf", "mediaType": "application/pdf", "kind": "pdf", "sizeBytes": 1234, "createdAt": "t"}
        ]},
        {"id": "m2", "role": "assistant", "body": "y"}
    ]});
    let items = messages(&body);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].attachments.len(), 1);
    assert_eq!(items[0].attachments[0].id, "a1");
    assert_eq!(items[0].attachments[0].kind, "pdf");
    assert_eq!(items[0].attachments[0].size_bytes, 1234.0);
    assert!(items[1].attachments.is_empty());
    assert!(message(&json!({"id": "m3", "role": "user", "body": "z"})).unwrap().attachments.is_empty());
}

#[test]
fn a_plugin_list_keeps_install_and_enable_flags() {
    let body = json!([
        {
            "id": "push-app",
            "name": "Push App",
            "description": "tools",
            "kind": "tools",
            "installed": true,
            "enabled": true,
            "ready": true
        },
        {
            "id": "pstack",
            "name": "pstack",
            "description": "skill",
            "kind": "skill",
            "installed": false,
            "enabled": false,
            "ready": false
        },
        { "name": "skipped" }
    ]);
    let items = plugins(&body);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, "push-app");
    assert!(items[0].installed && items[0].enabled && items[0].ready);
    assert_eq!(items[1].id, "pstack");
    assert!(!items[1].installed && !items[1].enabled);
}

#[test]
fn plugin_actions_post_under_the_code_plugins_path() {
    assert_eq!(plugin_action_path("push-app", "install"), "code/plugins/push-app/install");
    assert_eq!(plugin_action_path("pstack", "enable"), "code/plugins/pstack/enable");
    assert_eq!(plugin_action_path("superpowers", "disable"), "code/plugins/superpowers/disable");
    assert_eq!(plugin_action_path("push-app", "uninstall"), "code/plugins/push-app/uninstall");
    assert_eq!(plugin_action_path("a b", "install"), "code/plugins/a%20b/install");
}
