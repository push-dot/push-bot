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
pub const BODY_REFUSED: &str = "BODY_REFUSED";
pub const BODY_FROM_OPTION: &str = "exactBodyFrom";
pub const HTTP_ERROR: &str = "HTTP_ERROR";
pub const REQUEST_FAILED: &str = "request failed";
pub const MALFORMED_BODY: &str = "malformed response body";
pub const LEGAL_VERSION: &str = "1.3";
pub const AI_TRANSFER_VERSION: &str = "2.0";
pub const COOLDOWN_FALLBACK_SEC: f64 = 168.0;
pub const TOO_MANY_ATTEMPTS: &str = "too many attempts";
pub const TOO_MANY_REQUESTS: &str = "too many requests";
pub const HOUR_SEC: f64 = 3600.0;
pub const BOT_HOME_PATH: &str = "/";
pub const LEGAL_PATH: &str = "/my/terms/termsOfService";
pub const LINK_SCHEME: &str = "pushbot://";
pub const INVITE_CODE_LENGTH: usize = 8;
pub const SITE_ACTIONS_ENABLED: bool = false;
