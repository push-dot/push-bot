use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_runner::{DataError, Store, Value};

use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::runtime::Start;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::github::api::{
    authorize as read_authorize, delete_status, get_repos, get_status, install as read_install, post_authorize, post_install, repos as read_repos,
    status as read_status, CALLBACK,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;

pub const SOURCES: [&str; 5] = ["githubIntegration", "githubInstall", "githubAuthorize", "githubRepos", "githubDisconnect"];

pub const CONNECT_FAILED: &str = "GitHub를 연결하지 못했어요. 잠시 뒤에 다시 연결해 주세요.";
pub const DISCONNECT_FAILED: &str = "GitHub 연결을 해제하지 못했어요.";
pub const NOT_CONFIGURED: &str = "지금은 GitHub 연결을 쓸 수 없어요.";
pub const STATUS_FAILED: &str = "GitHub 상태를 불러오지 못했어요.";
pub const REPOS_FAILED: &str = "저장소를 불러오지 못했어요.";

fn reply_value(ok: bool, error: String, configured: bool, needs_install: bool) -> Value {
    shapes::GitHubReply {
        ok,
        error,
        configured,
        needs_install,
    }
    .to_value()
}

fn status_view(language: &str, got: Fetched) -> Result<Value, ApiFailure> {
    let status = match got {
        Ok(Some(body)) => {
            let status = read_status(&body);
            shapes::GitHubStatus {
                loaded: true,
                enabled: status.enabled,
                connected: status.connected,
                account_login: status.account_login,
                user_authorized: status.user_authorized,
                user_login: status.user_login,
                error: String::new(),
            }
        }
        Ok(None) => shapes::GitHubStatus {
            loaded: true,
            enabled: false,
            connected: false,
            account_login: String::new(),
            user_authorized: false,
            user_login: String::new(),
            error: String::new(),
        },
        Err(_) => shapes::GitHubStatus {
            loaded: true,
            enabled: false,
            connected: false,
            account_login: String::new(),
            user_authorized: false,
            user_login: String::new(),
            error: catalog_text(language, "github.statusFailed", &[]),
        },
    };
    Ok(status.to_value())
}

fn repos_view(language: &str, got: Fetched) -> Result<Value, ApiFailure> {
    let repos = match got {
        Ok(Some(body)) => shapes::GitHubRepos {
            loaded: true,
            connected: true,
            items: read_repos(&body)
                .into_iter()
                .map(|repo| shapes::GitHubRepo {
                    full_name: repo.full_name,
                    is_private: repo.private,
                    default_branch: repo.default_branch,
                })
                .collect(),
            error: String::new(),
        },
        Ok(None) => shapes::GitHubRepos {
            loaded: true,
            connected: true,
            items: vec![],
            error: String::new(),
        },
        Err(failure) if failure.code == "GITHUB_NOT_CONNECTED" => shapes::GitHubRepos {
            loaded: true,
            connected: false,
            items: vec![],
            error: String::new(),
        },
        Err(_) => shapes::GitHubRepos {
            loaded: true,
            connected: true,
            items: vec![],
            error: catalog_text(language, "github.reposFailed", &[]),
        },
    };
    Ok(repos.to_value())
}

fn disconnect_view(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply_value(true, String::new(), true, false),
        Err(_) => reply_value(false, catalog_text(language, "github.disconnectFailed", &[]), true, false),
    }
}

fn callback_status(callback: &str) -> Option<String> {
    url::Url::parse(callback)
        .ok()?
        .query_pairs()
        .find(|(name, _)| name == "status")
        .map(|(_, value)| value.into_owned())
}

fn done(reply: Value) -> Next {
    Next::Done(Reply::Answer(Ok(reply)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthKind {
    Install,
    Authorize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthStep {
    Start,
    Authorizing,
}

#[derive(Debug)]
pub struct GitHubAuth {
    kind: AuthKind,
    step: AuthStep,
}

impl GitHubAuth {
    pub fn install() -> GitHubAuth {
        GitHubAuth {
            kind: AuthKind::Install,
            step: AuthStep::Start,
        }
    }

    pub fn authorize() -> GitHubAuth {
        GitHubAuth {
            kind: AuthKind::Authorize,
            step: AuthStep::Start,
        }
    }

    fn request(&self) -> Next {
        match self.kind {
            AuthKind::Install => post_install(),
            AuthKind::Authorize => post_authorize(),
        }
    }

    fn started(&self, body: &serde_json::Value) -> Option<(String, String)> {
        match self.kind {
            AuthKind::Install => read_install(body).map(|install| (install.install_url, install.state)),
            AuthKind::Authorize => read_authorize(body).map(|authorize| (authorize.authorize_url, authorize.state)),
        }
    }

    fn failed(&self, app: &App, failure: ApiFailure) -> Value {
        match (self.kind, failure.code.as_str()) {
            (AuthKind::Install, "NOT_CONFIGURED") => reply_value(false, app_text(app, "github.unavailable", &[]), false, false),
            (AuthKind::Authorize, "GITHUB_NOT_CONNECTED") => reply_value(false, String::new(), true, true),
            _ => reply_value(false, app_text(app, "github.connectFailed", &[]), true, false),
        }
    }
}

impl Flow for GitHubAuth {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, AuthStep::Authorizing) {
            AuthStep::Start => self.request(),
            AuthStep::Authorizing => match got {
                Got::Api(result) => match data_of(Got::Api(result)) {
                    Ok(Some(body)) => match self.started(&body) {
                        Some((url, state)) => Next::Need(Need::Native(open_auth_session(&url, CALLBACK, &state, false))),
                        None => done(reply_value(false, app_text(app, "github.connectFailed", &[]), true, false)),
                    },
                    Ok(None) => done(reply_value(false, app_text(app, "github.connectFailed", &[]), true, false)),
                    Err(failure) => done(self.failed(app, failure)),
                },
                Got::Native(outcome) => match auth_reply(&outcome) {
                    Ok(callback) => match callback_status(&callback).as_deref() {
                        Some("connected") | Some("updated") | Some("authorized") => done(reply_value(true, String::new(), true, false)),
                        _ => done(reply_value(false, app_text(app, "github.connectFailed", &[]), true, false)),
                    },
                    Err((499, _)) => done(reply_value(false, String::new(), true, false)),
                    Err(_) => done(reply_value(false, app_text(app, "github.connectFailed", &[]), true, false)),
                },
                _ => done(reply_value(false, app_text(app, "github.connectFailed", &[]), true, false)),
            },
        }
    }
}

fn flow(steps: Steps) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(steps))))
}

pub fn start(_app: &mut App, _store: &mut Store, source: &str, _args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "githubIntegration" => flow(Steps::new(vec![get_status()], |app, _, _, mut got| status_view(&app.language, got.remove(0)))),
        "githubInstall" => Some(Ok(Start::Flow(Box::new(GitHubAuth::install())))),
        "githubAuthorize" => Some(Ok(Start::Flow(Box::new(GitHubAuth::authorize())))),
        "githubRepos" => flow(Steps::new(vec![get_repos()], |app, _, _, mut got| repos_view(&app.language, got.remove(0)))),
        "githubDisconnect" => flow(Steps::new(vec![delete_status()], |app, _, _, mut got| {
            Ok(disconnect_view(&app.language, got.remove(0)))
        })),
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|failure| data_failed(&failure.message)),
        _ => Err(data_failed("not a github answer")),
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Response};
    use serde_json::{json, Value as Json};

    use super::*;
    use crate::app::world::{World, BASE};
    use crate::shared::testing::{reply, shape_json};

    fn answer(reply: Reply) -> (bool, String, bool, bool) {
        let Reply::Answer(Ok(value)) = reply else {
            panic!("expected an answer, got {reply:?}")
        };
        let parsed = shape_json("GitHubReply", &value);
        (
            parsed["ok"].as_bool().unwrap_or_default(),
            parsed["error"].as_str().unwrap_or_default().to_string(),
            parsed["configured"].as_bool().unwrap_or_default(),
            parsed["needsInstall"].as_bool().unwrap_or_default(),
        )
    }

    fn callback(status: &str, state: &str) -> Outcome {
        Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: format!("push://integrations/github/callback?status={status}&state={state}").into_bytes(),
        })
    }

    fn auth_world(path: &'static str, url: &'static str, auth: Outcome) -> World {
        World::new(&[], move |r: &exact_runner::Request| {
            let request_path = r.url.replace(BASE, "");
            Some(if request_path == path {
                reply(
                    200,
                    json!({ "data": { "installUrl": url, "authorizeUrl": url, "state": "s1", "expiresAt": "x" } }),
                )
            } else if r.is_auth() {
                auth.clone()
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        })
    }

    #[test]
    fn install_opens_the_auth_session_with_the_callback_and_state_then_reads_connected() {
        let url = "https://github.com/apps/push/installations/new?state=s1";
        let mut world = auth_world("/integrations/github/install", url, callback("connected", "s1"));
        assert_eq!(answer(world.run(GitHubAuth::install())), (true, String::new(), true, false));
        assert_eq!(world.paths(), ["POST /integrations/github/install", "POST exact-auth:"]);
        let auth: Json = world.calls[1].body.clone();
        assert_eq!(auth["url"], url);
        assert_eq!(auth["callback"], CALLBACK);
        assert_eq!(auth["state"], "s1");
    }

    #[test]
    fn an_updated_install_is_also_success() {
        let mut world = auth_world(
            "/integrations/github/install",
            "https://github.com/apps/push/installations/new?state=s1",
            callback("updated", "s1"),
        );
        assert_eq!(answer(world.run(GitHubAuth::install())), (true, String::new(), true, false));
    }

    #[test]
    fn authorize_opens_the_authorize_url_and_accepts_the_authorized_callback() {
        let url = "https://github.com/login/oauth/authorize?state=s1";
        let mut world = auth_world("/integrations/github/authorize", url, callback("authorized", "s1"));
        assert_eq!(answer(world.run(GitHubAuth::authorize())), (true, String::new(), true, false));
        assert_eq!(world.paths(), ["POST /integrations/github/authorize", "POST exact-auth:"]);
        let auth: Json = world.calls[1].body.clone();
        assert_eq!(auth["url"], url);
        assert_eq!(auth["callback"], CALLBACK);
        assert_eq!(auth["state"], "s1");
    }

    #[test]
    fn authorize_without_an_installation_goes_back_to_the_install_step() {
        let mut world = World::new(&[], |r: &exact_runner::Request| {
            Some(if r.url.ends_with("/integrations/github/authorize") {
                reply(409, json!({ "error": { "code": "GITHUB_NOT_CONNECTED", "message": "no installation" } }))
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        });
        assert_eq!(answer(world.run(GitHubAuth::authorize())), (false, String::new(), true, true));
    }

    #[test]
    fn a_dismissed_auth_session_is_quiet() {
        let mut world = auth_world(
            "/integrations/github/install",
            "https://github.com/apps/push/installations/new?state=s1",
            Outcome::Response(Response {
                status: 499,
                headers: vec![],
                body: b"cancelled".to_vec(),
            }),
        );
        assert_eq!(answer(world.run(GitHubAuth::install())), (false, String::new(), true, false));
    }

    #[test]
    fn an_error_callback_keeps_the_modal_with_a_korean_message() {
        let mut world = auth_world(
            "/integrations/github/install",
            "https://github.com/apps/push/installations/new?state=s1",
            callback("error", "s1"),
        );
        assert_eq!(answer(world.run(GitHubAuth::install())), (false, CONNECT_FAILED.into(), true, false));
    }

    #[test]
    fn a_callback_without_a_known_status_is_a_failure() {
        let mut world = auth_world(
            "/integrations/github/install",
            "https://github.com/apps/push/installations/new?state=s1",
            callback("denied", "s1"),
        );
        assert_eq!(answer(world.run(GitHubAuth::install())), (false, CONNECT_FAILED.into(), true, false));
    }

    #[test]
    fn an_unconfigured_server_disables_the_action() {
        let mut world = World::new(&[], |r: &exact_runner::Request| {
            Some(if r.url.ends_with("/integrations/github/install") {
                reply(503, json!({ "error": { "code": "NOT_CONFIGURED", "message": "github app is not configured" } }))
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        });
        let (ok, error, configured, _) = answer(world.run(GitHubAuth::install()));
        assert!(!ok);
        assert_eq!(error, NOT_CONFIGURED);
        assert!(!configured);
    }

    #[test]
    fn a_network_failure_reads_as_the_short_korean_message() {
        let mut world = World::new(&[], |r: &exact_runner::Request| {
            Some(if r.url.ends_with("/integrations/github/install") {
                reply(
                    200,
                    json!({ "data": { "installUrl": "https://github.com/apps/push/installations/new?state=s1", "state": "s1", "expiresAt": "x" } }),
                )
            } else if r.is_auth() {
                Outcome::Failed {
                    kind: exact_runner::FailureKind::Network,
                    message: "offline".into(),
                }
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        });
        assert_eq!(answer(world.run(GitHubAuth::install())), (false, CONNECT_FAILED.into(), true, false));
    }

    #[test]
    fn the_status_reads_the_connected_account_and_user() {
        let value = status_view(
            "ko",
            Ok(Some(json!({
                "enabled": true,
                "connected": true,
                "installationId": 7,
                "accountLogin": "octocat",
                "connectedAt": "2026-12-16T00:00:00Z",
                "userAuthorized": true,
                "userLogin": "mona"
            }))),
        )
        .expect("status");
        let parsed = shape_json("GitHubStatus", &value);
        assert_eq!(parsed["enabled"], true);
        assert_eq!(parsed["connected"], true);
        assert_eq!(parsed["accountLogin"], "octocat");
        assert_eq!(parsed["userAuthorized"], true);
        assert_eq!(parsed["userLogin"], "mona");
    }

    #[test]
    fn a_failed_status_read_keeps_the_screen_usable() {
        let failure = ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Network,
            status: 0,
            code: "NETWORK".into(),
            message: String::new(),
            user_message: None,
            details: None,
        };
        let value = status_view("ko", Err(failure)).expect("status");
        let parsed = shape_json("GitHubStatus", &value);
        assert_eq!(parsed["connected"], false);
        assert_eq!(parsed["error"], STATUS_FAILED);
    }

    #[test]
    fn repos_read_full_name_visibility_and_default_branch() {
        let value = repos_view(
            "ko",
            Ok(Some(json!([
                { "fullName": "push-bot/app", "private": false, "defaultBranch": "main" },
                { "fullName": "push-bot/secret", "private": true, "defaultBranch": "develop" }
            ]))),
        )
        .expect("repos");
        let parsed = shape_json("GitHubRepos", &value);
        assert_eq!(parsed["connected"], true);
        assert_eq!(parsed["items"][0]["fullName"], "push-bot/app");
        assert_eq!(parsed["items"][1]["isPrivate"], true);
        assert_eq!(parsed["items"][1]["defaultBranch"], "develop");
    }

    #[test]
    fn repos_without_an_installation_are_not_connected() {
        let failure = ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Conflict,
            status: 409,
            code: "GITHUB_NOT_CONNECTED".into(),
            message: "no installation".into(),
            user_message: None,
            details: None,
        };
        let value = repos_view("ko", Err(failure)).expect("repos");
        let parsed = shape_json("GitHubRepos", &value);
        assert_eq!(parsed["connected"], false);
        assert_eq!(parsed["items"], json!([]));
    }
}
