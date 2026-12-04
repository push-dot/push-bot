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
pub const LEGAL_VERSION: &str = "1.0";
pub const COOLDOWN_FALLBACK_SEC: f64 = 168.0;
pub const OTP_INVALID: &str = "인증번호가 맞지 않아요. 다시 확인해 주세요.";
pub const OTP_EXPIRED: &str = "인증번호가 만료됐어요. 새 번호를 받아 주세요.";
pub const PHONE_UNAVAILABLE: &str = "지금은 인증번호를 보낼 수 없어요. 잠시 후 다시 시도해 주세요.";
pub const PHONE_TAKEN: &str = "이 번호로 로그인할 수 없어요. 다른 번호로 시도해 주세요.";
pub const PENDING_EXPIRED: &str = "로그인 시간이 지났어요. 다시 로그인해 주세요.";
pub const TRY_AGAIN: &str = "잠시 후 다시 시도해 주세요.";
pub const TOO_MANY_ATTEMPTS: &str = "too many attempts";
pub const BOT_HOME_PATH: &str = "/";
pub const NOTIFICATIONS_PATH: &str = "/notifications";
pub const LINK_SCHEME: &str = "pushbot://";
pub const INVITE_CODE_LENGTH: usize = 8;
