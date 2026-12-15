use super::quick_start_items::QsPosting;
use crate::shared::utils::names::display_name;
use crate::shared::utils::number::{js_round, to_fixed};
use crate::shared::utils::time::Local;

const BYTES_PER_KB: f64 = 1000.0;
const BYTES_PER_MB: f64 = 1_000_000.0;
pub const MATERIAL_RECENT: usize = 3;
pub const PICK_DOCS: &str = "서류";
pub const PICK_BOOKMARKS: &str = "북마크";

#[derive(Debug, Clone, PartialEq)]
pub struct PickRow {
    pub id: String,
    pub title: String,
    pub meta: String,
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

pub fn dday(iso: &str, now: &Local) -> String {
    let Some(at) = now.zone.parse(iso) else { return "마감".into() };
    match now.zone.days_between(now, &at) {
        n if n > 0 => format!("D-{n}"),
        0 => "D-Day".into(),
        _ => "마감".into(),
    }
}

fn truthy(n: Option<f64>) -> Option<f64> {
    n.filter(|n| *n != 0.0 && !n.is_nan())
}

fn career_label(min: f64, max: Option<f64>) -> String {
    match truthy(max) {
        None if min == 0.0 => "신입".into(),
        Some(max) => format!("{min}–{max}년"),
        None => format!("{min}년+"),
    }
}

pub fn doc_meta(size: f64, created_at: &str, now: &Local) -> String {
    let size = if size >= BYTES_PER_MB {
        format!("{}MB", to_fixed(size / BYTES_PER_MB, 1))
    } else {
        format!("{}KB", js_round(size / BYTES_PER_KB).max(1.0))
    };
    let day = now
        .zone
        .parse(created_at)
        .map_or("NaN월 NaN일".into(), |at| format!("{}월 {}일", at.month, at.day));
    format!("{size} · {day}")
}

pub fn posting_meta(p: &PickPosting, now: &Local) -> String {
    let q = &p.posting;
    let career = if q.career_min == 0.0 && truthy(q.career_max).is_none() {
        career_label(q.career_min, q.career_max)
    } else {
        format!("경력 {}", career_label(q.career_min, q.career_max))
    };
    let deadline = p.deadline.as_deref().filter(|d| !d.is_empty()).map(|d| dday(d, now));
    [Some(q.location.clone()), Some(career), deadline]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn doc_rows(docs: &[PickDoc], now: &Local) -> Vec<PickRow> {
    docs.iter()
        .map(|d| PickRow {
            id: d.id.clone(),
            title: display_name(&d.file_name).into(),
            meta: doc_meta(d.size, &d.created_at, now),
        })
        .collect()
}

pub fn posting_rows(postings: &[PickPosting], now: &Local) -> Vec<PickRow> {
    postings
        .iter()
        .map(|p| PickRow {
            id: p.posting.id.clone(),
            title: format!("{} · {}", p.posting.company, p.posting.title),
            meta: posting_meta(p, now),
        })
        .collect()
}

pub fn pick_sections(docs: &[PickDoc], postings: &[PickPosting], now: &Local) -> Vec<PickSection> {
    vec![
        PickSection {
            title: PICK_DOCS.into(),
            rows: doc_rows(docs, now),
        },
        PickSection {
            title: PICK_BOOKMARKS.into(),
            rows: posting_rows(postings, now),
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

pub fn change_view(step: &str, label: &str, docs: &[PickDoc], postings: &[PickPosting], now: &Local) -> ChangeView {
    match step {
        "docs" => list_of("내 서류", "올린 서류가 아직 없어요", doc_rows(docs, now)),
        "bookmarks" => list_of("북마크한 공고", "북마크한 공고가 아직 없어요", posting_rows(postings, now)),
        "link" => ChangeView {
            title: "링크를 붙여넣어 주세요".into(),
            message: String::new(),
            rows: vec![],
            more: false,
        },
        _ => ChangeView {
            title: "어떤 자료로 바꿀까요?".into(),
            message: display_name(label).into(),
            rows: vec![
                change_row("docs", "내 서류에서", true),
                change_row("bookmarks", "북마크한 공고에서", true),
                change_row("file", "파일에서 고르기", false),
                change_row("link", "링크 붙여넣기", true),
            ],
            more: false,
        },
    }
}
