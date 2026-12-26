use exact_runner::Outcome;
use serde_json::json;

use crate::app::flow::{api, Need, Next};
use crate::app::steps::Fetch;
use crate::features::code::constants::SEND_FAILED;
use crate::shared::api::errors::{failure_from, ApiFailure};
use crate::shared::infra::constants::CONTENT_TYPE_HEADER;
use crate::shared::infra::http::{json_of, Method, Options};
use crate::shared::utils::text::encode_uri_component;

pub const ATTACHMENTS_PATH: &str = "code/attachments";
pub const MAX_ATTACHMENT_BYTES: f64 = 10.0 * 1024.0 * 1024.0;

pub fn escape_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '"' => "%22".to_string(),
            '\r' => "%0D".to_string(),
            '\n' => "%0A".to_string(),
            _ => c.to_string(),
        })
        .collect()
}

pub fn multipart_content_type(boundary: &str) -> String {
    format!("multipart/form-data; boundary={boundary}")
}

pub fn multipart_file(boundary: &str, name: &str, mime: &str, bytes: &[u8]) -> Vec<u8> {
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: {mime}\r\n\r\n",
        escape_filename(name)
    );
    let mut body = Vec::with_capacity(head.len() + bytes.len() + boundary.len() + 8);
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

pub fn path_of(need: &Need) -> Option<&str> {
    match need {
        Need::Api(_, path, _) => Some(path),
        _ => None,
    }
}

pub fn inline_upload_need(boundary: &str, body: Vec<u8>) -> Need {
    Need::Api(
        Method::Post,
        ATTACHMENTS_PATH.into(),
        Options {
            bytes: Some(body),
            headers: vec![(CONTENT_TYPE_HEADER.into(), multipart_content_type(boundary))],
            ..Options::default()
        },
    )
}

pub fn upload_need(boundary: &str, body_path: &str) -> Need {
    Need::Api(
        Method::Post,
        ATTACHMENTS_PATH.into(),
        Options {
            body_from: Some(body_path.into()),
            headers: vec![(CONTENT_TYPE_HEADER.into(), multipart_content_type(boundary))],
            ..Options::default()
        },
    )
}

pub fn outcome_failure(outcome: &Outcome) -> Option<ApiFailure> {
    match outcome {
        Outcome::Response(response) => Some(failure_from(response.status, json_of(&response.body).as_ref(), SEND_FAILED)),
        _ => None,
    }
}

pub fn plugin_action_path(id: &str, action: &str) -> String {
    format!("code/plugins/{}/{}", encode_uri_component(id), action)
}

pub fn get_plugins() -> Fetch {
    Fetch::new(Method::Get, "code/plugins")
}

pub fn sessions_path() -> &'static str {
    "code/sessions"
}

pub fn get_sessions() -> Fetch {
    Fetch::new(Method::Get, sessions_path())
}

pub fn list_sessions() -> Next {
    Next::Need(Need::Api(Method::Get, sessions_path().into(), Options::default()))
}

pub fn get_consents() -> Fetch {
    Fetch::new(Method::Get, "me/consents")
}

pub fn get_code_keys() -> Fetch {
    Fetch::new(Method::Get, "me/code-keys")
}

pub fn code_key_path(company: &str) -> String {
    format!("me/code-keys/{company}")
}

pub fn put_code_key(company: &str, key: &str) -> Next {
    api(Method::Put, code_key_path(company), Some(json!({ "key": key })))
}

pub fn put_code_consent(company: &str, version: &str, language: &str) -> Next {
    api(
        Method::Put,
        format!("me/consents/connections/{}", company.to_ascii_lowercase()),
        Some(json!({ "version": version, "language": language })),
    )
}

pub fn delete_code_key(company: &str) -> Fetch {
    Fetch::new(Method::Delete, code_key_path(company))
}

pub fn get_code_limits() -> Fetch {
    Fetch::new(Method::Get, "me/code-limits")
}

pub fn session_path(id: &str) -> String {
    format!("code/sessions/{}", encode_uri_component(id))
}

pub fn message_stream_path(id: &str) -> String {
    format!("{}/messages/stream", session_path(id))
}

pub fn files_path(id: &str) -> String {
    format!("{}/files", session_path(id))
}

pub fn get_files(id: &str, query: &str) -> Fetch {
    Fetch::new(Method::Get, files_path(id)).query("query", query)
}

pub fn active_stream_path(id: &str) -> String {
    format!("{}/stream/active", session_path(id))
}

pub fn publish_path(id: &str) -> String {
    format!("{}/publish", session_path(id))
}

pub fn approve_path(id: &str) -> String {
    format!("{}/approve", publish_path(id))
}

pub fn discard_path(id: &str) -> String {
    format!("{}/discard", publish_path(id))
}

pub fn get_publish(id: &str) -> Fetch {
    Fetch::new(Method::Get, publish_path(id))
}

pub fn actions_path(id: &str) -> String {
    format!("{}/actions", session_path(id))
}

pub fn action_path(id: &str, action_id: &str) -> String {
    format!("{}/{}", actions_path(id), encode_uri_component(action_id))
}

pub fn action_approve_path(id: &str, action_id: &str) -> String {
    format!("{}/approve", action_path(id, action_id))
}

pub fn action_discard_path(id: &str, action_id: &str) -> String {
    format!("{}/discard", action_path(id, action_id))
}

pub fn seq_text(after: f64) -> String {
    if after.fract() == 0.0 && after >= 0.0 && after < 9_007_199_254_740_992.0 {
        format!("{}", after as u64)
    } else {
        format!("{after}")
    }
}

pub fn cancel_path(id: &str) -> String {
    format!("{}/stream/cancel", session_path(id))
}

pub fn post_plugin_action(id: &str, action: &str) -> Fetch {
    Fetch::new(Method::Post, plugin_action_path(id, action)).body(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_part_frames_the_bytes_with_the_boundary() {
        let body = multipart_file("B", "a.txt", "text/plain", b"hi");
        assert_eq!(
            String::from_utf8(body).unwrap(),
            "--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\nhi\r\n--B--\r\n"
        );
        assert_eq!(multipart_content_type("B"), "multipart/form-data; boundary=B");
    }

    #[test]
    fn a_quote_or_line_break_in_the_filename_is_percent_escaped() {
        assert_eq!(escape_filename("a\"b\r\nc.txt"), "a%22b%0D%0Ac.txt");
        let body = multipart_file("B", "a\"b\r\nc.txt", "text/plain", b"x");
        let text = String::from_utf8(body).unwrap();
        assert!(text.contains("filename=\"a%22b%0D%0Ac.txt\""));
        assert!(!text.contains("a\"b\r\nc.txt"));
    }

    #[test]
    fn an_upload_posts_one_multipart_file_part_to_code_attachments() {
        match upload_need("B", "app:/tmp/picked/upload-1.multipart") {
            Need::Api(Method::Post, path, options) => {
                assert_eq!(path, ATTACHMENTS_PATH);
                assert_eq!(
                    options.headers.iter().find(|(n, _)| n == CONTENT_TYPE_HEADER).map(|(_, v)| v.as_str()),
                    Some("multipart/form-data; boundary=B")
                );
                assert_eq!(options.body_from.as_deref(), Some("app:/tmp/picked/upload-1.multipart"));
            }
            _ => panic!("expected an upload request"),
        }
    }
}
