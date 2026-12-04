use exact_runner::{Store, StoreError};

use super::constants::SESSION_SECRET;
use crate::domain::session::{parse_session, session_json, Session};

pub fn kept(store: &Store, name: &str) -> Option<String> {
    store.get(name).filter(|v| !v.is_empty()).map(str::to_string)
}

#[derive(Debug, Default)]
pub struct Sessions {
    sign_in: u64,
}

impl Sessions {
    pub fn load(store: &Store) -> Option<Session> {
        parse_session(store.get(SESSION_SECRET))
    }

    pub fn sign_in(&self) -> u64 {
        self.sign_in
    }

    pub fn save(&mut self, store: &mut Store, session: &Session) -> Result<(), StoreError> {
        let signing_in = Sessions::load(store).is_none();
        store.set(SESSION_SECRET, &session_json(session))?;
        self.sign_in += u64::from(signing_in);
        Ok(())
    }

    pub fn clear(&mut self, store: &mut Store) -> Result<(), StoreError> {
        let signing_out = Sessions::load(store).is_some();
        store.forget(SESSION_SECRET)?;
        self.sign_in += u64::from(signing_out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::store;

    fn session(access_token: &str) -> Session {
        Session {
            access_token: access_token.into(),
            refresh_token: "r".into(),
            access_expires_at: 1.0,
        }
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
    fn an_empty_secret_reads_as_nothing_kept() {
        let s = store(&[("invite", ""), ("push-token", "t")]);
        assert_eq!((kept(&s, "invite"), kept(&s, "push-token")), (None, Some("t".into())));
    }
}
