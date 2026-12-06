pub const MICRO_CREDITS_PER_CREDIT: f64 = 6000.0;
pub const PERCENT_MAX: f64 = 100.0;
pub const TENURE_MAX: f64 = 20.0;
pub const SKILLS_MAX: usize = 50;
pub const SKILL_LENGTH_MAX: usize = 40;
pub const INVITE_LIMIT: usize = 2;
pub const MINUTES_PER_HOUR: f64 = 60.0;
pub const MINUTES_PER_DAY: f64 = 1440.0;
pub const TONE_AS_IS: &str = "as_is";
pub const TONES: [(&str, &str); 6] = [
    ("as_is", "그대로"),
    ("professional", "전문적인"),
    ("confident", "자신감 있는"),
    ("concise", "간결한"),
    ("technical", "기술 중심"),
    ("friendly", "친근한"),
];
pub const ACCESS_MODES: [(&str, &str); 3] = [("ALWAYS_ASK", "항상 묻기"), ("AUTO", "자동"), ("BYPASS", "바로 실행")];
pub const DEFAULT_ACCESS_MODE: &str = "AUTO";
pub const PRESENT: &str = "현재";

pub const REPLY_NETWORK: &str = "네트워크를 확인하고 다시 시도해 주세요.";
pub const REPLY_LATER: &str = "잠시 뒤에 다시 시도해 주세요.";
pub const REPLY_REAUTH: &str = "탈퇴는 로그인한 지 10분 안에만 할 수 있어요. 인증번호를 다시 받아 주세요.";
pub const REPLY_CODE_WRONG: &str = "인증번호가 맞지 않아요. 다시 확인해 주세요.";
pub const REPLY_INVITE_LIMIT: &str = "초대 링크를 모두 만들었어요.";
pub const REPLY_INVITE_CLOSED: &str = "입장한 뒤에 초대 링크를 만들 수 있어요.";
pub const REPLY_CAREER: &str = "기간은 2024.02 형식으로, 시작이 종료보다 앞서게 적어 주세요.";
pub const REPLY_NO_PHONE: &str = "인증번호를 보낼 수 없어요. 계정에 등록된 전화번호를 확인해 주세요.";
pub const REPLY_TENURE: &str = "연차는 0~20 사이 숫자로 적어 주세요.";
pub const REPLY_SKILLS: &str = "기술은 50개까지, 하나에 40자까지 적을 수 있어요.";
pub const REPLY_DELETE_FAILED: &str = "탈퇴하지 못했어요. 잠시 후 다시 시도해 주세요.";

pub const LANGS: [(&str, &str); 2] = [("ko", "한국어"), ("en", "English")];
pub const THEMES: [(&str, &str); 3] = [("light", "라이트"), ("dark", "다크"), ("system", "시스템")];
pub const READ_FILES_KEY: &str = "allowAiReadMyFiles";
pub const READ_FILES_LABEL: &str = "내 자료 읽기 허용";
pub const FAILED_MARKETING: &str = "알림 수신 설정을 바꾸지 못했어요";
pub const FAILED_REFERENCE: &str = "동의를 바꾸지 못했어요";
pub const FAILED_MEMORY_UPDATE: &str = "기억을 고치지 못했어요";
pub const FAILED_MEMORY_REMOVE: &str = "기억을 지우지 못했어요";
pub const FAILED_CONVERSATION_MEMORY_REMOVE: &str = "대화 기억을 지우지 못했어요";
pub const RETRY_BODY: &str = "잠시 뒤에 다시 해 주세요.";
pub const MAILTO: &str = "mailto:";
