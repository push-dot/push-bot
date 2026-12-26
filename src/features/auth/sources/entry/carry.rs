use exact_runner::Store;
use serde_json::json;

use super::admitted::terms_version_of;
use super::seat;
use super::{ask_terms, finish, AccessFlow, AccessStep, Auth};
use crate::app::flow::{Next, Reply};
use crate::features::auth::api::{get_entry, post_bot_access, post_redeem};
use crate::features::auth::needs_terms;
use crate::features::auth::{access_of, needs_contact, BotAccessStatus};
use crate::shared::infra::constants::INVITE_SECRET;
use crate::shared::infra::secret::kept;

impl AccessFlow {
    pub(super) fn read_state(&mut self, auth: &mut Auth, store: &mut Store, now: f64) -> Next {
        if auth.held.is_none() && auth.redeem_next {
            auth.redeem_next = false;
            if let Some(code) = kept(store, INVITE_SECRET) {
                self.0 = AccessStep::Redeem(json!({ "status": "NONE", "phoneVerified": true }));
                return post_redeem(&code);
            }
        }
        auth.redeem_next = false;
        let Some(held) = auth.held.take() else {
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
            seat::NextSeat::Terms => ask_terms(auth),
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
