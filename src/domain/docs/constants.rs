pub const PRESENT: &str = "현재";
pub const PREVIEW_SUFFIX: &str = " 서류 미리보기";
pub const DOC_RENAME_FAILED: &str = "서류 이름을 바꾸지 못했어요";
pub const DOC_TO_PROFILE_FAILED: &str = "지원용 프로필을 만들지 못했어요";
pub const DOC_COPY_FAILED: &str = "서류를 복제하지 못했어요";
pub const SET_BASE_FAILED: &str = "기본 프로필로 바꾸지 못했어요";
pub const DOC_TITLE_MAX: usize = 40;
pub const COPY_TITLE_MAX: usize = 300;
pub const COPY_SUFFIX: &str = " 사본";
pub const COPY_DEFAULT_TEMPLATE: &str = "SIMPLE";
pub const COPY_DEFAULT_LANGUAGE: &str = "ko";
pub const JOINER: &str = " · ";
pub const NEWCOMER: &str = "신입";

pub const INTRO_ALIASES: [&str; 2] = ["소개", "intro"];
pub const CAREERS_ALIASES: [&str; 3] = ["경력", "careers", "career"];
pub const SKILLS_ALIASES: [&str; 4] = ["기술", "기술 스택", "skills", "skill"];
pub const HEADLINE_ALIASES: [&str; 3] = ["한 줄", "헤드라인", "headline"];
pub const STOPPED_JOB: [&str; 3] = ["FAILED", "DEAD", "CANCELLED"];
pub const DONE_JOB: &str = "DONE";
pub const CONTACT_LINK_KINDS: [&str; 3] = ["github", "portfolio", "blog"];

pub const JOB_LABELS: [(&str, &str); 8] = [
    ("dev", "개발"),
    ("data", "데이터"),
    ("design", "디자인"),
    ("plan", "기획"),
    ("marketing", "마케팅"),
    ("sales", "영업"),
    ("hr", "인사"),
    ("ops", "경영지원"),
];
