use crate::shared::utils::push_be::{PUSH_BE_PRODUCTION, PUSH_BE_STAGING};

pub const ROOT_ID: &str = "root";
pub const MODEL_SELECTED: &str = "/selected";
pub const SUBMIT_OPTION_ID: &str = "submit";
pub const APPLY_LABELS: [(&str, &str); 4] = [
    ("", "에 바로 지원하기"),
    ("", " 공고에서 지원하기"),
    ("Apply to ", " now"),
    ("Apply on the ", " posting"),
];
pub const HEADING_TEXT_ID: &str = "title";
pub const MAX_DEPTH: usize = 4;
pub const CONTAINER_TYPES: [&str; 7] = ["Row", "Column", "List", "Card", "Button", "Tabs", "Modal"];
pub const LOCAL_PATH: &str = "/_local";
pub const MINUS_SIGN: &str = "−";
pub const UNKNOWN_ICON: &str = "questionmark.circle";
pub const MEDIA_ORIGINS: [&str; 2] = [PUSH_BE_PRODUCTION, PUSH_BE_STAGING];
pub const LOCAL_NAMES: [&str; 6] = ["open_review", "share", "result_action", "open_plan", "change", "open_posting"];
pub const JUSTIFY: [&str; 7] = ["start", "center", "end", "spaceBetween", "spaceAround", "spaceEvenly", "stretch"];
pub const ALIGN: [&str; 4] = ["start", "center", "end", "stretch"];
pub const DISTRIBUTED: [&str; 3] = ["spaceBetween", "spaceAround", "spaceEvenly"];

pub const ICONS: [(&str, &str); 53] = [
    ("accountCircle", "person.crop.circle"),
    ("add", "plus"),
    ("arrowBack", "arrow.backward"),
    ("arrowForward", "arrow.forward"),
    ("arrowUpward", "arrow.up"),
    ("arrowDownward", "arrow.down"),
    ("attachFile", "paperclip"),
    ("calendarToday", "calendar"),
    ("call", "phone"),
    ("camera", "camera"),
    ("check", "checkmark"),
    ("close", "xmark"),
    ("delete", "trash"),
    ("download", "arrow.down.to.line"),
    ("edit", "pencil"),
    ("event", "calendar.badge.clock"),
    ("error", "exclamationmark.circle"),
    ("favorite", "heart.fill"),
    ("favoriteOff", "heart"),
    ("folder", "folder"),
    ("help", "questionmark.circle"),
    ("home", "house"),
    ("info", "info.circle"),
    ("locationOn", "mappin.and.ellipse"),
    ("lock", "lock"),
    ("lockOpen", "lock.open"),
    ("mail", "envelope"),
    ("menu", "line.3.horizontal"),
    ("moreVert", "ellipsis"),
    ("moreHoriz", "ellipsis"),
    ("notifications", "bell"),
    ("notificationsOff", "bell.slash"),
    ("pause", "pause.fill"),
    ("payment", "creditcard"),
    ("person", "person"),
    ("phone", "phone"),
    ("photo", "photo"),
    ("play", "play.fill"),
    ("print", "printer"),
    ("priorityHigh", "exclamationmark.triangle"),
    ("refresh", "arrow.clockwise"),
    ("search", "magnifyingglass"),
    ("send", "paperplane"),
    ("settings", "gearshape"),
    ("share", "square.and.arrow.up"),
    ("shoppingCart", "cart"),
    ("star", "star.fill"),
    ("starOff", "star"),
    ("stop", "stop.fill"),
    ("upload", "arrow.up.to.line"),
    ("visibility", "eye"),
    ("visibilityOff", "eye.slash"),
    ("warning", "exclamationmark.triangle"),
];
