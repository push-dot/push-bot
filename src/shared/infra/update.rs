use exact_runner::Response;
use serde_json::Value;

use super::constants::MIN_APP_VERSION_HEADER;
use crate::shared::utils::version::below;

#[derive(Debug, Clone, Default)]
pub struct UpdateGate {
    pub min_version: String,
    pub known: bool,
    pub revision: u64,
}

fn min_version_of(response: &Response) -> Option<String> {
    let body = serde_json::from_slice::<Value>(&response.body).ok();
    body.as_ref()
        .and_then(|b| b.get("error"))
        .and_then(|e| e.get("details"))
        .and_then(|d| d.get("minVersion"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            response
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(MIN_APP_VERSION_HEADER))
                .map(|(_, value)| value.trim().to_string())
        })
}

impl UpdateGate {
    pub fn observe(&mut self, response: &Response) {
        let min = if response.status == 426 {
            min_version_of(response).unwrap_or_default()
        } else {
            String::new()
        };
        if self.known && self.min_version == min {
            return;
        }
        self.known = true;
        self.min_version = min;
        self.revision += 1;
    }

    pub fn effective_min<'a>(&'a self, stored: &'a str) -> &'a str {
        if self.known {
            &self.min_version
        } else {
            stored
        }
    }

    pub fn required(&self, stored: &str, app_version: &str) -> bool {
        below(app_version, self.effective_min(stored))
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::Response;

    use super::UpdateGate;

    fn response(status: u16, body: &str, headers: &[(&str, &str)]) -> Response {
        Response {
            status,
            headers: headers.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect(),
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_426_stores_the_body_minimum_and_a_pass_clears_it() {
        let mut gate = UpdateGate::default();
        gate.observe(&response(426, r#"{"error":{"code":"UPGRADE_REQUIRED","details":{"minVersion":"2.0.0"}}}"#, &[]));
        assert_eq!((gate.known, gate.min_version.as_str(), gate.required("", "1.0.0")), (true, "2.0.0", true));
        gate.observe(&response(200, r#"{"data":{}}"#, &[]));
        assert_eq!((gate.known, gate.min_version.as_str(), gate.required("2.0.0", "1.0.0")), (true, "", false));
    }

    #[test]
    fn a_426_falls_back_to_the_header_and_an_unknown_minimum_does_not_block() {
        let mut gate = UpdateGate::default();
        gate.observe(&response(426, "", &[("X-Min-App-Version", "1.10.0")]));
        assert!(gate.required("", "1.9.0"));
        gate.observe(&response(426, "", &[]));
        assert!(!gate.required("", "1.0.0"));
    }
}
