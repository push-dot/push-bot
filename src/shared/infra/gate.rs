use exact_runner::Response;
use serde_json::Value;

use crate::shared::api::errors::failure_from;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequiredGate {
    pub consent: bool,
    pub terms: bool,
    pub transfer_update: bool,
    pub revision: u64,
}

impl RequiredGate {
    pub fn observe(&mut self, response: &Response) {
        if response.status != 403 {
            return;
        }
        let body = serde_json::from_slice::<Value>(&response.body).ok();
        let failure = failure_from(response.status, body.as_ref(), "");
        let consent = failure.is_consent_required();
        let terms = failure.is_terms_required();
        let transfer_update = failure.code == "AI_TRANSFER_UPDATE_REQUIRED";
        if !consent && !terms && !transfer_update {
            return;
        }
        let changed = (consent && !self.consent) || (terms && !self.terms) || (transfer_update && !self.transfer_update);
        self.consent |= consent;
        self.terms |= terms;
        self.transfer_update |= transfer_update;
        if changed || transfer_update {
            self.revision += 1;
        }
    }

    pub fn clear_consent(&mut self) {
        if self.consent || self.transfer_update {
            self.consent = false;
            self.transfer_update = false;
            self.revision += 1;
        }
    }

    pub fn clear_terms(&mut self) {
        if self.terms {
            self.terms = false;
            self.revision += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::Response;
    use serde_json::json;

    use super::RequiredGate;

    fn response(status: u16, body: serde_json::Value) -> Response {
        Response {
            status,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }
    }

    #[test]
    fn a_transfer_update_raises_the_gate_again_on_every_refusal_and_agreeing_clears_it() {
        let mut gate = RequiredGate::default();
        let update = || {
            response(
                403,
                json!({ "error": { "code": "AI_TRANSFER_UPDATE_REQUIRED", "details": { "version": "2.0" } } }),
            )
        };
        gate.observe(&update());
        assert!(gate.transfer_update && !gate.consent && !gate.terms);
        assert_eq!(gate.revision, 1);
        gate.observe(&update());
        assert_eq!(gate.revision, 2);
        gate.clear_consent();
        assert!(!gate.transfer_update);
        assert_eq!(gate.revision, 3);
    }

    #[test]
    fn only_the_two_required_codes_raise_the_gate_and_clearing_lowers_it() {
        let mut gate = RequiredGate::default();
        gate.observe(&response(403, json!({ "error": { "code": "CONSENT_REQUIRED" } })));
        assert!(gate.consent && !gate.terms);
        assert_eq!(gate.revision, 1);
        gate.observe(&response(403, json!({ "error": { "code": "TERMS_REQUIRED" } })));
        assert!(gate.consent && gate.terms);
        assert_eq!(gate.revision, 2);
        gate.observe(&response(403, json!({ "error": { "code": "CONSENT_REQUIRED" } })));
        assert_eq!(gate.revision, 2);
        gate.observe(&response(403, json!({ "error": { "code": "OTHER" } })));
        gate.observe(&response(401, json!({ "error": { "code": "TERMS_REQUIRED" } })));
        assert_eq!(gate.revision, 2);
        gate.clear_consent();
        assert!(!gate.consent && gate.terms);
        assert_eq!(gate.revision, 3);
        gate.clear_terms();
        assert!(!gate.terms);
        assert_eq!(gate.revision, 4);
    }
}
