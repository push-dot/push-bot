use exact_runner::Store;

use crate::app::diagnostics::{StepKind, Tracked, ValuePark};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::malformed_failure;
use crate::shared::infra::native::push;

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
            Got::Start => Next::Need(Need::Native(push::push_permission_state())),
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
