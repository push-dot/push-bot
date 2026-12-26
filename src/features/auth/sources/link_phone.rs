use exact_runner::Store;

use crate::app::flow::{data_of, Flow, Got, Next, PhoneReply, Reply};
use crate::app::App;
use crate::features::auth::api::post_contact_phone;

use super::entry::{ok_reply, phone_reply};

pub struct LinkPhone {
    pub phone: String,
    pub code: String,
}

impl Flow for LinkPhone {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => post_contact_phone(&self.phone, &self.code),
            got => Next::Done(Reply::Phone(match data_of(got) {
                Ok(_) => ok_reply(0.0),
                Err(failure) if failure.is_terms_required() => PhoneReply {
                    kind: "terms",
                    ..phone_reply(&app.language, &failure)
                },
                Err(failure) => phone_reply(&app.language, &failure),
            })),
        }
    }
}
