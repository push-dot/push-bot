use crate::shared::utils::catalog::catalog_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickStart {
    pub key: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub title: String,
    pub description: String,
    pub layout: &'static str,
    pub action: String,
    pub multi: bool,
    pub instant: bool,
    pub list_label: String,
    pub doc_label: String,
    pub reads_hub: bool,
    pub custom: String,
}

#[derive(Debug, Clone, Copy)]
struct QuickStartMeta {
    key: &'static str,
    icon: &'static str,
    layout: &'static str,
    multi: bool,
    instant: bool,
    reads_hub: bool,
}

const QUICK_STARTS: [QuickStartMeta; 13] = [
    QuickStartMeta {
        key: "link",
        icon: "qs-job-link",
        layout: "link",
        multi: false,
        instant: false,
        reads_hub: true,
    },
    QuickStartMeta {
        key: "match",
        icon: "qs-match",
        layout: "match",
        multi: false,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "gap",
        icon: "qs-gap",
        layout: "pick",
        multi: false,
        instant: false,
        reads_hub: true,
    },
    QuickStartMeta {
        key: "fit",
        icon: "qs-fit",
        layout: "pick",
        multi: false,
        instant: false,
        reads_hub: true,
    },
    QuickStartMeta {
        key: "boost",
        icon: "qs-boost",
        layout: "pick",
        multi: false,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "deadline",
        icon: "qs-deadline",
        layout: "pick",
        multi: false,
        instant: true,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "status",
        icon: "qs-status",
        layout: "status",
        multi: true,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "calendar",
        icon: "qs-calendar",
        layout: "calendar",
        multi: false,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "hub",
        icon: "qs-hub",
        layout: "cards",
        multi: true,
        instant: false,
        reads_hub: true,
    },
    QuickStartMeta {
        key: "exp",
        icon: "qs-experience",
        layout: "cards",
        multi: false,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "reply",
        icon: "qs-reply",
        layout: "reply",
        multi: false,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "coffee",
        icon: "qs-coffee",
        layout: "pick",
        multi: false,
        instant: false,
        reads_hub: false,
    },
    QuickStartMeta {
        key: "post",
        icon: "qs-post",
        layout: "cards",
        multi: false,
        instant: false,
        reads_hub: false,
    },
];

const COMPANY_KEYS: [&str; 4] = ["fit", "gap", "boost", "exp"];

pub const HIDDEN_UNTIL_RECRUITING_APP: [&str; 10] = ["match", "gap", "fit", "boost", "deadline", "status", "calendar", "hub", "reply", "coffee"];

fn text(language: &str, meta: QuickStartMeta) -> QuickStart {
    let mut q = QuickStart {
        key: meta.key,
        label: String::new(),
        icon: meta.icon,
        title: String::new(),
        description: String::new(),
        layout: meta.layout,
        action: String::new(),
        multi: meta.multi,
        instant: meta.instant,
        list_label: String::new(),
        doc_label: String::new(),
        reads_hub: meta.reads_hub,
        custom: String::new(),
    };
    match meta.key {
        "link" => {
            q.label = catalog_text(language, "chat.quickStart.link.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.link.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.link.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.link.action", &[]);
        }
        "match" => {
            q.label = catalog_text(language, "chat.quickStart.match.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.match.title", &[]);
            q.action = catalog_text(language, "chat.quickStart.match.action", &[]);
        }
        "gap" => {
            q.label = catalog_text(language, "chat.quickStart.gap.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.gap.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.gap.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.gap.action", &[]);
            q.list_label = catalog_text(language, "chat.quickStart.list.postings", &[]);
        }
        "fit" => {
            q.label = catalog_text(language, "chat.quickStart.fit.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.fit.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.fit.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.fit.action", &[]);
            q.list_label = catalog_text(language, "chat.quickStart.list.postings", &[]);
        }
        "boost" => {
            q.label = catalog_text(language, "chat.quickStart.boost.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.boost.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.boost.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.boost.action", &[]);
            q.list_label = catalog_text(language, "chat.quickStart.list.postings", &[]);
            q.doc_label = catalog_text(language, "chat.quickStart.boost.doc", &[]);
        }
        "deadline" => {
            q.label = catalog_text(language, "chat.quickStart.deadline.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.deadline.title", &[]);
        }
        "status" => {
            q.label = catalog_text(language, "chat.quickStart.status.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.status.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.status.description", &[]);
            q.action = "count".into();
        }
        "calendar" => {
            q.label = catalog_text(language, "chat.quickStart.calendar.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.calendar.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.calendar.description", &[]);
            q.action = "tasks".into();
        }
        "hub" => {
            q.label = catalog_text(language, "chat.quickStart.hub.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.hub.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.hub.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.hub.action", &[]);
        }
        "exp" => {
            q.label = catalog_text(language, "chat.quickStart.exp.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.exp.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.exp.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.exp.action", &[]);
            q.custom = catalog_text(language, "chat.quickStart.exp.custom", &[]);
        }
        "reply" => {
            q.label = catalog_text(language, "chat.quickStart.reply.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.reply.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.reply.description", &[]);
        }
        "coffee" => {
            q.label = catalog_text(language, "chat.quickStart.coffee.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.coffee.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.coffee.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.coffee.action", &[]);
        }
        "post" => {
            q.label = catalog_text(language, "chat.quickStart.post.label", &[]);
            q.title = catalog_text(language, "chat.quickStart.post.title", &[]);
            q.description = catalog_text(language, "chat.quickStart.post.description", &[]);
            q.action = catalog_text(language, "chat.quickStart.post.action", &[]);
            q.custom = catalog_text(language, "chat.quickStart.post.custom", &[]);
        }
        _ => {}
    }
    q
}

pub fn quick_starts_for(language: &str, bot_kind: &str) -> Vec<QuickStart> {
    let visible = |q: &QuickStartMeta| !HIDDEN_UNTIL_RECRUITING_APP.contains(&q.key);
    if bot_kind == "company" {
        COMPANY_KEYS
            .iter()
            .filter_map(|key| QUICK_STARTS.iter().find(|q| q.key == *key))
            .filter(|q| visible(q))
            .map(|q| text(language, *q))
            .collect()
    } else {
        QUICK_STARTS.iter().filter(|q| visible(q)).map(|q| text(language, *q)).collect()
    }
}

pub fn quick_start_of(language: &str, key: &str) -> Option<QuickStart> {
    QUICK_STARTS.iter().find(|q| q.key == key).map(|q| text(language, *q))
}
