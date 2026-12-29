use exact_runner::Store;
use serde_json::Value;

use crate::app::flow::{data_of, Flow, Got, Next, PhoneReply, Reply};
use crate::app::App;
use crate::features::auth::api::put_contact_country;

use super::entry::{ok_reply, phone_reply};
use super::seat;

pub struct LinkCountry {
    pub country: String,
    me: bool,
}

impl LinkCountry {
    pub fn new(country: String) -> Self {
        Self { country, me: false }
    }
}

fn provider_of(body: &Option<Value>) -> &str {
    body.as_ref().and_then(|value| value.get("provider")).and_then(Value::as_str).unwrap_or("")
}

impl Flow for LinkCountry {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) {
            return put_contact_country(&self.country);
        }
        if self.me {
            let kind = match data_of(got) {
                Err(_) => "needs-phone",
                Ok(body) => {
                    if matches!(provider_of(&body), "apple" | "google") {
                        "needs-phone"
                    } else {
                        "needs-login"
                    }
                }
            };
            return Next::Done(Reply::Phone(PhoneReply {
                ok: false,
                kind,
                message: String::new(),
                retry_after_sec: 0.0,
            }));
        }
        let parsed = data_of(got);
        match &parsed {
            Ok(Some(body)) => seat::keep(&mut app.auth, body),
            Ok(None) => app.auth.held = None,
            Err(_) => {}
        }
        if let Err(failure) = &parsed {
            if failure.code == "PHONE_REQUIRED" {
                self.me = true;
                return crate::features::my::get_me();
            }
        }
        Next::Done(Reply::Phone(match parsed {
            Ok(_) => ok_reply(0.0),
            Err(failure) if failure.is_terms_required() => PhoneReply {
                kind: "terms",
                ..phone_reply(&app.language, &failure)
            },
            Err(failure) => phone_reply(&app.language, &failure),
        }))
    }
}
