pub const MICRO_CREDITS_PER_CREDIT: f64 = 6000.0;
pub const PERCENT_MAX: f64 = 100.0;
pub const TENURE_MAX: f64 = 20.0;
pub const SKILLS_MAX: usize = 50;
pub const CAREERS_MAX: usize = 30;
pub const SKILL_LENGTH_MAX: usize = 40;
pub const INVITE_LIMIT: usize = 2;
pub const MINUTES_PER_HOUR: f64 = 60.0;
pub const MINUTES_PER_DAY: f64 = 1440.0;
pub const TONE_AS_IS: &str = "as_is";
pub const TONES: [&str; 6] = ["as_is", "professional", "confident", "concise", "technical", "friendly"];
pub const ACCESS_MODES: [&str; 3] = ["ALWAYS_ASK", "AUTO", "BYPASS"];
pub const DEFAULT_ACCESS_MODE: &str = "AUTO";
pub const CONNECTION_CONSENT_REQUIRED: &str = "CONNECTION_CONSENT_REQUIRED";
pub const CONNECTION_CONSENT_TEXT: &str = "connections.consentRequired";
pub const CONNECTION_CONSENT_NEEDED_TEXT: &str = "connections.consentNeeded";
pub const CONNECTION_CONSENT_FAILED_TEXT: &str = "connections.consent.failed";
pub const CONNECTION_CONSENT_VERSION: &str = "1.0";
pub const CONNECTION_SERVICES: [&str; 3] = ["calendar", "notion", "drive"];
pub const AI_TRANSFER_OFF_TIMEOUT_MS: f64 = 15_000.0;

pub fn is_connection_service(service: &str) -> bool {
    CONNECTION_SERVICES.contains(&service)
}

pub const CODE_KEY_CONSENT_VERSION: &str = "1.0";

pub fn consent_version_is_current(version: &str) -> bool {
    version.is_empty() || version == CONNECTION_CONSENT_VERSION
}

pub const LANGS: [&str; 2] = ["ko", "en"];
pub const THEMES: [&str; 3] = ["light", "dark", "system"];
pub const READ_FILES_KEY: &str = "allowAiReadMyFiles";
pub const MAILTO: &str = "mailto:";
