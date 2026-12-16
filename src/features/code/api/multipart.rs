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
}
