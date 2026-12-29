use exact_runner::Store;

use crate::app::flow::{data_of, Flow, Got, Next, PhoneReply, Reply};
use crate::app::App;
use crate::features::auth::api::put_contact_country;

use super::entry::{ok_reply, phone_reply};
use super::seat;

pub struct LinkCountry {
    pub country: String,
}

impl Flow for LinkCountry {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => put_contact_country(&self.country),
            got => {
                let parsed = data_of(got);
                match &parsed {
                    Ok(Some(body)) => seat::keep(&mut app.auth, body),
                    Ok(None) => app.auth.held = None,
                    Err(_) => {}
                }
                Next::Done(Reply::Phone(match parsed {
                    Ok(_) => ok_reply(0.0),
                    Err(failure) if failure.code == "PHONE_REQUIRED" => PhoneReply {
                        kind: "needs-login",
                        ..phone_reply(&app.language, &failure)
                    },
                    Err(failure) if failure.is_terms_required() => PhoneReply {
                        kind: "terms",
                        ..phone_reply(&app.language, &failure)
                    },
                    Err(failure) => phone_reply(&app.language, &failure),
                }))
            }
        }
    }
}
