use serde_json::Value as Json;

use crate::shared::api::contract::read::{flag, text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusWire {
    pub enabled: bool,
    pub connected: bool,
    pub account_login: String,
    pub user_authorized: bool,
    pub user_login: String,
}

pub fn status(v: &Json) -> StatusWire {
    StatusWire {
        enabled: flag(v, "enabled"),
        connected: flag(v, "connected"),
        account_login: text(v, "accountLogin"),
        user_authorized: flag(v, "userAuthorized"),
        user_login: text(v, "userLogin"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallWire {
    pub install_url: String,
    pub state: String,
}

pub fn install(v: &Json) -> Option<InstallWire> {
    let install_url = text(v, "installUrl");
    let state = text(v, "state");
    if install_url.is_empty() || state.is_empty() {
        return None;
    }
    Some(InstallWire { install_url, state })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizeWire {
    pub authorize_url: String,
    pub state: String,
}

pub fn authorize(v: &Json) -> Option<AuthorizeWire> {
    let authorize_url = text(v, "authorizeUrl");
    let state = text(v, "state");
    if authorize_url.is_empty() || state.is_empty() {
        return None;
    }
    Some(AuthorizeWire { authorize_url, state })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoWire {
    pub full_name: String,
    pub private: bool,
    pub default_branch: String,
}

pub fn repos(v: &Json) -> Vec<RepoWire> {
    v.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let full_name = text(item, "fullName");
                    if full_name.is_empty() {
                        return None;
                    }
                    Some(RepoWire {
                        full_name,
                        private: flag(item, "private"),
                        default_branch: text(item, "defaultBranch"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_status_reads_only_the_contract_fields() {
        let status = status(&json!({
            "enabled": true,
            "connected": true,
            "installationId": 7,
            "accountLogin": "octocat",
            "connectedAt": "2026-12-16T00:00:00Z",
            "userAuthorized": true,
            "userLogin": "mona"
        }));
        assert_eq!(
            status,
            StatusWire {
                enabled: true,
                connected: true,
                account_login: "octocat".into(),
                user_authorized: true,
                user_login: "mona".into()
            }
        );
    }

    #[test]
    fn a_missing_or_null_account_login_is_empty() {
        let status = status(&json!({ "enabled": false, "connected": false, "accountLogin": null, "userLogin": null }));
        assert_eq!(status.account_login, "");
        assert_eq!(status.user_login, "");
        assert!(!status.user_authorized);
    }

    #[test]
    fn the_install_needs_both_url_and_state() {
        assert_eq!(
            install(&json!({ "installUrl": "https://github.com/apps/p/installations/new?state=s", "state": "s", "expiresAt": "x" })),
            Some(InstallWire {
                install_url: "https://github.com/apps/p/installations/new?state=s".into(),
                state: "s".into()
            })
        );
        assert_eq!(install(&json!({ "installUrl": "https://github.com/x" })), None);
    }

    #[test]
    fn the_authorize_response_needs_url_and_state() {
        assert_eq!(
            authorize(&json!({ "authorizeUrl": "https://github.com/login/oauth/authorize?state=s", "state": "s", "expiresAt": "x" })),
            Some(AuthorizeWire {
                authorize_url: "https://github.com/login/oauth/authorize?state=s".into(),
                state: "s".into()
            })
        );
        assert_eq!(authorize(&json!({ "state": "s" })), None);
    }

    #[test]
    fn repos_keep_full_name_visibility_and_default_branch() {
        let repos = repos(&json!([
            { "fullName": "push-bot/app", "private": false, "defaultBranch": "main" },
            { "fullName": "push-bot/secret", "private": true, "defaultBranch": "develop" },
            { "private": true }
        ]));
        assert_eq!(repos.len(), 2);
        assert_eq!(
            repos[0],
            RepoWire {
                full_name: "push-bot/app".into(),
                private: false,
                default_branch: "main".into()
            }
        );
        assert!(repos[1].private);
    }
}
