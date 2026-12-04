pub const WORD_JOINER: char = '\u{2060}';
pub const ZERO_WIDTH_JOINER: char = '\u{200D}';
pub const MINUTE_MS: f64 = 60_000.0;
pub const DAY_MS: f64 = 24.0 * 60.0 * MINUTE_MS;
pub const FILE_EXTENSIONS: [&str; 14] = [
    "pdf", "doc", "docx", "hwp", "hwpx", "ppt", "pptx", "xls", "xlsx", "txt", "md", "png", "jpg", "jpeg",
];
pub const REFRESH_LEEWAY_MS: f64 = 60_000.0;
pub const HTTP_NO_CONTENT: u16 = 204;
pub const HTTP_UNAUTHORIZED: u16 = 401;
pub const INVALID_RESPONSE: &str = "INVALID_RESPONSE";
pub const NETWORK_ERROR: &str = "NETWORK_ERROR";
pub const HTTP_ERROR: &str = "HTTP_ERROR";
pub const REQUEST_FAILED: &str = "request failed";
pub const MALFORMED_BODY: &str = "malformed response body";
