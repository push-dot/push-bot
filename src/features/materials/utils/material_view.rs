use super::links::{host_of, link_label, LinkLabel};
use crate::features::materials::constants::{
    ALWAYS_OPEN, DELETE_BODY, EMPLOYMENT_LABEL, FACT_ADDED, FACT_ADDRESS, FACT_BOOKMARK, FACT_CAREER, FACT_DEADLINE, FACT_EDITED, FACT_KIND, FACT_LOCATION,
    FACT_MADE_AT, FACT_POSTING, FACT_USED_IN, JOINER, MADE_BY_BOT, MADE_BY_HAND, NEWCOMER, POSTING_FOR, PUSH_PROFILE, SEARCH_EMPTY_BODY, SOON_DAYS,
};
use crate::shared::api::contract::{
    BotKind, BotRef, LinkKind, Material, MaterialDetail, MaterialKind, MaterialSection, MaterialsPage, MaterialsSectionPage, Origin,
};
use crate::shared::utils::names::{display_name, has_batchim};
use crate::shared::utils::number::{js_round, to_fixed};
use crate::shared::utils::time::{clock_text, month_day, Local};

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
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeleteCopy {
    pub title: String,
    pub body: String,
    pub done: String,
    pub failed: String,
}

pub fn section_label(section: MaterialSection) -> &'static str {
    match section {
        MaterialSection::Doc => "서류",
        MaterialSection::Bookmark => "북마크",
        MaterialSection::Link => "링크",
    }
}

pub fn add_label(action: AddAction) -> &'static str {
    match action {
        AddAction::Link => "링크 추가",
        AddAction::Upload => "서류 올리기",
        AddAction::Browse => "공고 둘러보기",
    }
}

fn empty_of(tab: MaterialTab) -> (&'static str, &'static str, AddAction) {
    match tab {
        MaterialTab::All => ("아직 자료가 없어요", "서류, 링크, 북마크가 여기 모여요.", AddAction::Upload),
        MaterialTab::Section(MaterialSection::Doc) => ("아직 서류가 없어요", "올린 서류는 모든 Bot이 함께 써요.", AddAction::Upload),
        MaterialTab::Section(MaterialSection::Bookmark) => ("북마크한 공고가 없어요", "공고를 북마크하면 여기 모여요.", AddAction::Browse),
        MaterialTab::Section(MaterialSection::Link) => ("저장한 링크가 없어요", "링크는 Bot이 서류를 고칠 때 참고해요.", AddAction::Link),
    }
}

fn open_label(kind: MaterialKind) -> &'static str {
    match kind {
        MaterialKind::File | MaterialKind::Document => "서류로 들어가기",
        MaterialKind::Posting => "공고로 이동",
        MaterialKind::Link => "바로가기",
    }
}

fn opens_outside(kind: MaterialKind) -> bool {
    matches!(kind, MaterialKind::Posting | MaterialKind::Link)
}

fn noun(kind: MaterialKind) -> &'static str {
    match kind {
        MaterialKind::File | MaterialKind::Document => "서류",
        MaterialKind::Posting => "북마크",
        MaterialKind::Link => "링크",
    }
}

fn section_of(kind: MaterialKind) -> MaterialSection {
    match kind {
        MaterialKind::File | MaterialKind::Document => MaterialSection::Doc,
        MaterialKind::Posting => MaterialSection::Bookmark,
        MaterialKind::Link => MaterialSection::Link,
    }
}

fn link_text(label: LinkLabel) -> &'static str {
    match label {
        LinkLabel::Linkedin => "LinkedIn",
        LinkLabel::Kind(LinkKind::Job) => "채용 페이지",
        LinkLabel::Kind(LinkKind::Github) => "GitHub",
        LinkLabel::Kind(LinkKind::Portfolio) => "포트폴리오",
        LinkLabel::Kind(LinkKind::Blog) => "블로그",
        LinkLabel::Kind(LinkKind::Other) => "기타",
    }
}

pub fn file_size(bytes: f64) -> String {
    if bytes >= 1_000_000.0 {
        format!("{}MB", to_fixed(bytes / 1_000_000.0, 1))
    } else {
        format!("{}KB", js_round(bytes / 1000.0).max(1.0))
    }
}

fn deadline_label(deadline: Option<Local>, now: &Local) -> String {
    let Some(deadline) = deadline else { return ALWAYS_OPEN.into() };
    let left = now.zone.days_between(now, &deadline);
    if (0..=SOON_DAYS).contains(&left) {
        format!("마감 {}(D-{left})", month_day(&deadline))
    } else {
        format!("마감 {}", month_day(&deadline))
    }
}

fn bot_name(bot: &BotRef) -> String {
    match bot.kind {
        BotKind::Push => bot.display_name.clone(),
        BotKind::Company => format!("{} Bot", bot.display_name),
    }
}

fn made_by_label(origin: Origin, created_by: &Option<BotRef>) -> String {
    match (origin, created_by) {
        (Origin::Upload, _) => MADE_BY_HAND.into(),
        (_, None) => MADE_BY_BOT.into(),
        (_, Some(bot)) if bot.kind == BotKind::Push => format!("{}이 만듦", bot.display_name),
        (_, Some(bot)) => format!("{} Bot이 만듦", bot.display_name),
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

fn month_day_of(iso: &str, now: &Local) -> Option<String> {
    now.zone.parse(iso).map(|d| month_day(&d))
}

fn day_text(iso: &str, now: &Local) -> String {
    month_day_of(iso, now).unwrap_or_default()
}

fn sub_of(m: &Material, now: &Local) -> String {
    match m {
        Material::File {
            updated_at,
            origin,
            created_by,
            ..
        } => format!("{}{JOINER}{}", day_text(updated_at, now), made_by_label(*origin, created_by)),
        Material::Document { updated_at, posting_title, .. } => {
            let base = format!("{PUSH_PROFILE}{JOINER}{}", day_text(updated_at, now));
            match posting_title.as_deref().filter(|t| !t.is_empty()) {
                Some(posting) if is_copy(m) => format!("{posting} {POSTING_FOR}"),
                Some(posting) => format!("{base}{JOINER}{posting} {POSTING_FOR}"),
                None => base,
            }
        }
        Material::Posting { deadline, bookmarked_at, .. } => {
            let deadline = deadline.as_deref().and_then(|d| now.zone.day_of(d));
            let bookmarked = day_text(bookmarked_at, now);
            format!("공고{JOINER}{}{JOINER}북마크 {bookmarked}", deadline_label(deadline, now))
        }
        Material::Link { host, link_kind, added_at, .. } => format!(
            "링크{JOINER}{}{JOINER}{} 추가",
            link_text(link_label(host, *link_kind)),
            day_text(added_at, now)
        ),
    }
}

pub fn search_empty_title(q: &str) -> String {
    let word = q.trim();
    format!("‘{word}’{} 맞는 자료가 없어요", if has_batchim(word) { "과" } else { "와" })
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

fn material_row(m: &Material, row_type: RowType, now: &Local) -> MaterialRow {
    let copy = delete_copy(m.kind(), &detail_title(m));
    MaterialRow {
        key: format!("{}:{}", kind_key(m.kind()), m.id()),
        row_type,
        section: section_of(m.kind()),
        count: 0.0,
        kind: m.kind(),
        id: m.id().into(),
        title: material_title(m),
        sub: sub_of(m, now),
        ask_title: copy.title,
        done: copy.done,
    }
}

pub fn materials_view(page: &MaterialsPage, tab: MaterialTab, q: &str, now: &Local) -> MaterialsView {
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
                title: section_label(s.section).into(),
                sub: String::new(),
                ask_title: String::new(),
                done: String::new(),
            };
            let items = grouped(&s.items).into_iter().map(|(m, row_type)| material_row(m, row_type, now));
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
            title: search_empty_title(q),
            body: SEARCH_EMPTY_BODY.into(),
            ..base
        };
    }
    let (title, body, action) = empty_of(tab);
    MaterialsView {
        state: ListState::Empty,
        title: title.into(),
        body: body.into(),
        action,
        action_label: add_label(action).into(),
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

fn career_of(min: Option<f64>, max: Option<f64>) -> Option<String> {
    let truthy = |n: Option<f64>| n.filter(|n| *n != 0.0 && !n.is_nan());
    match (min, max) {
        (None, None) => None,
        _ if truthy(min).is_none() && truthy(max).is_none() => Some(NEWCOMER.into()),
        (_, Some(max)) if truthy(Some(max)).is_some() => Some(format!("{}–{max}년", min.unwrap_or(0.0))),
        (min, _) => Some(format!("{}년 이상", min.unwrap_or_default())),
    }
}

fn facts_of(rows: Vec<(&str, Option<String>)>) -> Vec<Fact> {
    rows.into_iter()
        .filter_map(|(label, value)| value.filter(|v| !v.is_empty()).map(|value| Fact { label: label.into(), value }))
        .collect()
}

fn edited(iso: &str, now: &Local) -> Option<String> {
    now.zone.parse(iso).map(|d| format!("{} {}", month_day(&d), clock_text(&d)))
}

fn deadline_fact(deadline: &Option<String>, closed: bool, now: &Local) -> String {
    let Some(deadline) = deadline.as_deref().and_then(|d| now.zone.day_of(d)) else {
        return ALWAYS_OPEN.into();
    };
    let left = now.zone.days_between(now, &deadline);
    if closed || left < 0 {
        format!("{} (마감)", month_day(&deadline))
    } else {
        format!("{} (D-{left})", month_day(&deadline))
    }
}

fn used_by_text(used_by: &[BotRef]) -> String {
    used_by.iter().map(bot_name).collect::<Vec<_>>().join(", ")
}

fn made_by_fact(origin: Origin, created_by: &Option<BotRef>) -> Option<String> {
    match origin {
        Origin::Upload => Some(MADE_BY_HAND.into()),
        Origin::Ai => created_by.as_ref().map(bot_name),
    }
}

fn joined(parts: &[Option<String>]) -> String {
    parts.iter().flatten().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(JOINER)
}

pub fn detail_facts(d: &MaterialDetail, now: &Local) -> Vec<Fact> {
    let used = || Some(used_by_text(&d.used_by));
    let copy = is_copy(&d.material);
    match &d.material {
        Material::File {
            page_count,
            size,
            origin,
            created_by,
            updated_at,
            ..
        } => facts_of(vec![
            (FACT_KIND, Some(joined(&[page_count.map(|n| format!("{n}쪽")), Some(file_size(*size))]))),
            (FACT_MADE_AT, made_by_fact(*origin, created_by)),
            (FACT_EDITED, edited(updated_at, now)),
            (FACT_USED_IN, used()),
        ]),
        Material::Document {
            origin,
            created_by,
            updated_at,
            posting_title,
            ..
        } => {
            let posting = if copy { posting_title.clone().unwrap_or_default() } else { String::new() };
            facts_of(vec![
                (FACT_KIND, Some(PUSH_PROFILE.into())),
                (FACT_POSTING, Some(posting)),
                (FACT_MADE_AT, made_by_fact(*origin, created_by)),
                (FACT_EDITED, edited(updated_at, now)),
                (FACT_USED_IN, used()),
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
            let employment = employment_type
                .as_deref()
                .filter(|t| !t.is_empty())
                .and_then(|t| EMPLOYMENT_LABEL.iter().find(|(k, _)| *k == t).map(|(_, v)| v.to_string()));
            facts_of(vec![
                (FACT_DEADLINE, Some(deadline_fact(deadline, *closed, now))),
                (FACT_CAREER, Some(joined(&[career_of(*career_min, *career_max), employment]))),
                (FACT_LOCATION, location.clone()),
                (FACT_BOOKMARK, month_day_of(bookmarked_at, now)),
            ])
        }
        Material::Link {
            url,
            host,
            link_kind,
            added_at,
            ..
        } => facts_of(vec![
            (FACT_ADDRESS, Some(host_of(url))),
            (FACT_KIND, Some(link_text(link_label(host, *link_kind)).into())),
            (FACT_ADDED, month_day_of(added_at, now)),
        ]),
    }
}

pub fn detail_title(m: &Material) -> String {
    match m {
        Material::Link { title, .. } => title.clone(),
        _ => material_title(m),
    }
}

pub fn detail_view(d: Option<&MaterialDetail>, kind: MaterialKind, id: &str, now: &Local, open_url: &str, open_app_url: &str) -> MaterialDetailView {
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
        open_label: open_label(m.kind()).into(),
        open_url: if outside { open_url.into() } else { String::new() },
        open_app_url: if outside { open_app_url.into() } else { String::new() },
        facts: detail_facts(d, now),
        is_copy: is_copy(m),
    }
}

pub fn delete_copy(kind: MaterialKind, title: &str) -> DeleteCopy {
    let noun = noun(kind);
    DeleteCopy {
        title: format!("‘{title}’{} 삭제할까요?", if has_batchim(title) { "을" } else { "를" }),
        body: DELETE_BODY.into(),
        done: format!("{noun}를 삭제했어요"),
        failed: format!("{noun}를 삭제하지 못했어요"),
    }
}
