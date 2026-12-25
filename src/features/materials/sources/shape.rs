use crate::features::materials::{kind_key, section_key, AddAction, ListState, MaterialDetailView, MaterialRow, MaterialTab, MaterialsView, RowType};
use crate::shapes;
use crate::shared::api::contract::MaterialKind;
use crate::shared::utils::number::with_commas;

pub fn tab_of(tab: &str) -> Option<MaterialTab> {
    match tab {
        "all" => Some(MaterialTab::All),
        other => crate::features::materials::section(other).map(MaterialTab::Section),
    }
}

pub fn kind_of(kind: &str) -> Option<MaterialKind> {
    Some(match kind {
        "file" => MaterialKind::File,
        "document" => MaterialKind::Document,
        "posting" => MaterialKind::Posting,
        "link" => MaterialKind::Link,
        _ => return None,
    })
}

fn tab_key(tab: MaterialTab) -> &'static str {
    match tab {
        MaterialTab::All => "all",
        MaterialTab::Section(s) => section_key(s),
    }
}

fn action_key(action: AddAction) -> &'static str {
    match action {
        AddAction::Link => "link",
        AddAction::Upload => "upload",
        AddAction::Browse => "browse",
    }
}

fn row(r: &MaterialRow) -> shapes::MaterialRow {
    shapes::MaterialRow {
        more: r.more,
        key: r.key.clone(),
        r#type: match r.row_type {
            RowType::Section => "section",
            RowType::Material => "material",
            RowType::Copy => "copy",
        }
        .into(),
        section: section_key(r.section).into(),
        count: r.count,
        count_text: with_commas(r.count as i64),
        kind: kind_key(r.kind).into(),
        id: r.id.clone(),
        title: r.title.clone(),
        sub: r.sub.clone(),
        ask_title: r.ask_title.clone(),
        done: r.done.clone(),
        notice: r.notice.clone(),
    }
}

pub fn view(v: &MaterialsView) -> shapes::MaterialsView {
    shapes::MaterialsView {
        state: match v.state {
            ListState::List => "list",
            ListState::Empty => "empty",
        }
        .into(),
        title: v.title.clone(),
        body: v.body.clone(),
        action: action_key(v.action).into(),
        action_label: v.action_label.clone(),
        tab: tab_key(v.tab).into(),
        q: v.q.clone(),
        app_url: v.app_url.clone(),
        web_url: v.web_url.clone(),
        has_more: v.has_more,
        updated_at: String::new(),
        rows: v.rows.iter().map(row).collect(),
    }
}

pub fn detail(v: &MaterialDetailView) -> shapes::MaterialDetailView {
    shapes::MaterialDetailView {
        found: v.found,
        kind: kind_key(v.kind).into(),
        id: v.id.clone(),
        title: v.title.clone(),
        share_name: v.share_name.clone(),
        open_label: v.open_label.clone(),
        open_url: v.open_url.clone(),
        open_app_url: v.open_app_url.clone(),
        facts: v
            .facts
            .iter()
            .map(|f| shapes::Fact {
                label: f.label.clone(),
                value: f.value.clone(),
            })
            .collect(),
        is_copy: v.is_copy,
        notice: v.notice.clone(),
    }
}
