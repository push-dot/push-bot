use super::quick_start_items::{localized_doc_name, QsItem};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::names::has_batchim;
use crate::shared::utils::text::{is_js_space, js_trim};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QsInput {
    pub picked: Vec<QsItem>,
    pub url: String,
    pub chips: Vec<String>,
    pub option: bool,
    pub doc: String,
    pub document_id: String,
    pub task: String,
    pub custom: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub title: String,
    pub message: String,
    pub intent: String,
    pub document_id: String,
}

fn strip_scheme(url: &str) -> Option<&str> {
    url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))
}

pub fn eul_reul(word: &str) -> String {
    format!("{word}{}", if has_batchim(word) { "을" } else { "를" })
}

fn eul_reul_for(language: &str, word: &str) -> String {
    if language.get(..2).is_some_and(|prefix| prefix.eq_ignore_ascii_case("en")) {
        word.to_string()
    } else {
        eul_reul(word)
    }
}

fn url_like(url: &str) -> bool {
    let Some(rest) = strip_scheme(url) else { return false };
    let token = &rest[..rest.find(is_js_space).unwrap_or(rest.len())];
    token.char_indices().any(|(i, c)| c == '.' && i > 0 && i + 1 < token.len())
}

fn host(url: &str) -> &str {
    let rest = strip_scheme(url).unwrap_or(url);
    &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())]
}

fn sent(title: String, message: String, intent: &str, document_id: &str) -> Option<Sent> {
    Some(Sent {
        title,
        message,
        intent: intent.into(),
        document_id: document_id.into(),
    })
}

fn topic_of(i: &QsInput) -> String {
    let custom = js_trim(&i.custom);
    if !custom.is_empty() {
        return custom.into();
    }
    i.picked.first().map(|p| p.title.clone()).unwrap_or_default()
}

fn calendar_ask(language: &str, task: &str) -> (String, String) {
    let deadline = catalog_text(language, "chat.quick.task.deadline", &[]);
    let interviews = catalog_text(language, "chat.quick.task.interviews", &[]);
    let reminders = catalog_text(language, "chat.quick.task.reminders", &[]);
    if task == deadline {
        return (deadline, catalog_text(language, "chat.quickStart.prompt.calendar.deadlineAsk", &[]));
    }
    if task == interviews {
        return (interviews, catalog_text(language, "chat.quickStart.prompt.calendar.interviewsAsk", &[]));
    }
    if task == reminders {
        return (reminders, catalog_text(language, "chat.quickStart.prompt.calendar.remindersAsk", &[]));
    }
    (
        catalog_text(language, "chat.quickStart.prompt.calendar.defaultTitle", &[]),
        catalog_text(language, "chat.quickStart.prompt.calendar.defaultAsk", &[]),
    )
}

pub fn start_of(language: &str, key: &str, i: &QsInput) -> Option<Sent> {
    let first = i.picked.first();
    let doc_id = i.document_id.as_str();
    match key {
        "link" if url_like(js_trim(&i.url)) => {
            let host = host(&i.url);
            let url = js_trim(&i.url);
            let doc = eul_reul_for(language, &localized_doc_name(language, &i.doc));
            sent(
                catalog_text(language, "chat.quickStart.prompt.link.title", &[("host", host)]),
                catalog_text(language, "chat.quickStart.prompt.link.message", &[("url", url), ("doc", &doc)]),
                "match_posting",
                doc_id,
            )
        }
        "match" if !i.chips.is_empty() => {
            let only_fit = if i.option {
                format!(". {}", catalog_text(language, "chat.quickStart.prompt.match.fitOnly", &[]))
            } else {
                String::new()
            };
            let chips = i.chips.join(" · ");
            sent(
                catalog_text(language, "chat.quickStart.prompt.match.title", &[]),
                catalog_text(language, "chat.quickStart.prompt.match.message", &[("chips", &chips), ("only_fit", &only_fit)]),
                "find_postings",
                doc_id,
            )
        }
        "gap" => first.and_then(|j| {
            sent(
                catalog_text(language, "chat.quickStart.prompt.gap.title", &[("company", &j.over)]),
                catalog_text(language, "chat.quickStart.prompt.gap.message", &[("company", &j.over), ("title", &j.title)]),
                "gaps",
                doc_id,
            )
        }),
        "fit" => first.and_then(|j| {
            sent(
                catalog_text(language, "chat.quickStart.prompt.fit.title", &[("company", &j.over)]),
                catalog_text(language, "chat.quickStart.prompt.fit.message", &[("company", &j.over), ("title", &j.title)]),
                "fit",
                doc_id,
            )
        }),
        "boost" => first.filter(|_| !i.doc.is_empty()).and_then(|j| {
            sent(
                catalog_text(language, "chat.quickStart.prompt.boost.title", &[("company", &j.over)]),
                catalog_text(
                    language,
                    "chat.quickStart.prompt.boost.message",
                    &[("company", &j.over), ("title", &j.title), ("doc", &localized_doc_name(language, &i.doc))],
                ),
                "boost",
                doc_id,
            )
        }),
        "deadline" => sent(
            catalog_text(language, "chat.quickStart.deadline.label", &[]),
            catalog_text(language, "chat.quickStart.prompt.deadline.message", &[]),
            "deadline_postings",
            "",
        ),
        "status" if !i.picked.is_empty() => {
            let names = i.picked.iter().map(|p| p.over.as_str()).collect::<Vec<_>>().join(", ");
            sent(
                catalog_text(language, "chat.quickStart.status.label", &[]),
                catalog_text(language, "chat.quickStart.prompt.status.message", &[("names", &names)]),
                "applications",
                "",
            )
        }
        "calendar" => {
            let (title, ask) = calendar_ask(language, &i.task);
            sent(
                title,
                catalog_text(language, "chat.quickStart.prompt.calendar.message", &[("task", &i.task), ("ask", &ask)]),
                "calendar",
                "",
            )
        }
        "hub" if !i.picked.is_empty() => {
            let parts = i.picked.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join(", ");
            let parts = eul_reul_for(language, &parts);
            sent(
                catalog_text(language, "chat.quickStart.hub.label", &[]),
                catalog_text(language, "chat.quickStart.prompt.hub.message", &[("parts", &parts)]),
                "hub_profile",
                doc_id,
            )
        }
        "exp" => Some(topic_of(i)).filter(|t| !t.is_empty()).and_then(|topic| {
            sent(
                catalog_text(language, "chat.quickStart.prompt.exp.title", &[("topic", &topic)]),
                catalog_text(language, "chat.quickStart.prompt.exp.message", &[("topic", &topic)]),
                "experience",
                doc_id,
            )
        }),
        "reply" => first.and_then(|o| {
            sent(
                catalog_text(language, "chat.quickStart.prompt.reply.title", &[("name", &o.title)]),
                catalog_text(language, "chat.quickStart.prompt.reply.message", &[("name", &o.title), ("body", &o.body)]),
                "offer_reply",
                "",
            )
        }),
        "coffee" => first.and_then(|w| {
            sent(
                catalog_text(language, "chat.quickStart.prompt.coffee.title", &[("name", &w.title)]),
                catalog_text(language, "chat.quickStart.prompt.coffee.message", &[("name", &w.title)]),
                "coffee_chat",
                "",
            )
        }),
        "post" => Some(topic_of(i)).filter(|t| !t.is_empty()).and_then(|topic| {
            sent(
                topic.clone(),
                catalog_text(language, "chat.quickStart.prompt.post.message", &[("topic", &topic)]),
                "career_post",
                "",
            )
        }),
        _ => None,
    }
}

pub fn copied_link(text: &str) -> String {
    let trimmed = js_trim(text);
    match strip_scheme(trimmed) {
        Some(rest) if !rest.is_empty() && !rest.chars().any(is_js_space) => trimmed.into(),
        _ => String::new(),
    }
}

pub fn without_scheme(url: &str) -> &str {
    strip_scheme(url).unwrap_or(url)
}
