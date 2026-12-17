use exact_runner::Value as Answer;
use serde_json::{json, Value};

use super::one;
use crate::app::steps::Steps;
use crate::features::materials::api::{
    archive_career_evidence, career_evidence, career_evidence_list, get_career_evidence, get_career_evidence_item, post_career_evidence,
};
use crate::features::materials::{needs_review, status_label, CareerEvidence};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::evidence::evidence_summary_lines;

pub const SAVE_FAILED: &str = "저장하지 못했어요. 다시 해 주세요.";

type Reply = Result<Answer, ApiFailure>;

fn answer(v: impl ContractValue) -> Reply {
    Ok(v.to_value())
}

fn row(evidence: &CareerEvidence) -> shapes::CareerEvidenceRow {
    shapes::CareerEvidenceRow {
        id: evidence.id.clone(),
        title: evidence.title.clone(),
        summary_lines: evidence_summary_lines(&evidence.source_text),
        summary: evidence.source_text.clone(),
        source_url: evidence.source_url.clone().unwrap_or_default(),
        status_label: status_label(&evidence.verification_status).into(),
        needs_review: needs_review(&evidence.verification_status),
    }
}

fn detail(found: Option<CareerEvidence>) -> shapes::CareerEvidenceDetail {
    match found {
        Some(evidence) => shapes::CareerEvidenceDetail {
            found: true,
            id: evidence.id,
            revision: evidence.revision as f64,
            kind: evidence.kind,
            title: evidence.title,
            summary_lines: evidence_summary_lines(&evidence.source_text),
            source_text: evidence.source_text,
            source_url: evidence.source_url.unwrap_or_default(),
            skills: evidence.skills,
            status_label: status_label(&evidence.verification_status).into(),
        },
        None => shapes::CareerEvidenceDetail {
            found: false,
            id: String::new(),
            revision: 0.0,
            kind: String::new(),
            title: String::new(),
            summary_lines: String::new(),
            source_text: String::new(),
            source_url: String::new(),
            skills: vec![],
            status_label: String::new(),
        },
    }
}

fn saved(ok: bool, created: bool) -> Reply {
    answer(shapes::EvidenceSaveReply {
        ok,
        created,
        error: if ok { String::new() } else { SAVE_FAILED.into() },
    })
}

pub fn list(_epoch: f64) -> Steps {
    Steps::new(vec![get_career_evidence()], |_, _, _, got| {
        let body = one(got)?;
        let items = body.as_ref().map(career_evidence_list).unwrap_or_default();
        answer(shapes::CareerEvidenceList {
            items: items.iter().map(row).collect(),
        })
    })
}

pub fn item(id: &str) -> Steps {
    Steps::new(vec![get_career_evidence_item(id)], |_, _, _, got| {
        let body = one(got)?;
        answer(detail(body.as_ref().and_then(career_evidence)))
    })
}

pub fn save(id: &str, revision: f64, kind: &str, title: &str, source_text: &str, source_url: &str, skills: Vec<String>) -> Steps {
    let body = json!({
        "kind": kind,
        "title": title,
        "sourceText": source_text,
        "sourceUrl": if source_url.is_empty() { Value::Null } else { json!(source_url) },
        "skills": skills,
        "supersedesId": id,
    });
    let create = post_career_evidence(body).or_stop();
    let archive = archive_career_evidence(id, revision);
    Steps::new(vec![create, archive], |_, _, _, got| {
        let created = got.first().is_some_and(|result| result.is_ok());
        let archived = got.get(1).is_some_and(|result| result.is_ok());
        saved(created && archived, created)
    })
}

pub fn archive(id: &str, revision: f64) -> Steps {
    Steps::new(vec![archive_career_evidence(id, revision)], |_, _, _, got| {
        saved(got.first().is_some_and(|result| result.is_ok()), true)
    })
}
