use serde_json::{json, Map, Value as Json};

use crate::features::materials::constants::{COPY_DEFAULT_LANGUAGE, COPY_DEFAULT_TEMPLATE, COPY_TITLE_MAX, DOC_TITLE_MAX};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::names::{display_name, has_batchim};
use crate::shared::utils::number::json_number;
use crate::shared::utils::text::is_js_space;

#[derive(Debug, Clone, PartialEq)]
pub struct CopySource {
    pub application_id: Option<String>,
    pub title: String,
    pub kind: String,
    pub template: Option<String>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopyBlock {
    pub id: String,
    pub text: String,
    pub evidence_refs: Option<Json>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopyVersion {
    pub content: Json,
    pub blocks: Vec<CopyBlock>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleInfo {
    pub count: usize,
    pub over: bool,
}

pub fn extension_of(name: &str) -> &str {
    &name[display_name(name).len()..]
}

pub fn renamed_file_name(next: &str, file_name: &str) -> String {
    let extension = extension_of(file_name);
    if !extension.is_empty() && next.to_lowercase().ends_with(&extension.to_lowercase()) {
        next.to_string()
    } else {
        format!("{next}{extension}")
    }
}

fn clip_title(title: &str, max: usize) -> String {
    title.chars().take(max).collect()
}

pub fn copy_title(language: &str, title: &str) -> String {
    let suffix = catalog_text(language, "materials.copy.suffix", &[]);
    format!("{}{suffix}", clip_title(title, COPY_TITLE_MAX - suffix.chars().count()))
}

fn or_default(value: &Option<String>, default: &str) -> String {
    value.as_deref().filter(|v| !v.is_empty()).unwrap_or(default).to_string()
}

pub fn copy_body(language: &str, doc: &CopySource) -> Json {
    json!({
        "applicationId": doc.application_id,
        "title": copy_title(language, &doc.title),
        "kind": doc.kind,
        "template": or_default(&doc.template, COPY_DEFAULT_TEMPLATE),
        "language": or_default(&doc.language, COPY_DEFAULT_LANGUAGE),
    })
}

pub fn copy_version_body(revision: f64, version: &CopyVersion) -> Json {
    let blocks: Vec<Json> = version
        .blocks
        .iter()
        .map(|b| {
            let mut block = Map::new();
            block.insert("id".into(), json!(b.id));
            block.insert("text".into(), json!(b.text));
            if let Some(refs) = &b.evidence_refs {
                block.insert("evidenceRefs".into(), refs.clone());
            }
            Json::Object(block)
        })
        .collect();
    json!({ "expectedRevision": json_number(revision), "content": version.content, "blocks": blocks })
}

pub fn delete_doc_body(language: &str, file_name: &str) -> String {
    let name = display_name(file_name);
    if has_batchim(name) {
        catalog_text(language, "materials.deleteDoc.body.batchim", &[("name", name)])
    } else {
        catalog_text(language, "materials.deleteDoc.body.noBatchim", &[("name", name)])
    }
}

pub fn title_info(text: &str) -> TitleInfo {
    let count = text.trim_matches(is_js_space).chars().count();
    TitleInfo {
        count,
        over: count > DOC_TITLE_MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_version_sends_indented_and_starred_lines_as_stored() {
        let text = "  - *둘째*  ";
        let version = CopyVersion {
            content: json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] }),
            blocks: vec![CopyBlock {
                id: "b1".into(),
                text: text.into(),
                evidence_refs: None,
            }],
        };
        let body = copy_version_body(1.0, &version);
        assert_eq!(body["content"], version.content);
        assert_eq!(body["blocks"][0]["text"], text);
    }

    #[test]
    fn a_file_name_loses_only_a_known_extension_and_the_new_name_keeps_it() {
        assert_eq!(display_name("서준_이력서.pdf"), "서준_이력서");
        assert_eq!(display_name(".pdf"), ".pdf");
        assert_eq!(display_name("notes.v2"), "notes.v2");
        assert_eq!(renamed_file_name("새 이름", "서준_이력서.PDF"), "새 이름.PDF");
        assert_eq!(renamed_file_name("새 이름", "plain"), "새 이름");
        assert_eq!(renamed_file_name("x.pdf", "a.pdf"), "x.pdf");
        assert_eq!(renamed_file_name("x.PDF", "a.pdf"), "x.PDF");
        assert_eq!(renamed_file_name("x.pdf", "a.docx"), "x.pdf.docx");
    }

    #[test]
    fn the_delete_body_picks_the_object_particle_from_the_name() {
        assert_eq!(delete_doc_body("ko", "이력서.pdf"), "이력서를 서류에서 지워요. 이 서류로 지원한 기록은 남아요.");
        assert_eq!(
            delete_doc_body("ko", "경력기술서.pdf"),
            "경력기술서를 서류에서 지워요. 이 서류로 지원한 기록은 남아요."
        );
        assert_eq!(
            delete_doc_body("ko", "포트폴리오 곰.pdf"),
            "포트폴리오 곰을 서류에서 지워요. 이 서류로 지원한 기록은 남아요."
        );
    }

    #[test]
    fn the_copy_title_is_clipped_so_the_suffix_fits_in_300() {
        assert_eq!(copy_title("ko", "기본 이력서"), "기본 이력서 사본");
        assert_eq!(copy_title("ko", &"가".repeat(400)).chars().count(), 300);
    }

    #[test]
    fn the_copy_body_defaults_the_template_and_language_and_keeps_the_blocks_that_carry_evidence() {
        let source = CopySource {
            application_id: None,
            title: "a".into(),
            kind: "RESUME".into(),
            template: None,
            language: None,
        };
        assert_eq!(
            copy_body("ko", &source),
            json!({ "applicationId": null, "title": "a 사본", "kind": "RESUME", "template": "SIMPLE", "language": "ko" })
        );
        let block = |id: &str, text: &str, refs: Option<Json>| CopyBlock {
            id: id.into(),
            text: text.into(),
            evidence_refs: refs,
        };
        let version = CopyVersion {
            content: json!({ "x": 1 }),
            blocks: vec![block("b", "t", Some(json!(["e"]))), block("c", "u", None)],
        };
        assert_eq!(
            copy_version_body(3.0, &version),
            json!({
                "expectedRevision": 3,
                "content": { "x": 1 },
                "blocks": [{ "id": "b", "text": "t", "evidenceRefs": ["e"] }, { "id": "c", "text": "u" }],
            })
        );
    }

    #[test]
    fn title_info_counts_code_points_so_an_emoji_is_one_and_flags_a_name_over_40() {
        assert_eq!(title_info(&"😀".repeat(40)), TitleInfo { count: 40, over: false });
        assert_eq!(title_info(&format!("{} ", "가".repeat(40))), TitleInfo { count: 40, over: false });
        assert!(title_info(&"가".repeat(41)).over);
    }
}
