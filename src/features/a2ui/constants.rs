use crate::shared::utils::push_be::{PUSH_BE_PRODUCTION, PUSH_BE_STAGING};

pub const ROOT_ID: &str = "root";
pub const MODEL_SELECTED: &str = "/selected";
pub const SUBMIT_OPTION_ID: &str = "submit";
pub const APPLY_SUFFIX: &str = "에 바로 지원하기";
pub const APPLY_TO: &str = "에 바로 지원해 줘";
pub const APPLY_PLAIN: &str = "바로 지원해 줘";
pub const SAVE_RETRY_TEXT: &str = "내 서류에 저장해 줘";
pub const HEADING_TEXT_ID: &str = "title";
pub const MAX_DEPTH: usize = 4;
pub const CONTAINER_TYPES: [&str; 7] = ["Row", "Column", "List", "Card", "Button", "Tabs", "Modal"];
pub const LOCAL_PATH: &str = "/_local";
pub const MINUS_SIGN: &str = "−";
pub const MISSING_PREFIX: &str = "부족한 키워드";
pub const FIT_EXAMPLES: [(&str, f64); 3] = [("기술 스택", 8.0), ("경력", 6.5), ("도메인", 5.0)];
pub const UNKNOWN_ICON: &str = "questionmark.circle";
pub const MEDIA_ORIGINS: [&str; 2] = [PUSH_BE_PRODUCTION, PUSH_BE_STAGING];
pub const LOCAL_NAMES: [&str; 6] = ["open_review", "share", "result_action", "open_plan", "change", "open_posting"];
pub const JUSTIFY: [&str; 7] = ["start", "center", "end", "spaceBetween", "spaceAround", "spaceEvenly", "stretch"];
pub const ALIGN: [&str; 4] = ["start", "center", "end", "stretch"];
pub const DISTRIBUTED: [&str; 3] = ["spaceBetween", "spaceAround", "spaceEvenly"];

pub const ICONS: [(&str, &str, &str); 53] = [
    ("accountCircle", "person.crop.circle", "계정"),
    ("add", "plus", "추가"),
    ("arrowBack", "arrow.backward", "뒤로"),
    ("arrowForward", "arrow.forward", "앞으로"),
    ("arrowUpward", "arrow.up", "위로"),
    ("arrowDownward", "arrow.down", "아래로"),
    ("attachFile", "paperclip", "파일 첨부"),
    ("calendarToday", "calendar", "달력"),
    ("call", "phone", "전화"),
    ("camera", "camera", "카메라"),
    ("check", "checkmark", "확인"),
    ("close", "xmark", "닫기"),
    ("delete", "trash", "삭제"),
    ("download", "arrow.down.to.line", "내려받기"),
    ("edit", "pencil", "편집"),
    ("event", "calendar.badge.clock", "일정"),
    ("error", "exclamationmark.circle", "오류"),
    ("favorite", "heart.fill", "좋아요"),
    ("favoriteOff", "heart", "좋아요 취소"),
    ("folder", "folder", "폴더"),
    ("help", "questionmark.circle", "도움말"),
    ("home", "house", "홈"),
    ("info", "info.circle", "정보"),
    ("locationOn", "mappin.and.ellipse", "위치"),
    ("lock", "lock", "잠금"),
    ("lockOpen", "lock.open", "잠금 해제"),
    ("mail", "envelope", "메일"),
    ("menu", "line.3.horizontal", "메뉴"),
    ("moreVert", "ellipsis", "더 보기"),
    ("moreHoriz", "ellipsis", "더 보기"),
    ("notifications", "bell", "알림"),
    ("notificationsOff", "bell.slash", "알림 끄기"),
    ("pause", "pause.fill", "일시 정지"),
    ("payment", "creditcard", "결제"),
    ("person", "person", "사람"),
    ("phone", "phone", "전화"),
    ("photo", "photo", "사진"),
    ("play", "play.fill", "재생"),
    ("print", "printer", "인쇄"),
    ("priorityHigh", "exclamationmark.triangle", "중요"),
    ("refresh", "arrow.clockwise", "새로 고침"),
    ("search", "magnifyingglass", "검색"),
    ("send", "paperplane", "보내기"),
    ("settings", "gearshape", "설정"),
    ("share", "square.and.arrow.up", "공유"),
    ("shoppingCart", "cart", "장바구니"),
    ("star", "star.fill", "별표"),
    ("starOff", "star", "별표 해제"),
    ("stop", "stop.fill", "정지"),
    ("upload", "arrow.up.to.line", "올리기"),
    ("visibility", "eye", "보기"),
    ("visibilityOff", "eye.slash", "숨기기"),
    ("warning", "exclamationmark.triangle", "경고"),
];
