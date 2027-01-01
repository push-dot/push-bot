use exact_runner::{Request, Store};
use serde_json::json;

use crate::app::diagnostics::{StepKind, Tracked, ValuePark};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::Access;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{malformed_failure, ApiFailure};
use crate::shared::infra::native::push;

use super::AccessFlow;

#[derive(Debug, Default)]
pub struct StartupPush;

fn status(available: bool, state: &str) -> Reply {
    Reply::Answer(Ok(shapes::PushPermissionStatus {
        available,
        state: state.into(),
    }
    .to_value()))
}

impl Flow for StartupPush {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Native(push::push_permission_state().independent_http(1 << 20))),
            Got::Native(outcome) => match push::push_permission_state_reply(&outcome) {
                Ok(permission) => Next::Done(status(permission.available, &permission.state)),
                Err(error) if error.code == "NotSupportedError" => Next::Done(status(false, "unknown")),
                Err(_) => {
                    app.startup.push_error = Some("unavailable".into());
                    Next::Done(status(false, "unknown"))
                }
            },
            _ => {
                app.startup.push_error = Some("unavailable".into());
                Next::Done(Reply::Answer(Err(malformed_failure(0))))
            }
        }
    }
}

pub fn startup_push() -> Tracked<StartupPush, ValuePark> {
    Tracked::new(StartupPush, StepKind::Push)
}

fn phone_notifications(on: bool) -> Request {
    Request::native(json!({ "op": "notifications", "on": on }).to_string().into_bytes())
}

#[derive(Debug, Default)]
pub struct AccessAndPhone {
    access: AccessFlow,
    told: Option<Result<Access, ApiFailure>>,
}

impl Flow for AccessAndPhone {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if let Some(access) = self.told.take() {
            return Next::Done(Reply::Access(access));
        }
        match self.access.step(app, store, now, got) {
            Next::Done(Reply::Access(access)) => match app.auth.sessions.take_notify() {
                Some(on) => {
                    self.told = Some(access);
                    Next::Need(Need::Native(phone_notifications(on)))
                }
                None => Next::Done(Reply::Access(access)),
            },
            next => next,
        }
    }

    fn cancel(&mut self, app: &mut App) {
        self.access.cancel(app);
    }
}
