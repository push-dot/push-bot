use super::bot_access::BotAccessStatus;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub kind: AccessKind,
    pub step: Step,
    pub invite_failed: bool,
    pub session_expired: bool,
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
        session_expired: false,
    }
}

pub const fn session_lost() -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::None,
        invite_failed: false,
        session_expired: true,
    }
}

pub const fn needs_consent() -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::Terms,
        invite_failed: false,
        session_expired: false,
    }
}

pub const fn needs_contact() -> Access {
    Access {
        kind: AccessKind::SignedOut,
        step: Step::Contact,
        invite_failed: false,
        session_expired: false,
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
        session_expired: false,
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
        assert!(!needs_phone().session_expired);
        assert!(session_lost().session_expired);
    }
}
