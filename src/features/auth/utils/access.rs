use super::bot_access::BotAccessStatus;
use crate::shared::utils::constants::HTTP_ERROR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEnd {
    Expired,
    Replaced,
}

impl SessionEnd {
    pub const fn as_str(self) -> &'static str {
        match self {
            SessionEnd::Expired => "expired",
            SessionEnd::Replaced => "replaced",
        }
    }
}

pub fn session_end_of(code: &str) -> Option<SessionEnd> {
    match code {
        "REFRESH_EXPIRED" | "REFRESH_REVOKED" => Some(SessionEnd::Expired),
        "SESSION_REPLACED" => Some(SessionEnd::Replaced),
        "" | HTTP_ERROR => Some(SessionEnd::Expired),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessKind {
    SignedOut,
    Waiting,
    Admitted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Phone,
    Terms,
    Contact,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub kind: AccessKind,
    pub step: Step,
    pub invite_failed: bool,
    pub session_end: Option<SessionEnd>,
    pub terms_version: String,
    pub unconfirmed: bool,
}

impl AccessKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            AccessKind::SignedOut => "signedOut",
            AccessKind::Waiting => "waiting",
            AccessKind::Admitted => "admitted",
        }
    }
}

impl Step {
    pub const fn as_str(self) -> &'static str {
        match self {
            Step::Phone => "phone",
            Step::Terms => "terms",
            Step::Contact => "contact",
            Step::None => "",
        }
    }
}

pub const fn needs_phone() -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::Phone,
        invite_failed: false,
        session_end: None,
        terms_version: String::new(),
        unconfirmed: false,
    }
}

pub const fn session_ended(end: Option<SessionEnd>) -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::None,
        invite_failed: false,
        session_end: end,
        terms_version: String::new(),
        unconfirmed: false,
    }
}

pub const fn session_lost() -> Access {
    session_ended(None)
}

pub const fn needs_consent() -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::Terms,
        invite_failed: false,
        session_end: None,
        terms_version: String::new(),
        unconfirmed: false,
    }
}

pub const fn needs_contact() -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::Contact,
        invite_failed: false,
        session_end: None,
        terms_version: String::new(),
        unconfirmed: false,
    }
}

pub fn access_of(status: BotAccessStatus, invite_failed: bool) -> Access {
    Access {
        kind: if status == BotAccessStatus::Admitted {
            AccessKind::Admitted
        } else {
            AccessKind::Waiting
        },
        step: Step::None,
        invite_failed,
        session_end: None,
        terms_version: String::new(),
        unconfirmed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_admitted_account_reaches_the_tabs_and_none_and_waitlisted_wait() {
        assert_eq!(access_of(BotAccessStatus::Admitted, false).kind, AccessKind::Admitted);
        assert_eq!(access_of(BotAccessStatus::Waitlisted, false).kind, AccessKind::Waiting);
        assert_eq!(access_of(BotAccessStatus::None, false).kind, AccessKind::Waiting);
    }

    #[test]
    fn a_signed_out_person_owes_the_phone_step_or_the_terms_step_once_a_session_exists() {
        assert_eq!(
            (needs_phone().kind.as_str(), needs_phone().step.as_str(), needs_phone().invite_failed),
            ("signedOut", "phone", false)
        );
        assert_eq!((needs_consent().kind.as_str(), needs_consent().step.as_str()), ("signedOut", "terms"));
        assert_eq!((needs_contact().kind.as_str(), needs_contact().step.as_str()), ("signedOut", "contact"));
        assert!(needs_phone().session_end.is_none());
        assert!(session_lost().session_end.is_none());
    }

    #[test]
    fn a_refresh_code_names_why_the_session_ended_and_an_old_server_without_one_is_expired() {
        assert_eq!(session_end_of("REFRESH_EXPIRED"), Some(SessionEnd::Expired));
        assert_eq!(session_end_of("REFRESH_REVOKED"), Some(SessionEnd::Expired));
        assert_eq!(session_end_of("SESSION_REPLACED"), Some(SessionEnd::Replaced));
        assert_eq!(session_end_of(HTTP_ERROR), Some(SessionEnd::Expired));
        assert_eq!(session_end_of(""), Some(SessionEnd::Expired));
        assert_eq!(session_end_of("INVALID_GRANT"), None);
    }
}
