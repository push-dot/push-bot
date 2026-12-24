use exact_runner::{Store, StoreError};

use super::constants::{SESSION_SECRET, TERMS_SEEN_SECRET, TRANSFER_NOTICE_SECRET};
use crate::shared::api::session::{parse_session, session_json, Session};
use crate::shared::utils::constants::AI_TRANSFER_VERSION;

pub fn kept(store: &Store, name: &str) -> Option<String> {
    store.read(name).ok().flatten().filter(|v| !v.is_empty()).map(str::to_string)
}

fn transfer_notice_mark(user: &str) -> String {
    format!("{user}:{AI_TRANSFER_VERSION}")
}

pub fn transfer_notice_dismissed(store: &Store, user: &str) -> bool {
    kept(store, TRANSFER_NOTICE_SECRET).is_some_and(|mark| mark == transfer_notice_mark(user))
}

pub fn dismiss_transfer_notice(store: &mut Store, user: &str) {
    let _ = store.set(TRANSFER_NOTICE_SECRET, &transfer_notice_mark(user));
}

pub fn forget_terms_seen(store: &mut Store) {
    let _ = store.forget(TERMS_SEEN_SECRET);
}

#[derive(Debug, Default)]
pub struct Sessions {
    sign_in: u64,
}

impl Sessions {
    pub fn read(store: &Store) -> Result<Option<Session>, StoreError> {
        store.read(SESSION_SECRET).map(parse_session)
    }

    pub fn load(store: &Store) -> Option<Session> {
        Sessions::read(store).ok().flatten()
    }

    pub fn sign_in(&self) -> u64 {
        self.sign_in
    }

    pub fn save(&mut self, store: &mut Store, session: &Session) -> Result<(), StoreError> {
        let signing_in = matches!(Sessions::read(store), Ok(None));
        store.set(SESSION_SECRET, &session_json(session))?;
        self.sign_in += u64::from(signing_in);
        Ok(())
    }

    pub fn clear(&mut self, store: &mut Store) -> Result<(), StoreError> {
        let signing_out = !matches!(Sessions::read(store), Ok(None));
        store.forget(SESSION_SECRET)?;
        forget_terms_seen(store);
        self.sign_in += u64::from(signing_out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::infra::constants::{INVITE_SECRET, LEGAL_SECRET, NOTICE_SECRET, PUSH_TOKEN_SECRET, TERMS_SEEN_SECRET, TRANSFER_NOTICE_SECRET};
    use crate::shared::testing::store;

    fn session(access_token: &str) -> Session {
        Session {
            access_token: access_token.into(),
            refresh_token: "r".into(),
            access_expires_at: 1.0,
        }
    }

    #[test]
    fn a_dismissed_transfer_notice_is_kept_per_account_and_version() {
        let mut s = store(&[]);
        assert!(!transfer_notice_dismissed(&s, "u1"));
        dismiss_transfer_notice(&mut s, "u1");
        assert!(transfer_notice_dismissed(&s, "u1"));
        assert!(!transfer_notice_dismissed(&s, "u2"));
    }

    #[test]
    fn a_sign_in_and_a_sign_out_start_a_new_sign_in_and_a_token_refresh_does_not() {
        let mut s = store(&[]);
        let mut sessions = Sessions::default();
        let mut heard = vec![];
        for step in ["a", "b", "", ""] {
            if step.is_empty() {
                sessions.clear(&mut s).unwrap();
            } else {
                sessions.save(&mut s, &session(step)).unwrap();
            }
            heard.push(sessions.sign_in());
        }
        assert_eq!(heard, [1, 1, 2, 2]);
        assert_eq!(Sessions::load(&s), None);
    }

    #[test]
    fn a_keychain_that_cannot_be_read_yet_is_not_read_as_signed_out() {
        let mut s = store(&[("exact.unavailable.session", "")]);
        assert_eq!(Sessions::read(&s), Err(StoreError::Unavailable("session".into())));
        assert_eq!(Sessions::load(&s), None);
        let mut sessions = Sessions::default();
        sessions.save(&mut s, &session("a")).unwrap();
        assert_eq!((Sessions::load(&s).map(|s| s.access_token), sessions.sign_in()), (Some("a".into()), 0));
    }

    #[test]
    fn every_secret_this_crate_keeps_is_granted_so_a_write_is_never_refused() {
        let grants = exact_runner::DataSource::grants(&crate::PushBot::default()).to_string();
        for name in [SESSION_SECRET, INVITE_SECRET, PUSH_TOKEN_SECRET, NOTICE_SECRET, LEGAL_SECRET, TERMS_SEEN_SECRET] {
            assert!(grants.lines().any(|l| l == format!("secret.keep {name}")), "{name}");
            let mut s = store(&[]);
            assert_eq!((s.set(name, "x"), s.forget(name)), (Ok(()), Ok(())));
        }
    }

    #[test]
    fn an_empty_secret_reads_as_nothing_kept() {
        let s = store(&[("invite", ""), ("push-token", "t")]);
        assert_eq!((kept(&s, "invite"), kept(&s, "push-token")), (None, Some("t".into())));
    }
}
