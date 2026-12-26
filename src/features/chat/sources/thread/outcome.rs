use crate::features::chat::api::reply_error;
use crate::features::chat::{CloseReason, ServerError};
use exact_runner::Outcome;

const HTTP_NO_CONTENT: u16 = 204;
const HTTP_UNAUTHORIZED: u16 = 401;

pub(super) fn close_of(outcome: &Outcome) -> CloseReason {
    match outcome {
        Outcome::Response(r) if r.status == HTTP_NO_CONTENT => CloseReason::Idle,
        Outcome::Response(r) if r.status == HTTP_UNAUTHORIZED => CloseReason::Unauthorized,
        Outcome::Response(r) => CloseReason::Rejected(reply_error(r).unwrap_or(ServerError {
            code: format!("HTTP_{}", r.status),
            message: String::new(),
            user_message: String::new(),
            details: None,
        })),
        Outcome::Failed {
            kind: exact_runner::FailureKind::Refused,
            message,
        } => CloseReason::Rejected(ServerError {
            code: "REFUSED".into(),
            message: message.clone(),
            user_message: String::new(),
            details: None,
        }),
        _ => CloseReason::Ended,
    }
}

fn failure_kind(kind: exact_runner::FailureKind) -> &'static str {
    match kind {
        exact_runner::FailureKind::Network => "network",
        exact_runner::FailureKind::Refused => "refused",
        exact_runner::FailureKind::Unsupported => "unsupported",
        exact_runner::FailureKind::Aborted => "aborted",
        exact_runner::FailureKind::Timeout => "timeout",
        exact_runner::FailureKind::NotFound => "not_found",
    }
}

pub(super) fn outcome_diag(outcome: &Outcome) -> (Option<u16>, Option<String>) {
    match outcome {
        Outcome::Response(response) => (Some(response.status), None),
        Outcome::Failed { kind, .. } => (None, Some(failure_kind(*kind).into())),
        _ => (None, None),
    }
}

pub(super) fn idempotency_conflict(outcome: &Outcome) -> bool {
    matches!(
        outcome,
        Outcome::Response(response)
            if response.status == 409
                && reply_error(response).is_some_and(|error| error.code == "IDEMPOTENCY_CONFLICT")
    )
}
