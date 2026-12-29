use super::doc_view::kind_label;
use super::links::{host_of, link_label, LinkLabel};
use crate::features::materials::constants::{JOINER, SOON_DAYS};
use crate::shared::api::contract::{
    BotKind, BotRef, LinkKind, Material, MaterialDetail, MaterialKind, MaterialSection, MaterialsPage, MaterialsSectionPage, Origin,
};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::names::{display_name, has_batchim};
use crate::shared::utils::number::{js_round, to_fixed};
use crate::shared::utils::text::keep_hangul_words;
use crate::shared::utils::time::{clock_text_in, month_day_in, Local};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialTab {
    All,
    Section(MaterialSection),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddAction {
    Link,
    Upload,
    Browse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowType {
    Section,
    Material,
    Copy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListState {
    List,
    Empty,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialRow {
    pub key: String,
    pub row_type: RowType,
    pub section: MaterialSection,
    pub count: f64,
    pub kind: MaterialKind,
    pub id: String,
    pub title: String,
    pub sub: String,
    pub ask_title: String,
    pub done: String,
    pub notice: String,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialsView {
    pub state: ListState,
    pub title: String,
    pub body: String,
    pub action: AddAction,
    pub action_label: String,
    pub tab: MaterialTab,
    pub q: String,
    pub app_url: String,
    pub web_url: String,
    pub has_more: bool,
    pub rows: Vec<MaterialRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialDetailView {
    pub found: bool,
    pub kind: MaterialKind,
    pub id: String,
    pub title: String,
    pub share_name: String,
    pub open_label: String,
    pub open_url: String,
    pub open_app_url: String,
    pub facts: Vec<Fact>,
    pub is_copy: bool,
    pub notice: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeleteCopy {
    pub title: String,
    pub body: String,
    pub done: String,
    pub failed: String,
}

pub fn section_label(language: &str, section: MaterialSection) -> String {
    match section {
        MaterialSection::Doc => catalog_text(language, "materials.section.doc", &[]),
        MaterialSection::Bookmark => catalog_text(language, "materials.section.bookmark", &[]),
        MaterialSection::Link => catalog_text(language, "materials.section.link", &[]),
    }
}

pub fn add_label(language: &str, action: AddAction) -> String {
    match action {
        AddAction::Link => catalog_text(language, "materials.addLink", &[]),
        AddAction::Upload => catalog_text(language, "materials.uploadDoc", &[]),
        AddAction::Browse => catalog_text(language, "materials.add.browse", &[]),
    }
}

fn empty_of(language: &str, tab: MaterialTab) -> (String, String, AddAction) {
    match tab {
        MaterialTab::All => (
            catalog_text(language, "materials.empty.all.title", &[]),
            catalog_text(language, "materials.empty.all.body", &[]),
            AddAction::Upload,
        ),
        MaterialTab::Section(MaterialSection::Doc) => (
            catalog_text(language, "materials.empty.doc.title", &[]),
            catalog_text(language, "materials.empty.doc.body", &[]),
            AddAction::Upload,
        ),
        MaterialTab::Section(MaterialSection::Bookmark) => (
            catalog_text(language, "materials.empty.bookmark.title", &[]),
            catalog_text(language, "materials.empty.bookmark.body", &[]),
            AddAction::Browse,
        ),
        MaterialTab::Section(MaterialSection::Link) => (
            catalog_text(language, "materials.empty.link.title", &[]),
            catalog_text(language, "materials.empty.link.body", &[]),
            AddAction::Link,
        ),
    }
}

fn open_label(language: &str, kind: MaterialKind) -> String {
    match kind {
        MaterialKind::File | MaterialKind::Document => catalog_text(language, "materials.open.doc", &[]),
        MaterialKind::Posting => catalog_text(language, "materials.open.posting", &[]),
        MaterialKind::Link => catalog_text(language, "materials.open.link", &[]),
    }
}

fn opens_outside(kind: MaterialKind) -> bool {
    matches!(kind, MaterialKind::Posting | MaterialKind::Link)
}

fn noun(language: &str, kind: MaterialKind) -> String {
    match kind {
        MaterialKind::File | MaterialKind::Document => catalog_text(language, "materials.noun.doc", &[]),
        MaterialKind::Posting => catalog_text(language, "materials.noun.bookmark", &[]),
        MaterialKind::Link => catalog_text(language, "materials.noun.link", &[]),
    }
}

fn section_of(kind: MaterialKind) -> MaterialSection {
    match kind {
        MaterialKind::File | MaterialKind::Document => MaterialSection::Doc,
        MaterialKind::Posting => MaterialSection::Bookmark,
        MaterialKind::Link => MaterialSection::Link,
    }
}

fn link_text(language: &str, label: LinkLabel) -> String {
    match label {
        LinkLabel::Linkedin => "LinkedIn".into(),
        LinkLabel::Kind(LinkKind::Job) => catalog_text(language, "materials.link.kind.job", &[]),
        LinkLabel::Kind(LinkKind::Github) => "GitHub".into(),
        LinkLabel::Kind(LinkKind::Portfolio) => catalog_text(language, "materials.link.kind.portfolio", &[]),
        LinkLabel::Kind(LinkKind::Blog) => catalog_text(language, "materials.link.kind.blog", &[]),
        LinkLabel::Kind(LinkKind::Other) => catalog_text(language, "materials.link.kind.other", &[]),
    }
}

pub fn file_size(bytes: f64) -> String {
    if bytes >= 1_000_000.0 {
        format!("{}MB", to_fixed(bytes / 1_000_000.0, 1))
    } else {
        format!("{}KB", js_round(bytes / 1000.0).max(1.0))
    }
}

fn file_type_label(language: &str, mime_type: &str) -> Option<String> {
    match mime_type {
        "text/plain" => Some(catalog_text(language, "materials.fileType.text", &[])),
        _ => None,
    }
}

fn deadline_label(language: &str, deadline: Option<Local>, now: &Local) -> String {
    let Some(deadline) = deadline else {
        return catalog_text(language, "bot.posting.always", &[]);
    };
    let left = now.zone.days_between(now, &deadline);
    let date = month_day_in(language, &deadline);
    if (0..=SOON_DAYS).contains(&left) {
        let left_text = left.to_string();
        match left {
            1 => catalog_text(language, "materials.deadline.soonOne", &[("date", &date), ("left", &left_text)]),
            0 => catalog_text(language, "materials.deadline.soonToday", &[("date", &date)]),
            _ => catalog_text(language, "materials.deadline.soon", &[("date", &date), ("left", &left_text)]),
        }
    } else {
        catalog_text(language, "materials.deadline.date", &[("date", &date)])
    }
}

fn bot_name(bot: &BotRef) -> String {
    match bot.kind {
        BotKind::Push => bot.display_name.clone(),
        BotKind::Company => format!("{} Bot", bot.display_name),
    }
}

fn made_by_label(language: &str, origin: Origin, created_by: &Option<BotRef>) -> String {
    match (origin, created_by) {
        (Origin::Upload, _) => catalog_text(language, "materials.origin.upload", &[]),
        (_, None) => catalog_text(language, "materials.origin.bot", &[]),
        (_, Some(bot)) if bot.kind == BotKind::Push => catalog_text(language, "materials.origin.push", &[("name", &bot.display_name)]),
        (_, Some(bot)) => catalog_text(language, "materials.origin.company", &[("name", &bot.display_name)]),
    }
}

pub fn material_title(m: &Material) -> String {
    match m {
        Material::Posting { company, title, .. } => format!("{company}{JOINER}{title}"),
        Material::Link { url, .. } => host_of(url),
        Material::File { title, .. } => display_name(title).to_string(),
        Material::Document { title, .. } => title.clone(),
    }
}

fn month_day_of(language: &str, iso: &str, now: &Local) -> Option<String> {
    now.zone.parse(iso).map(|d| month_day_in(language, &d))
}

fn day_text(language: &str, iso: &str, now: &Local) -> String {
    month_day_of(language, iso, now).unwrap_or_default()
}

fn document_name(language: &str, doc_kind: &str) -> String {
    kind_label(language, doc_kind).unwrap_or_else(|| catalog_text(language, "materials.pushProfile", &[]))
}

fn sub_of(language: &str, m: &Material, now: &Local) -> String {
    match m {
        Material::File {
            updated_at,
            origin,
            created_by,
            ..
        } => format!(
            "{}{JOINER}{}",
            day_text(language, updated_at, now),
            made_by_label(language, *origin, created_by)
        ),
        Material::Document {
            doc_kind,
            updated_at,
            posting_title,
            ..
        } => {
            let base = format!("{}{JOINER}{}", document_name(language, doc_kind), day_text(language, updated_at, now));
            match posting_title.as_deref().filter(|t| !t.is_empty()) {
                Some(posting) if is_copy(m) => catalog_text(language, "materials.postingFor", &[("posting", posting)]),
                Some(posting) => format!("{base}{JOINER}{}", catalog_text(language, "materials.postingFor", &[("posting", posting)])),
                None => base,
            }
        }
        Material::Posting { deadline, bookmarked_at, .. } => {
            let deadline = deadline.as_deref().and_then(|d| now.zone.day_of(d));
            let bookmarked = day_text(language, bookmarked_at, now);
            format!(
                "{}{JOINER}{}{JOINER}{}",
                catalog_text(language, "materials.kind.posting", &[]),
                deadline_label(language, deadline, now),
                catalog_text(language, "materials.sub.bookmarked", &[("date", &bookmarked)])
            )
        }
        Material::Link { host, link_kind, added_at, .. } => format!(
            "{}{JOINER}{}{JOINER}{}",
            catalog_text(language, "materials.kind.link", &[]),
            link_text(language, link_label(host, *link_kind)),
            catalog_text(language, "materials.sub.added", &[("date", &day_text(language, added_at, now))])
        ),
    }
}

pub fn search_empty_title(language: &str, q: &str) -> String {
    let word = q.trim();
    if has_batchim(word) {
        catalog_text(language, "materials.search.empty.batchim", &[("word", word)])
    } else {
        catalog_text(language, "materials.search.empty.noBatchim", &[("word", word)])
    }
}

pub fn merge_pages(pages: &[MaterialsPage]) -> Option<MaterialsPage> {
    let first = pages.first()?;
    let last = pages.last().unwrap_or(first);
    Some(MaterialsPage {
        counts: first.counts,
        sections: first
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| MaterialsSectionPage {
                section: s.section,
                items: pages
                    .iter()
                    .flat_map(|p| p.sections.get(i).map(|s| s.items.clone()).unwrap_or_default())
                    .collect(),
                next_cursor: last.sections.get(i).and_then(|s| s.next_cursor.clone()),
            })
            .collect(),
    })
}

fn base_document_id(m: &Material) -> Option<&str> {
    match m {
        Material::Document {
            base_document_id: Some(id), ..
        } if !id.is_empty() => Some(id),
        _ => None,
    }
}

fn is_copy(m: &Material) -> bool {
    base_document_id(m).is_some()
}

fn is_base_document(m: &Material) -> bool {
    matches!(m, Material::Document { .. }) && !is_copy(m)
}

fn grouped(items: &[Material]) -> Vec<(&Material, RowType)> {
    let bases: Vec<&str> = items.iter().filter(|m| is_base_document(m)).map(Material::id).collect();
    let mut rows = Vec::new();
    for m in items {
        if let Some(base) = base_document_id(m) {
            if bases.contains(&base) {
                continue;
            }
        }
        rows.push((m, RowType::Material));
        if is_base_document(m) {
            rows.extend(items.iter().filter(|c| base_document_id(c) == Some(m.id())).map(|c| (c, RowType::Copy)));
        }
    }
    rows
}

pub fn removed_original_notice(language: &str, reason: Option<&str>, mime_type: &str, name: &str) -> String {
    let Some(reason) = reason.filter(|reason| !reason.is_empty()) else {
        return String::new();
    };
    let saved_as_text = if mime_type.is_empty() {
        name.ends_with(".txt")
    } else {
        mime_type == "text/plain"
    };
    let key = if saved_as_text && reason != "HOLDS_FILES" {
        "files.scan.masked"
    } else {
        "upload.originalRemoved"
    };
    keep_hangul_words(&crate::shared::utils::sensitive::kinds_text(language, key, &[reason]))
}

fn original_removed_notice(language: &str, m: &Material) -> String {
    match m {
        Material::File {
            title,
            mime_type,
            original_removed_reason,
            ..
        } => removed_original_notice(language, original_removed_reason.as_deref(), mime_type, title),
        _ => String::new(),
    }
}

fn material_row(language: &str, m: &Material, row_type: RowType, now: &Local) -> MaterialRow {
    let copy = delete_copy(language, m.kind(), &detail_title(m));
    MaterialRow {
        key: format!("{}:{}", kind_key(m.kind()), m.id()),
        row_type,
        section: section_of(m.kind()),
        count: 0.0,
        kind: m.kind(),
        id: m.id().into(),
        title: material_title(m),
        sub: sub_of(language, m, now),
        ask_title: copy.title,
        done: copy.done,
        notice: original_removed_notice(language, m),
        more: false,
    }
}

pub fn materials_view(language: &str, page: &MaterialsPage, tab: MaterialTab, q: &str, now: &Local) -> MaterialsView {
    let base = MaterialsView {
        state: ListState::List,
        title: String::new(),
        body: String::new(),
        action: AddAction::Link,
        action_label: String::new(),
        tab,
        q: q.to_string(),
        app_url: String::new(),
        web_url: String::new(),
        has_more: false,
        rows: vec![],
    };
    let rows: Vec<MaterialRow> = page
        .sections
        .iter()
        .filter(|s| !s.items.is_empty())
        .flat_map(|s| {
            let head = MaterialRow {
                key: section_key(s.section).into(),
                row_type: RowType::Section,
                section: s.section,
                count: page.counts.of(s.section),
                kind: MaterialKind::File,
                id: String::new(),
                title: section_label(language, s.section),
                sub: String::new(),
                ask_title: String::new(),
                done: String::new(),
                notice: String::new(),
                more: tab == MaterialTab::All && page.counts.of(s.section) > s.items.len() as f64,
            };
            let items = grouped(&s.items).into_iter().map(|(m, row_type)| material_row(language, m, row_type, now));
            std::iter::once(head).chain(items).collect::<Vec<_>>()
        })
        .collect();
    if !rows.is_empty() {
        let has_more = tab != MaterialTab::All && page.sections.iter().any(|s| s.next_cursor.is_some());
        return MaterialsView { has_more, rows, ..base };
    }
    if !q.trim().is_empty() {
        return MaterialsView {
            state: ListState::Empty,
            title: search_empty_title(language, q),
            body: catalog_text(language, "materials.search.emptyBody", &[]),
            ..base
        };
    }
    let (title, body, action) = empty_of(language, tab);
    MaterialsView {
        state: ListState::Empty,
        title,
        body,
        action,
        action_label: add_label(language, action),
        ..base
    }
}

pub fn section_key(section: MaterialSection) -> &'static str {
    match section {
        MaterialSection::Doc => "doc",
        MaterialSection::Bookmark => "bookmark",
        MaterialSection::Link => "link",
    }
}

pub fn kind_key(kind: MaterialKind) -> &'static str {
    match kind {
        MaterialKind::File => "file",
        MaterialKind::Document => "document",
        MaterialKind::Posting => "posting",
        MaterialKind::Link => "link",
    }
}

fn career_of(language: &str, min: Option<f64>, max: Option<f64>) -> Option<String> {
    let truthy = |n: Option<f64>| n.filter(|n| *n != 0.0 && !n.is_nan());
    match (min, max) {
        (None, None) => None,
        _ if truthy(min).is_none() && truthy(max).is_none() => Some(catalog_text(language, "materials.career.newcomer", &[])),
        (_, Some(max)) if truthy(Some(max)).is_some() => {
            let min = min.unwrap_or(0.0).to_string();
            let max = max.to_string();
            Some(catalog_text(language, "materials.career.range", &[("min", &min), ("max", &max)]))
        }
        (min, _) => {
            let min = min.unwrap_or_default().to_string();
            Some(catalog_text(language, "materials.career.minOnly", &[("min", &min)]))
        }
    }
}

fn facts_of(rows: Vec<(String, Option<String>)>) -> Vec<Fact> {
    rows.into_iter()
        .filter_map(|(label, value)| value.filter(|v| !v.is_empty()).map(|value| Fact { label, value }))
        .collect()
}

fn edited(language: &str, iso: &str, now: &Local) -> Option<String> {
    now.zone
        .parse(iso)
        .map(|d| format!("{} {}", month_day_in(language, &d), clock_text_in(language, &d)))
}

fn deadline_fact(language: &str, deadline: &Option<String>, closed: bool, now: &Local) -> String {
    let Some(deadline) = deadline.as_deref().and_then(|d| now.zone.day_of(d)) else {
        return catalog_text(language, "bot.posting.always", &[]);
    };
    let left = now.zone.days_between(now, &deadline);
    let date = month_day_in(language, &deadline);
    if closed || left < 0 {
        catalog_text(language, "materials.deadline.closedFact", &[("date", &date)])
    } else {
        let left_text = left.to_string();
        match left {
            1 => catalog_text(language, "materials.deadline.factOne", &[("date", &date), ("left", &left_text)]),
            0 => catalog_text(language, "materials.deadline.factToday", &[("date", &date)]),
            _ => catalog_text(language, "materials.deadline.fact", &[("date", &date), ("left", &left_text)]),
        }
    }
}

fn used_by_text(used_by: &[BotRef]) -> String {
    used_by.iter().map(bot_name).collect::<Vec<_>>().join(", ")
}

fn made_by_fact(language: &str, origin: Origin, created_by: &Option<BotRef>) -> Option<String> {
    match origin {
        Origin::Upload => Some(catalog_text(language, "materials.origin.upload", &[])),
        Origin::Ai => created_by.as_ref().map(bot_name),
    }
}

fn joined(parts: &[Option<String>]) -> String {
    parts.iter().flatten().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(JOINER)
}

fn employment_label(language: &str, kind: &str) -> Option<String> {
    Some(match kind {
        "full_time" => catalog_text(language, "materials.employment.fullTime", &[]),
        "contract" => catalog_text(language, "materials.employment.contract", &[]),
        "intern" => catalog_text(language, "materials.employment.intern", &[]),
        "freelance" => catalog_text(language, "materials.employment.freelance", &[]),
        "dispatch" => catalog_text(language, "materials.employment.dispatch", &[]),
        _ => return None,
    })
}

pub fn detail_facts(language: &str, d: &MaterialDetail, now: &Local) -> Vec<Fact> {
    let used = || Some(used_by_text(&d.used_by));
    let copy = is_copy(&d.material);
    match &d.material {
        Material::File {
            page_count,
            mime_type,
            size,
            origin,
            created_by,
            updated_at,
            ..
        } => facts_of(vec![
            (
                catalog_text(language, "materials.fact.kind", &[]),
                Some(joined(&[
                    file_type_label(language, mime_type),
                    page_count.map(|n| {
                        let n = n.to_string();
                        catalog_text(language, "materials.pageCount", &[("n", &n)])
                    }),
                    Some(file_size(*size)),
                ])),
            ),
            (
                catalog_text(language, "materials.fact.madeAt", &[]),
                made_by_fact(language, *origin, created_by),
            ),
            (catalog_text(language, "materials.fact.edited", &[]), edited(language, updated_at, now)),
            (catalog_text(language, "materials.fact.usedIn", &[]), used()),
        ]),
        Material::Document {
            doc_kind,
            origin,
            created_by,
            updated_at,
            posting_title,
            ..
        } => {
            let posting = if copy { posting_title.clone().unwrap_or_default() } else { String::new() };
            facts_of(vec![
                (catalog_text(language, "materials.fact.kind", &[]), Some(document_name(language, doc_kind))),
                (catalog_text(language, "materials.fact.posting", &[]), Some(posting)),
                (
                    catalog_text(language, "materials.fact.madeAt", &[]),
                    made_by_fact(language, *origin, created_by),
                ),
                (catalog_text(language, "materials.fact.edited", &[]), edited(language, updated_at, now)),
                (catalog_text(language, "materials.fact.usedIn", &[]), used()),
            ])
        }
        Material::Posting {
            deadline,
            closed,
            career_min,
            career_max,
            employment_type,
            location,
            bookmarked_at,
            ..
        } => {
            let employment = employment_type.as_deref().filter(|t| !t.is_empty()).and_then(|t| employment_label(language, t));
            facts_of(vec![
                (
                    catalog_text(language, "materials.fact.deadline", &[]),
                    Some(deadline_fact(language, deadline, *closed, now)),
                ),
                (
                    catalog_text(language, "materials.fact.career", &[]),
                    Some(joined(&[career_of(language, *career_min, *career_max), employment])),
                ),
                (catalog_text(language, "materials.fact.location", &[]), location.clone()),
                (
                    catalog_text(language, "materials.fact.bookmark", &[]),
                    month_day_of(language, bookmarked_at, now),
                ),
            ])
        }
        Material::Link {
            url,
            host,
            link_kind,
            added_at,
            ..
        } => facts_of(vec![
            (catalog_text(language, "materials.fact.address", &[]), Some(host_of(url))),
            (
                catalog_text(language, "materials.fact.kind", &[]),
                Some(link_text(language, link_label(host, *link_kind))),
            ),
            (catalog_text(language, "materials.fact.added", &[]), month_day_of(language, added_at, now)),
        ]),
    }
}

pub fn detail_title(m: &Material) -> String {
    match m {
        Material::Link { title, .. } => title.clone(),
        _ => material_title(m),
    }
}

pub fn detail_view(
    language: &str,
    d: Option<&MaterialDetail>,
    kind: MaterialKind,
    id: &str,
    now: &Local,
    open_url: &str,
    open_app_url: &str,
) -> MaterialDetailView {
    let Some(d) = d else {
        return MaterialDetailView {
            found: false,
            kind,
            id: id.into(),
            title: String::new(),
            share_name: String::new(),
            open_label: String::new(),
            open_url: String::new(),
            open_app_url: String::new(),
            facts: vec![],
            is_copy: false,
            notice: String::new(),
        };
    };
    let m = &d.material;
    let outside = opens_outside(m.kind());
    MaterialDetailView {
        found: true,
        kind: m.kind(),
        id: m.id().into(),
        title: detail_title(m),
        share_name: match m {
            Material::File { title, .. } => title.clone(),
            _ => detail_title(m),
        },
        open_label: open_label(language, m.kind()),
        open_url: if outside { open_url.into() } else { String::new() },
        open_app_url: if outside { open_app_url.into() } else { String::new() },
        facts: detail_facts(language, d, now),
        is_copy: is_copy(m),
        notice: original_removed_notice(language, m),
    }
}

pub fn delete_copy(language: &str, kind: MaterialKind, title: &str) -> DeleteCopy {
    let noun = noun(language, kind);
    let title_text = if has_batchim(title) {
        catalog_text(language, "materials.delete.title.batchim", &[("title", title)])
    } else {
        catalog_text(language, "materials.delete.title.noBatchim", &[("title", title)])
    };
    DeleteCopy {
        title: title_text,
        body: catalog_text(language, "materials.deleteBody", &[]),
        done: catalog_text(language, "materials.delete.done", &[("noun", &noun)]),
        failed: catalog_text(language, "materials.delete.failed", &[("noun", &noun)]),
    }
}
