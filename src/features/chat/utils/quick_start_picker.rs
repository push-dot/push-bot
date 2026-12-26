use super::quick_start_items::QsPosting;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::names::display_name;
use crate::shared::utils::number::{js_round, to_fixed};
use crate::shared::utils::sensitive::kinds_text;
use crate::shared::utils::time::Local;

const BYTES_PER_KB: f64 = 1000.0;
const BYTES_PER_MB: f64 = 1_000_000.0;
pub const MATERIAL_RECENT: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct PickRow {
    pub id: String,
    pub title: String,
    pub meta: String,
    pub notice: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickSection {
    pub title: String,
    pub rows: Vec<PickRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickDoc {
    pub id: String,
    pub file_name: String,
    pub size: f64,
    pub created_at: String,
    pub original_removed_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickPosting {
    pub posting: QsPosting,
    pub deadline: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChangeRow {
    pub id: String,
    pub label: String,
    pub sub: String,
    pub chevron: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChangeView {
    pub title: String,
    pub message: String,
    pub rows: Vec<ChangeRow>,
    pub more: bool,
}

pub fn dday(language: &str, iso: &str, now: &Local) -> String {
    let Some(at) = now.zone.parse(iso) else {
        return catalog_text(language, "chat.quickStart.deadline.closed", &[]);
    };
    match now.zone.days_between(now, &at) {
        n if n > 0 => format!("D-{n}"),
        0 => "D-Day".into(),
        _ => catalog_text(language, "chat.quickStart.deadline.closed", &[]),
    }
}

fn truthy(n: Option<f64>) -> Option<f64> {
    n.filter(|n| *n != 0.0 && !n.is_nan())
}

fn career_label(language: &str, min: f64, max: Option<f64>) -> String {
    match truthy(max) {
        None if min == 0.0 => catalog_text(language, "chat.quickStart.career.newcomer", &[]),
        Some(max) => {
            let min = min.to_string();
            let max = max.to_string();
            catalog_text(language, "chat.quickStart.career.range", &[("min", &min), ("max", &max)])
        }
        None => {
            let min = min.to_string();
            catalog_text(language, "chat.quickStart.career.minPlus", &[("min", &min)])
        }
    }
}

pub fn doc_meta(language: &str, size: f64, created_at: &str, now: &Local) -> String {
    let size = if size >= BYTES_PER_MB {
        format!("{}MB", to_fixed(size / BYTES_PER_MB, 1))
    } else {
        format!("{}KB", js_round(size / BYTES_PER_KB).max(1.0))
    };
    let day = now.zone.parse(created_at).map_or_else(
        || catalog_text(language, "chat.quickStart.date.unknown", &[]),
        |at| {
            let month = at.month.to_string();
            let day = at.day.to_string();
            catalog_text(language, "chat.quickStart.date.monthDay", &[("m", &month), ("d", &day)])
        },
    );
    format!("{size} · {day}")
}

pub fn posting_meta(language: &str, p: &PickPosting, now: &Local) -> String {
    let q = &p.posting;
    let career = if q.career_min == 0.0 && truthy(q.career_max).is_none() {
        career_label(language, q.career_min, q.career_max)
    } else {
        let career = career_label(language, q.career_min, q.career_max);
        catalog_text(language, "chat.quickStart.career.withLabel", &[("career", &career)])
    };
    let deadline = p.deadline.as_deref().filter(|d| !d.is_empty()).map(|d| dday(language, d, now));
    [Some(q.location.clone()), Some(career), deadline]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn doc_rows(language: &str, docs: &[PickDoc], now: &Local) -> Vec<PickRow> {
    docs.iter()
        .map(|d| PickRow {
            id: d.id.clone(),
            title: display_name(&d.file_name).into(),
            meta: doc_meta(language, d.size, &d.created_at, now),
            notice: match d.original_removed_reason.as_deref() {
                Some(reason) => kinds_text(language, "upload.originalRemoved", &[reason]),
                None => String::new(),
            },
        })
        .collect()
}

pub fn posting_rows(language: &str, postings: &[PickPosting], now: &Local) -> Vec<PickRow> {
    postings
        .iter()
        .map(|p| PickRow {
            id: p.posting.id.clone(),
            title: format!("{} · {}", p.posting.company, p.posting.title),
            meta: posting_meta(language, p, now),
            notice: String::new(),
        })
        .collect()
}

pub fn pick_sections(language: &str, docs: &[PickDoc], postings: &[PickPosting], now: &Local) -> Vec<PickSection> {
    vec![
        PickSection {
            title: catalog_text(language, "chat.quickStart.pick.docs", &[]),
            rows: doc_rows(language, docs, now),
        },
        PickSection {
            title: catalog_text(language, "chat.quickStart.pick.bookmarks", &[]),
            rows: posting_rows(language, postings, now),
        },
    ]
}

pub fn with_material(draft: &str, text: &str) -> String {
    if draft.is_empty() {
        text.into()
    } else {
        format!("{draft} {text}")
    }
}

fn list_of(title: &str, empty: &str, rows: Vec<PickRow>) -> ChangeView {
    ChangeView {
        title: title.into(),
        message: if rows.is_empty() { empty.into() } else { String::new() },
        more: rows.len() > MATERIAL_RECENT,
        rows: rows
            .into_iter()
            .take(MATERIAL_RECENT)
            .map(|r| ChangeRow {
                id: r.id,
                label: r.title,
                sub: r.meta,
                chevron: false,
            })
            .collect(),
    }
}

fn change_row(id: &str, label: &str, chevron: bool) -> ChangeRow {
    ChangeRow {
        id: id.into(),
        label: label.into(),
        sub: String::new(),
        chevron,
    }
}

pub fn change_view(language: &str, step: &str, label: &str, docs: &[PickDoc], postings: &[PickPosting], now: &Local) -> ChangeView {
    match step {
        "docs" => list_of(
            &catalog_text(language, "chat.quickStart.pick.docsTitle", &[]),
            &catalog_text(language, "chat.quickStart.pick.docsEmpty", &[]),
            doc_rows(language, docs, now),
        ),
        "bookmarks" => list_of(
            &catalog_text(language, "chat.quickStart.pick.bookmarksTitle", &[]),
            &catalog_text(language, "chat.quickStart.pick.bookmarksEmpty", &[]),
            posting_rows(language, postings, now),
        ),
        "link" => ChangeView {
            title: catalog_text(language, "chat.quickStart.pick.linkTitle", &[]),
            message: String::new(),
            rows: vec![],
            more: false,
        },
        _ => ChangeView {
            title: catalog_text(language, "chat.quickStart.pick.changeTitle", &[]),
            message: display_name(label).into(),
            rows: vec![
                change_row("docs", &catalog_text(language, "chat.quickStart.pick.fromDocs", &[]), true),
                change_row("bookmarks", &catalog_text(language, "chat.quickStart.pick.fromBookmarks", &[]), true),
                change_row("file", &catalog_text(language, "chat.pick.fromFile", &[]), false),
                change_row("link", &catalog_text(language, "chat.pick.pasteLink", &[]), true),
            ],
            more: false,
        },
    }
}
