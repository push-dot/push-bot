use serde_json::json;

use super::api::{plugin_action_path, plugins};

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
