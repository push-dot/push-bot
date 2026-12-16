pub const KIND_LOGIN: &str = "login";
pub const KIND_OTP: &str = "otp";
pub const KIND_SECRET: &str = "secret";
pub const METHOD_GOOGLE: &str = "google";
pub const METHOD_PASSWORD: &str = "password";
pub const MODE_EPHEMERAL: &str = "ephemeral";

pub const STATUS_PENDING: &str = "pending";
pub const STATUS_DONE: &str = "done";
pub const STATUS_CANCELED: &str = "canceled";
pub const STATUS_EXPIRED: &str = "expired";
pub const STATUS_APPROVED: &str = "approved";
pub const STATUS_DENIED: &str = "denied";

pub const FLOW_SECURE_INPUT: &str = "secureInput";
pub const FLOW_LOGIN_METHOD: &str = "loginMethod";
pub const FLOW_SECRET_USE: &str = "secretUse";

pub const ERROR_EXPIRED: &str = "REQUEST_EXPIRED";

pub const NOTE_PERSISTENT: &str = "안전하게 저장해 둬요";
pub const NOTE_EPHEMERAL: &str = "한 번만 쓰고 바로 지워요";
pub const NOTE_REFUSED_TITLE: &str = "이 정보는 받지 않아요";
pub const NOTE_REFUSED_BODY: &str = "주민등록번호와 카드 번호는 받지 않아요. 여기에 입력하지 마세요.";
pub const NOTICE_SECRET_IN_CHAT: &str = "비밀번호가 보여서 메시지에서 지웠어요. 비밀번호는 보안 입력 카드로 입력해 주세요.";

pub const FAILED_LOAD: &str = "불러오지 못했어요";
pub const FAILED_DELETE: &str = "지우지 못했어요. 다시 해 주세요";
pub const FAILED_DISCONNECT: &str = "끊지 못했어요. 다시 해 주세요";
pub const FAILED_METHOD: &str = "바꾸지 못했어요. 다시 해 주세요";
pub const FAILED_SUBMIT: &str = "저장하지 못했어요. 다시 해 주세요";
pub const FAILED_EXPIRED: &str = "요청 시간이 지났어요";
pub const FAILED_CHOOSE: &str = "선택하지 못했어요. 다시 해 주세요";
pub const FAILED_USE: &str = "처리하지 못했어요. 다시 해 주세요";
