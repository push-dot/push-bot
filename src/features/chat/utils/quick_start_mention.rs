use crate::features::applications::brand_color;
use crate::features::my::ago_text_in;
use crate::shared::api::contract::LinkKind;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::hangul::search_hangul;
use crate::shared::utils::names::display_name;
use crate::shared::utils::number::js_round;
use crate::shared::utils::text::{initial_of, is_js_space};
use crate::shared::utils::time::Zone;

const BYTES_PER_KB: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MentionKind {
    Posting,
    File,
    Link,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MentionItem {
    pub id: String,
    pub kind: MentionKind,
    pub title: String,
    pub sub: String,
    pub mark: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MentionGroup {
    pub title: String,
    pub items: Vec<MentionItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MentionPosting {
    pub id: String,
    pub company: String,
    pub title: String,
    pub location: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MentionDoc {
    pub id: String,
    pub file_name: String,
    pub size: f64,
    pub created_at: String,
    pub origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MentionLink {
    pub id: String,
    pub title: String,
    pub url: String,
    pub kind: LinkKind,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MentionSources {
    pub postings: Vec<MentionPosting>,
    pub docs: Vec<MentionDoc>,
    pub links: Vec<MentionLink>,
}

fn link_kind_label(language: &str, kind: LinkKind) -> String {
    match kind {
        LinkKind::Job => catalog_text(language, "materials.link.kind.job", &[]),
        LinkKind::Github => "GitHub".into(),
        LinkKind::Portfolio => catalog_text(language, "materials.link.kind.portfolio", &[]),
        LinkKind::Blog => catalog_text(language, "materials.link.kind.blog", &[]),
        LinkKind::Other => catalog_text(language, "materials.link.kind.other", &[]),
    }
}

fn bare_url(url: &str) -> &str {
    let url = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    url.strip_suffix('/').unwrap_or(url)
}

fn doc_sub(language: &str, d: &MentionDoc, now: f64, zone: Zone) -> String {
    let ago = ago_text_in(language, &d.created_at, now, zone);
    if d.origin.as_deref() == Some("AI") {
        format!("{} · {ago}", catalog_text(language, "chat.mention.doc.aiMade", &[]))
    } else {
        format!("{ago} · {}KB", js_round(d.size / BYTES_PER_KB).max(1.0))
    }
}

fn mention(id: &str, kind: MentionKind, title: String, sub: String) -> MentionItem {
    MentionItem {
        id: id.into(),
        kind,
        title,
        sub,
        mark: String::new(),
        color: String::new(),
    }
}

pub fn mention_groups(language: &str, src: &MentionSources, now: f64, zone: Zone) -> Vec<MentionGroup> {
    let postings = src
        .postings
        .iter()
        .map(|p| MentionItem {
            mark: initial_of(&p.company),
            color: brand_color(&p.company).into(),
            ..mention(&p.id, MentionKind::Posting, p.title.clone(), format!("{} · {}", p.company, p.location))
        })
        .collect();
    let docs = src
        .docs
        .iter()
        .map(|d| mention(&d.id, MentionKind::File, display_name(&d.file_name).into(), doc_sub(language, d, now, zone)))
        .collect();
    let links = src
        .links
        .iter()
        .map(|l| {
            mention(
                &l.id,
                MentionKind::Link,
                l.title.clone(),
                format!("{} · {}", link_kind_label(language, l.kind), bare_url(&l.url)),
            )
        })
        .collect();
    vec![
        MentionGroup {
            title: catalog_text(language, "chat.mention.group.postings", &[]),
            items: postings,
        },
        MentionGroup {
            title: catalog_text(language, "chat.mention.group.docs", &[]),
            items: docs,
        },
        MentionGroup {
            title: catalog_text(language, "chat.mention.group.links", &[]),
            items: links,
        },
    ]
}

fn trailing_at(text: &str) -> Option<usize> {
    let at = text.rfind('@')?;
    (!text[at + 1..].chars().any(is_js_space)).then_some(at)
}

pub fn mention_query(text: &str) -> Option<String> {
    let at = trailing_at(text)?;
    let opens = text[..at].chars().next_back().is_none_or(is_js_space);
    opens.then(|| text[at + 1..].to_string())
}

pub fn insert_mention(text: &str, title: &str) -> String {
    match trailing_at(text) {
        Some(at) => format!("{}@{title} ", &text[..at]),
        None => text.into(),
    }
}

pub fn filter_mentions(groups: &[MentionGroup], query: &str) -> Vec<MentionGroup> {
    groups
        .iter()
        .map(|g| MentionGroup {
            title: g.title.clone(),
            items: search_hangul(&g.items, query, |i| vec![i.title.clone(), i.sub.clone()]),
        })
        .filter(|g| !g.items.is_empty())
        .collect()
}

pub fn first_mention(groups: &[MentionGroup], query: &str) -> Option<MentionItem> {
    if query.is_empty() {
        return None;
    }
    groups.first()?.items.first().cloned()
}

pub fn mention_empty(language: &str, query: &str) -> String {
    if query.is_empty() {
        return catalog_text(language, "chat.mention.none", &[]);
    }
    catalog_text(language, "chat.mention.empty", &[("query", query)])
}
