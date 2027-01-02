use crate::shared::utils::sensitive::removed_reason;
use serde_json::Value;

use crate::app::flow::Got;
use crate::app::steps::Fetched;
use crate::shared::infra::http::envelope;

use crate::shared::api::contract::{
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
            original_removed_reason: removed_reason(v),
        },
        "document" => Material::Document {
            id,
            title,
            doc_kind: text(v, "docKind"),
            origin: origin(&v["origin"]),
            created_by: bot_ref(&v["createdBy"]),
            updated_at: text(v, "updatedAt"),
            base_document_id: opt_text(v, "baseDocumentId"),
            posting_title: opt_text(v, "postingTitle"),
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

pub fn page(v: &Value) -> Option<MaterialsPage> {
    page_counted(v).0
}

pub fn page_counted(v: &Value) -> (Option<MaterialsPage>, usize) {
    if v.is_null() {
        return (
            Some(MaterialsPage {
                counts: MaterialCounts {
                    doc: 0.0,
                    bookmark: 0.0,
                    link: 0.0,
                },
                sections: vec![],
            }),
            0,
        );
    }
    let Some(sections) = v.get("sections").and_then(Value::as_array) else {
        return (None, 0);
    };
    let counts = v.get("counts").filter(|c| c.is_object());
    if counts.is_none() && sections.iter().any(|s| s["items"].as_array().is_some_and(|i| !i.is_empty())) {
        return (None, 0);
    }
    let counts = counts.unwrap_or(&Value::Null);
    let mut read = vec![];
    let mut dropped = 0;
    for s in sections {
        let Some(items) = s.get("items").and_then(Value::as_array) else {
            return (None, 0);
        };
        if let Some(section) = s.get("section").and_then(Value::as_str).and_then(section) {
            let mut kept = Vec::new();
            for item in items {
                match material(item) {
                    Some(value) => kept.push(value),
                    None => dropped += 1,
                }
            }
            read.push(MaterialsSectionPage {
                section,
                items: kept,
                next_cursor: opt_text(s, "nextCursor"),
            });
        } else {
            dropped += items.len();
        }
    }
    (
        Some(MaterialsPage {
            counts: MaterialCounts {
                doc: number(counts, "doc"),
                bookmark: number(counts, "bookmark"),
                link: number(counts, "link"),
            },
            sections: read,
        }),
        dropped,
    )
}

pub fn detail(v: &Value) -> Option<MaterialDetail> {
    Some(MaterialDetail {
        material: material(v)?,
        used_by: v["usedBy"].as_array().into_iter().flatten().filter_map(bot_ref).collect(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CareerEvidenceProvenance {
    pub code_session_id: Option<String>,
    pub pr_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CareerEvidence {
    pub id: String,
    pub revision: i64,
    pub kind: String,
    pub title: String,
    pub source_text: String,
    pub source_url: Option<String>,
    pub skills: Vec<String>,
    pub verification_status: String,
    pub provenance: CareerEvidenceProvenance,
    pub supersedes_id: Option<String>,
    pub archived: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub fn career_evidence(v: &Value) -> Option<CareerEvidence> {
    let provenance = v.get("provenance").filter(|p| p.is_object());
    Some(CareerEvidence {
        id: text(v, "id"),
        revision: v.get("revision").and_then(Value::as_i64).unwrap_or_default(),
        kind: text(v, "kind"),
        title: text(v, "title"),
        source_text: text(v, "sourceText"),
        source_url: opt_text(v, "sourceUrl"),
        skills: v
            .get("skills")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_string))
            .collect(),
        verification_status: text(v, "verificationStatus"),
        provenance: CareerEvidenceProvenance {
            code_session_id: provenance.and_then(|p| opt_text(p, "codeSessionId")),
            pr_url: provenance.and_then(|p| opt_text(p, "prUrl")),
        },
        supersedes_id: opt_text(v, "supersedesId"),
        archived: v.get("archived").and_then(Value::as_bool).unwrap_or_default(),
        created_at: text(v, "createdAt"),
        updated_at: text(v, "updatedAt"),
    })
}

pub fn career_evidence_list(v: &Value) -> Vec<CareerEvidence> {
    v.as_array().into_iter().flatten().filter_map(career_evidence).collect()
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

pub fn first_of(fetched: Fetched) -> Fetched {
    fetched.map(|body| body.and_then(|b| b.get("data").and_then(|d| d.get(0)).cloned()))
}

pub fn first_version_of(got: Got) -> Fetched {
    match got {
        Got::Api(result) => first_of(result.and_then(|r| envelope(&r)).map(Some)),
        _ => Ok(None),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionRow {
    pub id: String,
    pub number: f64,
    pub note: String,
    pub created_at: String,
    pub latest: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionList {
    pub state: String,
    pub rows: Vec<VersionRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionDiff {
    pub from_number: f64,
    pub to_number: f64,
    pub added: f64,
    pub removed: f64,
    pub lines: Vec<crate::features::materials::VersionDiffLine>,
}

pub fn version_list(language: &str, v: &Value, zone: crate::shared::utils::time::Zone) -> VersionList {
    let mut rows: Vec<VersionRow> = v
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| VersionRow {
            id: text(item, "id"),
            number: number(item, "number"),
            note: text(item, "changeNote"),
            created_at: zone
                .parse(&text(item, "createdAt"))
                .map(|at| {
                    format!(
                        "{} {}",
                        crate::shared::utils::time::month_day_in(language, &at),
                        crate::shared::utils::time::clock_text_in(language, &at)
                    )
                })
                .unwrap_or_default(),
            latest: false,
        })
        .collect();
    rows.sort_by(|a, b| b.number.partial_cmp(&a.number).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(first) = rows.first_mut() {
        first.latest = true;
    }
    VersionList {
        state: if rows.is_empty() { "empty" } else { "list" }.into(),
        rows,
    }
}

pub fn version_diff(v: &Value) -> Option<VersionDiff> {
    Some(VersionDiff {
        from_number: number(v, "fromNumber"),
        to_number: number(v, "toNumber"),
        added: number(v, "added"),
        removed: number(v, "removed"),
        lines: crate::features::materials::parse_unified(v.get("unified")?.as_str()?),
    })
}
