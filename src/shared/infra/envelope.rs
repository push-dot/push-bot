use serde_json::Value;

use crate::shared::api::errors::{malformed_failure, ApiFailure};

pub fn unwrap(body: Value, status: u16) -> Result<Value, ApiFailure> {
    match body {
        Value::Object(mut fields) if fields.contains_key("data") => Ok(fields.remove("data").unwrap_or_default()),
        _ => Err(malformed_failure(status)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_data_is_taken_out_and_a_body_without_it_is_malformed() {
        assert_eq!(unwrap(json!({ "data": [1], "limit": 3 }), 200), Ok(json!([1])));
        assert_eq!(unwrap(json!({ "data": null }), 200), Ok(Value::Null));
        assert_eq!(unwrap(json!({ "bots": [] }), 200).unwrap_err().code, "INVALID_RESPONSE");
        assert_eq!(unwrap(json!([1]), 201).unwrap_err().status, 201);
    }
}
