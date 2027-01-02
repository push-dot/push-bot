use exact_runner::{Store, StoreError};

use super::constants::{ADMITTED_SECRET, SESSION_SECRET, TERMS_SEEN_SECRET, TRANSFER_NOTICE_SECRET};
use crate::shared::api::session::{parse_session, session_json, Session};
pub fn kept(store: &Store, name: &str) -> Option<String> {
    store.read(name).ok().flatten().filter(|v| !v.is_empty()).map(str::to_string)
}

pub fn transfer_notice_dismissed(store: &Store, version: &str) -> bool {
    kept(store, TRANSFER_NOTICE_SECRET).is_some_and(|mark| mark == version)
}

pub fn dismiss_transfer_notice(store: &mut Store, version: &str) {
    let _ = store.set(TRANSFER_NOTICE_SECRET, version);
}

pub fn forget_account_marks(store: &mut Store) {
    let _ = store.forget(ADMITTED_SECRET);
    let _ = store.forget(TERMS_SEEN_SECRET);
    let _ = store.forget(TRANSFER_NOTICE_SECRET);
}

#[derive(Debug, Default)]
pub struct Sessions {
    sign_in: u64,
    notify: Option<bool>,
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

    pub fn take_notify(&mut self) -> Option<bool> {
        self.notify.take()
    }

    pub fn save(&mut self, store: &mut Store, session: &Session) -> Result<(), StoreError> {
        let signing_in = matches!(Sessions::read(store), Ok(None));
        store.set(SESSION_SECRET, &session_json(session))?;
        self.sign_in += u64::from(signing_in);
        if signing_in {
            self.notify = Some(true);
        }
        Ok(())
    }

    pub fn name_user(store: &mut Store, user_id: &str) -> bool {
        let Some(mut session) = Sessions::load(store).filter(|session| session.user_id.is_empty() && !user_id.is_empty()) else {
            return false;
        };
        session.user_id = user_id.into();
        store.set(SESSION_SECRET, &session_json(&session)).is_ok()
    }

    pub fn renew(&mut self, store: &mut Store, mut session: Session) -> Result<(), StoreError> {
        if session.user_id.is_empty() {
            session.user_id = Sessions::load(store).map(|present| present.user_id).unwrap_or_default();
        }
        self.save(store, &session)
    }

    pub fn clear(&mut self, store: &mut Store) -> Result<(), StoreError> {
        let signing_out = !matches!(Sessions::read(store), Ok(None));
        store.forget(SESSION_SECRET)?;
        forget_account_marks(store);
        self.sign_in += u64::from(signing_out);
        if signing_out {
            self.notify = Some(false);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::infra::constants::{INVITE_SECRET, LEGAL_SECRET, NOTICE_SECRET, PUSH_TOKEN_SECRET, TERMS_SEEN_SECRET};
    use crate::shared::testing::store;

    fn session(access_token: &str) -> Session {
        Session {
            access_token: access_token.into(),
            refresh_token: "r".into(),
            access_expires_at: 1.0,
            user_id: String::new(),
        }
    }

    #[test]
    fn a_dismissed_transfer_notice_is_kept_until_the_account_signs_out() {
        let mut s = store(&[("session", "a")]);
        assert!(!transfer_notice_dismissed(&s, "2.0"));
        dismiss_transfer_notice(&mut s, "2.0");
        assert!(transfer_notice_dismissed(&s, "2.0"));
        assert!(!transfer_notice_dismissed(&s, "2.1"));
        Sessions::default().clear(&mut s).unwrap();
        assert!(!transfer_notice_dismissed(&s, "2.0"));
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
    fn a_session_without_a_user_id_gets_one_once_and_it_is_not_a_new_sign_in() {
        let mut s = store(&[]);
        let mut sessions = Sessions::default();
        assert!(!Sessions::name_user(&mut s, "u1"));
        sessions.save(&mut s, &session("a")).unwrap();
        sessions.take_notify();
        assert!(!Sessions::name_user(&mut s, ""));
        assert!(Sessions::name_user(&mut s, "u1"));
        assert!(!Sessions::name_user(&mut s, "u2"));
        assert_eq!(Sessions::load(&s).map(|s| s.user_id), Some("u1".into()));
        assert_eq!((sessions.sign_in(), sessions.take_notify()), (1, None));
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
        for name in [
            SESSION_SECRET,
            INVITE_SECRET,
            PUSH_TOKEN_SECRET,
            NOTICE_SECRET,
            LEGAL_SECRET,
            TERMS_SEEN_SECRET,
            ADMITTED_SECRET,
        ] {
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
