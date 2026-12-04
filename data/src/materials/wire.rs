use serde_json::Value;

use crate::contract::{
    BotColor, BotKind, BotRef, LinkKind, Material, MaterialCounts, MaterialDetail, MaterialSection, MaterialsPage, MaterialsSectionPage, Origin,
};

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn opt_text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn number(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or_default()
}

fn opt_number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

pub fn bot_kind(v: &Value) -> BotKind {
    if v.as_str() == Some("push") {
        BotKind::Push
    } else {
        BotKind::Company
    }
}

pub fn bot_ref(v: &Value) -> Option<BotRef> {
    v.as_object()?;
    Some(BotRef {
        id: text(v, "id"),
        kind: bot_kind(&v["kind"]),
        display_name: text(v, "displayName"),
        color: v.get("color").and_then(Value::as_str).and_then(BotColor::of),
    })
}

fn origin(v: &Value) -> Origin {
    if v.as_str() == Some("UPLOAD") {
        Origin::Upload
    } else {
        Origin::Ai
    }
}

pub fn link_kind(v: Option<&str>) -> Option<LinkKind> {
    Some(match v? {
        "job" => LinkKind::Job,
        "github" => LinkKind::Github,
        "portfolio" => LinkKind::Portfolio,
        "blog" => LinkKind::Blog,
        "other" => LinkKind::Other,
        _ => return None,
    })
}

pub fn section(v: &str) -> Option<MaterialSection> {
    Some(match v {
        "doc" => MaterialSection::Doc,
        "bookmark" => MaterialSection::Bookmark,
        "link" => MaterialSection::Link,
        _ => return None,
    })
}

pub fn material(v: &Value) -> Option<Material> {
    let id = text(v, "id");
    let title = text(v, "title");
    Some(match v.get("kind")?.as_str()? {
        "file" => Material::File {
            id,
            title,
            mime_type: text(v, "mimeType"),
            size: number(v, "size"),
            page_count: opt_number(v, "pageCount"),
            origin: origin(&v["origin"]),
            created_by: bot_ref(&v["createdBy"]),
            updated_at: text(v, "updatedAt"),
        },
        "document" => Material::Document {
            id,
            title,
            doc_kind: text(v, "docKind"),
            origin: origin(&v["origin"]),
            created_by: bot_ref(&v["createdBy"]),
            updated_at: text(v, "updatedAt"),
        },
        "posting" => Material::Posting {
            id,
            title,
            company: text(v, "company"),
            deadline: opt_text(v, "deadline"),
            closed: v.get("closed").and_then(Value::as_bool).unwrap_or_default(),
            career_min: opt_number(v, "careerMin"),
            career_max: opt_number(v, "careerMax"),
            employment_type: opt_text(v, "employmentType"),
            location: opt_text(v, "location"),
            bookmarked_at: text(v, "bookmarkedAt"),
        },
        "link" => Material::Link {
            id,
            title,
            url: text(v, "url"),
            host: text(v, "host"),
            link_kind: link_kind(v.get("linkKind").and_then(Value::as_str)).unwrap_or(LinkKind::Other),
            added_at: text(v, "addedAt"),
            last_checked_at: opt_text(v, "lastCheckedAt"),
            last_check_ok: v.get("lastCheckOk").and_then(Value::as_bool),
        },
        _ => return None,
    })
}

pub fn page(v: &Value) -> MaterialsPage {
    let counts = &v["counts"];
    MaterialsPage {
        counts: MaterialCounts {
            doc: number(counts, "doc"),
            bookmark: number(counts, "bookmark"),
            link: number(counts, "link"),
        },
        sections: v["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                Some(MaterialsSectionPage {
                    section: section(s.get("section")?.as_str()?)?,
                    items: s["items"].as_array().into_iter().flatten().filter_map(material).collect(),
                    next_cursor: opt_text(s, "nextCursor"),
                })
            })
            .collect(),
    }
}

pub fn detail(v: &Value) -> Option<MaterialDetail> {
    Some(MaterialDetail {
        material: material(v)?,
        used_by: v["usedBy"].as_array().into_iter().flatten().filter_map(bot_ref).collect(),
    })
}

pub fn link_key(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Job => "job",
        LinkKind::Github => "github",
        LinkKind::Portfolio => "portfolio",
        LinkKind::Blog => "blog",
        LinkKind::Other => "other",
    }
}
