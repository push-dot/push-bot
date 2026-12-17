use serde_json::Value as Json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub key: String,
    pub title: String,
}

pub fn visible_notice(data: Option<&Json>, dismissed: Option<&str>) -> Option<Notice> {
    let data = data?;
    let text = |field: &str| data.get(field).and_then(Json::as_str).unwrap_or_default().to_string();
    let notice = Notice {
        key: text("key"),
        title: text("title"),
    };
    (!notice.key.is_empty() && !notice.title.is_empty() && dismissed != Some(notice.key.as_str())).then_some(notice)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_notice_shows_until_its_key_is_dismissed_and_a_newer_key_shows_again() {
        let data = json!({ "key": "terms-1.1", "title": "약관이 바뀌어요" });
        let shown = Notice {
            key: "terms-1.1".into(),
            title: "약관이 바뀌어요".into(),
        };
        assert_eq!(visible_notice(Some(&data), None), Some(shown.clone()));
        assert_eq!(visible_notice(Some(&data), Some("terms-1.1")), None);
        assert_eq!(visible_notice(Some(&data), Some("terms-1.0")), Some(shown));
        assert_eq!(visible_notice(Some(&json!(null)), None), None);
        assert_eq!(visible_notice(None, None), None);
    }
}
