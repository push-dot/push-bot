pub const MAX_ATTACHMENTS: usize = 10;
pub const ADD_LINK_FAILED: &str = "링크를 추가하지 못했어요";
pub const ARCHIVED: &str = "ARCHIVED";
pub const REVISION_CONFLICT: &str = "REVISION_CONFLICT";
pub const CITED: &str = "경력 기록에서 쓰고 있어 지울 수 없어요";
pub const RESTORE_FAILED: &str = "되돌리지 못했어요";
pub const SEARCH_EMPTY_BODY: &str = "다른 단어로 다시 검색해 보세요.";
pub const DELETE_BODY: &str = "30일 뒤 완전히 지워져요.";
pub const ALWAYS_OPEN: &str = "상시 채용";
pub const MADE_BY_HAND: &str = "직접 올림";
pub const MADE_BY_BOT: &str = "Bot이 만듦";
pub const PUSH_PROFILE: &str = "Push 프로필";
pub const POSTING_FOR: &str = "공고용";
pub const NEWCOMER: &str = "신입";
pub const SOON_DAYS: i64 = 7;
pub const JOINER: &str = " · ";
pub const PROFILE_HOSTS: [&str; 1] = ["github.com"];
pub const LINKEDIN_HOST: &str = "linkedin.com";
pub const BLOG_HINTS: [&str; 5] = ["velog", "tistory", "medium", "brunch", "blog"];
pub const PORTFOLIO_HINTS: [&str; 3] = ["notion", "portfolio", "behance"];
pub const JOB_HINTS: [&str; 7] = ["career", "jobs", "recruit", "wanted", "saramin", "jobkorea", "greeting"];
pub const GITHUB_HINT: &str = "github.com";
pub const GITHUB_ORIGIN: &str = "https://github.com/";
pub const HTTPS: &str = "https://";

pub const FACT_KIND: &str = "종류";
pub const FACT_POSTING: &str = "공고";
pub const FACT_MADE_AT: &str = "만든 곳";
pub const FACT_EDITED: &str = "수정";
pub const FACT_USED_IN: &str = "쓰인 대화";
pub const FACT_DEADLINE: &str = "마감";
pub const FACT_CAREER: &str = "경력";
pub const FACT_LOCATION: &str = "위치";
pub const FACT_BOOKMARK: &str = "북마크";
pub const FACT_ADDRESS: &str = "주소";
pub const FACT_ADDED: &str = "추가";

pub const EMPLOYMENT_LABEL: [(&str, &str); 5] = [
    ("full_time", "정규직"),
    ("contract", "계약직"),
    ("intern", "인턴"),
    ("freelance", "프리랜서"),
    ("dispatch", "파견"),
];
pub const PRESENT: &str = "현재";
pub const PREVIEW_SUFFIX: &str = " 서류 미리보기";
pub const DOC_RENAME_FAILED: &str = "서류 이름을 바꾸지 못했어요";
pub const UNREADABLE_SOURCE: &str = "UNREADABLE_SOURCE";
pub const DOC_UNREADABLE: &str = "글자를 읽지 못한 파일이에요. 글자가 들어 있는 PDF로 다시 올려 주세요";
pub const DOC_TO_PROFILE_FAILED: &str = "지원용 프로필을 만들지 못했어요";
pub const DOC_COPY_FAILED: &str = "서류를 복제하지 못했어요";
pub const SET_BASE_FAILED: &str = "기본 프로필로 바꾸지 못했어요";
pub const SHARE_LINK_FAILED: &str = "공유 링크를 만들지 못했어요. 잠시 뒤에 다시 해 주세요.";
pub const SHARE_REVOKE_FAILED: &str = "공유 링크를 끊지 못했어요. 잠시 뒤에 다시 해 주세요.";
pub const DOC_TITLE_MAX: usize = 40;
pub const COPY_TITLE_MAX: usize = 300;
pub const COPY_SUFFIX: &str = " 사본";
pub const COPY_DEFAULT_TEMPLATE: &str = "SIMPLE";
pub const COPY_DEFAULT_LANGUAGE: &str = "ko";

pub const INTRO_ALIASES: [&str; 2] = ["소개", "intro"];
pub const CAREERS_ALIASES: [&str; 3] = ["경력", "careers", "career"];
pub const PROJECTS_ALIASES: [&str; 3] = ["프로젝트", "projects", "project"];
pub const PROJECT_SPLIT: &str = " — ";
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
