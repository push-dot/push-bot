use crate::app::flow::{data_of, Got, Next};
use crate::app::App;
use crate::features::code::api::{
    action as read_action, action_approve_need, action_discard_need, approve_need, discard_need, get_actions_need, get_publish_need, publish as read_publish,
    ActionErrorWire, ActionWire, PublishErrorWire,
};
use crate::features::code::constants::{
    ACTION_BRANCH_PROTECTED, ACTION_CHECKS_FAILING, ACTION_DISCARD_FAILED, ACTION_FAILED, ACTION_GITHUB_CALL_FAILED, ACTION_GITHUB_NOT_CONNECTED,
    ACTION_GITHUB_PERMISSION_REQUIRED, ACTION_GITHUB_REPO_NOT_ALLOWED, ACTION_NETWORK, ACTION_NOT_PENDING, ACTION_PR_NOT_FROM_SESSION, ACTION_PR_NOT_MERGEABLE,
    BRANCH_PROTECTED, CHECKS_FAILING, GITHUB_CALL_FAILED, GITHUB_NOT_CONNECTED, GITHUB_PERMISSION_REQUIRED, GITHUB_PUSH_FAILED, GITHUB_REPO_NOT_ALLOWED,
    PR_NOT_FROM_SESSION, PR_NOT_MERGEABLE, PUBLISH_DISCARD_FAILED, PUBLISH_GITHUB_NOT_CONNECTED, PUBLISH_NETWORK, PUBLISH_NOT_PENDING, PUBLISH_PUSH_FAILED,
};
use crate::features::code::sources::session::frames::{apply_actions, apply_publish};
use crate::features::code::sources::session::view::{answer, View};
use crate::shared::api::errors::{failure_text, ApiFailure};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use exact_runner::Store;

pub struct PublishAction {
    route: String,
    approve: bool,
    at: ActionStep,
}

#[derive(Clone, Copy, PartialEq)]
enum ActionStep {
    Start,
    Send,
    Reread,
}

impl PublishAction {
    pub fn approve(route: &str) -> PublishAction {
        PublishAction {
            route: route.into(),
            approve: true,
            at: ActionStep::Start,
        }
    }

    pub fn discard(route: &str) -> PublishAction {
        PublishAction {
            route: route.into(),
            approve: false,
            at: ActionStep::Start,
        }
    }

    fn done(&self, app: &mut App) -> Next {
        let view = app.code().slot(&self.route).view.clone();
        answer(&view)
    }

    fn fail(&self, app: &mut App, failure: &ApiFailure) -> Next {
        let not_connected = app_text(app, PUBLISH_GITHUB_NOT_CONNECTED, &[]);
        let push_failed = app_text(app, PUBLISH_PUSH_FAILED, &[]);
        let network = app_text(app, PUBLISH_NETWORK, &[]);
        let language = app.language.clone();
        let slot = app.code().slot(&self.route);
        if failure.code == GITHUB_NOT_CONNECTED {
            slot.view.publish_error = not_connected;
        } else if failure.code == GITHUB_PUSH_FAILED || (self.approve && failure.status == 502) {
            if slot.view.has_publish {
                slot.view.publish.status = "FAILED".into();
                slot.view.publish.error = PublishErrorWire {
                    code: GITHUB_PUSH_FAILED.into(),
                    message: push_failed,
                };
                slot.view.publish_error.clear();
            } else {
                slot.view.publish_error = push_failed;
            }
        } else if failure.status == 0 {
            slot.view.publish_error = network;
        } else {
            slot.view.publish_error = failure_text(&language, &failure, if self.approve { PUBLISH_PUSH_FAILED } else { PUBLISH_DISCARD_FAILED });
        }
        slot.view.bump();
        self.done(app)
    }
}

impl crate::app::flow::Flow for PublishAction {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, ActionStep::Start), got) {
            (ActionStep::Start, _) => {
                let id = app.code().slot(&route).view.id.clone();
                if id.is_empty() {
                    return self.done(app);
                }
                self.at = ActionStep::Send;
                if self.approve {
                    approve_need(&id)
                } else {
                    discard_need(&id)
                }
            }
            (ActionStep::Send, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => {
                    let parsed = read_publish(&body);
                    let slot = app.code().slot(&route);
                    match parsed {
                        Some(publish) => {
                            slot.view.publish = publish;
                            slot.view.has_publish = true;
                            slot.view.publish_error.clear();
                        }
                        None => {
                            slot.view.publish_error = if self.approve {
                                catalog_text(&slot.view.language, PUBLISH_PUSH_FAILED, &[])
                            } else {
                                catalog_text(&slot.view.language, PUBLISH_DISCARD_FAILED, &[])
                            };
                        }
                    }
                    slot.view.bump();
                    self.done(app)
                }
                Ok(None) => {
                    let text = if self.approve {
                        app_text(app, PUBLISH_PUSH_FAILED, &[])
                    } else {
                        app_text(app, PUBLISH_DISCARD_FAILED, &[])
                    };
                    let slot = app.code().slot(&route);
                    slot.view.publish_error = text;
                    slot.view.bump();
                    self.done(app)
                }
                Err(failure) if failure.code == PUBLISH_NOT_PENDING => {
                    let id = app.code().slot(&route).view.id.clone();
                    if id.is_empty() {
                        return self.done(app);
                    }
                    self.at = ActionStep::Reread;
                    get_publish_need(&id)
                }
                Err(failure) => self.fail(app, &failure),
            },
            (ActionStep::Reread, Got::Api(result)) => {
                let slot = app.code().slot(&route);
                apply_publish(&mut slot.view, data_of(Got::Api(result)));
                slot.view.bump();
                self.done(app)
            }
            _ => self.done(app),
        }
    }
}

fn action_mut<'a>(view: &'a mut View, id: &str) -> Option<&'a mut ActionWire> {
    view.actions.iter_mut().find(|action| action.id == id)
}

fn set_action_client_error(view: &mut View, id: &str, text: String) {
    if let Some(action) = action_mut(view, id) {
        action.client_error = text;
    }
}

pub(super) fn set_action_failure(language: &str, view: &mut View, id: &str, approve: bool, failure: &ApiFailure) {
    let Some(action) = action_mut(view, id) else {
        return;
    };
    if failure.code == GITHUB_NOT_CONNECTED {
        action.client_error = catalog_text(language, ACTION_GITHUB_NOT_CONNECTED, &[]);
    } else if failure.code == PR_NOT_FROM_SESSION {
        action.client_error = catalog_text(language, ACTION_PR_NOT_FROM_SESSION, &[]);
    } else if failure.code == PR_NOT_MERGEABLE {
        action.client_error = catalog_text(language, ACTION_PR_NOT_MERGEABLE, &[]);
    } else if failure.code == CHECKS_FAILING {
        action.client_error = catalog_text(language, ACTION_CHECKS_FAILING, &[]);
    } else if failure.code == BRANCH_PROTECTED {
        action.client_error = catalog_text(language, ACTION_BRANCH_PROTECTED, &[]);
    } else if failure.code == GITHUB_PERMISSION_REQUIRED {
        action.client_error = catalog_text(language, ACTION_GITHUB_PERMISSION_REQUIRED, &[]);
    } else if failure.code == GITHUB_REPO_NOT_ALLOWED {
        action.client_error = catalog_text(language, ACTION_GITHUB_REPO_NOT_ALLOWED, &[]);
    } else if failure.code == GITHUB_CALL_FAILED || failure.status == 502 {
        action.status = "FAILED".into();
        action.error = ActionErrorWire {
            code: GITHUB_CALL_FAILED.into(),
            message: catalog_text(language, ACTION_GITHUB_CALL_FAILED, &[]),
        };
        action.client_error.clear();
    } else if failure.status == 0 {
        action.client_error = catalog_text(language, ACTION_NETWORK, &[]);
    } else {
        action.client_error = if approve {
            catalog_text(language, ACTION_FAILED, &[])
        } else {
            catalog_text(language, ACTION_DISCARD_FAILED, &[])
        };
    }
}

pub struct ActionDecision {
    route: String,
    action_id: String,
    approve: bool,
    at: ActionStep,
}

impl ActionDecision {
    pub fn approve(route: &str, action_id: &str) -> ActionDecision {
        ActionDecision {
            route: route.into(),
            action_id: action_id.into(),
            approve: true,
            at: ActionStep::Start,
        }
    }

    pub fn discard(route: &str, action_id: &str) -> ActionDecision {
        ActionDecision {
            route: route.into(),
            action_id: action_id.into(),
            approve: false,
            at: ActionStep::Start,
        }
    }

    fn done(&self, app: &mut App) -> Next {
        let view = app.code().slot(&self.route).view.clone();
        answer(&view)
    }

    fn fail(&self, app: &mut App, failure: &ApiFailure) -> Next {
        let language = app.language.clone();
        let slot = app.code().slot(&self.route);
        set_action_failure(&language, &mut slot.view, &self.action_id, self.approve, failure);
        slot.view.bump();
        self.done(app)
    }
}

impl crate::app::flow::Flow for ActionDecision {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, ActionStep::Start), got) {
            (ActionStep::Start, _) => {
                let id = app.code().slot(&route).view.id.clone();
                if id.is_empty() || self.action_id.is_empty() {
                    return self.done(app);
                }
                self.at = ActionStep::Send;
                if self.approve {
                    action_approve_need(&id, &self.action_id)
                } else {
                    action_discard_need(&id, &self.action_id)
                }
            }
            (ActionStep::Send, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => {
                    let parsed = read_action(&body);
                    let slot = app.code().slot(&route);
                    match parsed {
                        Some(action) => {
                            if let Some(existing) = action_mut(&mut slot.view, &self.action_id) {
                                *existing = action;
                            } else {
                                slot.view.actions.insert(0, action);
                            }
                        }
                        None => {
                            let text = if self.approve {
                                catalog_text(&slot.view.language, ACTION_FAILED, &[])
                            } else {
                                catalog_text(&slot.view.language, ACTION_DISCARD_FAILED, &[])
                            };
                            set_action_client_error(&mut slot.view, &self.action_id, text);
                        }
                    }
                    slot.view.bump();
                    self.done(app)
                }
                Ok(None) => {
                    let text = if self.approve {
                        app_text(app, ACTION_FAILED, &[])
                    } else {
                        app_text(app, ACTION_DISCARD_FAILED, &[])
                    };
                    let slot = app.code().slot(&route);
                    set_action_client_error(&mut slot.view, &self.action_id, text);
                    slot.view.bump();
                    self.done(app)
                }
                Err(failure) if failure.code == ACTION_NOT_PENDING => {
                    let id = app.code().slot(&route).view.id.clone();
                    if id.is_empty() {
                        return self.done(app);
                    }
                    self.at = ActionStep::Reread;
                    get_actions_need(&id)
                }
                Err(failure) => self.fail(app, &failure),
            },
            (ActionStep::Reread, Got::Api(result)) => {
                let slot = app.code().slot(&route);
                apply_actions(&mut slot.view, data_of(Got::Api(result)));
                slot.view.bump();
                self.done(app)
            }
            _ => self.done(app),
        }
    }
}
