use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotAccessStatus {
    None,
    Waitlisted,
    Admitted,
}

pub fn status_of(bot_access: &Value) -> BotAccessStatus {
    match bot_access.get("status").and_then(Value::as_str) {
        Some("ADMITTED") => BotAccessStatus::Admitted,
        Some("NONE") => BotAccessStatus::None,
        _ => BotAccessStatus::Waitlisted,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_status_is_read_from_me_bot_access() {
        assert_eq!(status_of(&json!({ "status": "ADMITTED" })), BotAccessStatus::Admitted);
        assert_eq!(status_of(&json!({ "status": "NONE" })), BotAccessStatus::None);
        assert_eq!(status_of(&json!({ "status": "WAITLISTED" })), BotAccessStatus::Waitlisted);
    }
}
