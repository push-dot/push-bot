use exact_runner::Store;
use serde_json::{json, Value};

use super::admitted::terms_version_of;
use super::seat;
use super::{finish, AccessFlow, AccessStep, Auth};
use crate::app::flow::{Next, Reply};
use crate::app::App;
use crate::features::auth::api::{get_entry, post_bot_access};
use crate::features::auth::needs_terms;
use crate::features::auth::{access_of, needs_consent, needs_contact, BotAccessStatus};

pub(super) fn retry_terms(app: &mut App) -> Next {
    super::super::legal::forget_legal(app);
    Next::Done(Reply::Agreed {
        ok: false,
        message: String::new(),
        retry: true,
    })
}

pub(super) fn ask_terms(auth: &mut Auth, known: Option<&Value>) -> Next {
    auth.seat_at_terms = known.cloned();
    let mut access = needs_consent();
    access.terms_version = auth.entry.sync(&auth.sessions).terms_version.clone();
    Next::Done(Reply::Access(Ok(access)))
}

impl AccessFlow {
    pub(super) fn read_state(&mut self, auth: &mut Auth, store: &mut Store, now: f64) -> Next {
        let saved = auth.redeem_next.take();
        let Some(held) = auth.held.take() else {
            if let Some(access) = saved {
                return self.at_access(auth, store, now, &access);
            }
            self.0 = AccessStep::Entry;
            return get_entry();
        };
        let consents = json!({ "terms": held.terms.clone() });
        {
            let entry = auth.entry.sync(&auth.sessions);
            entry.terms_valid = Some(!needs_terms(&consents));
            entry.terms_version = terms_version_of(&consents);
        }
        match seat::decide(&held) {
            seat::NextSeat::Terms => ask_terms(auth, Some(&held.access)),
            seat::NextSeat::Contact => Next::Done(Reply::Access(Ok(needs_contact()))),
            seat::NextSeat::Waiting => finish(auth, now, access_of(BotAccessStatus::Waitlisted, false)),
            seat::NextSeat::Read(access) => self.at_access(auth, store, now, &access),
            seat::NextSeat::Join => {
                self.0 = AccessStep::Apply(false);
                post_bot_access()
            }
        }
    }
}
