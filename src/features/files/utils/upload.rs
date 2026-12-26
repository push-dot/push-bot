use crate::features::files::constants::{
    CHAT_EXTENSIONS, FALLBACK_NAME, GB, MATERIAL_EXTENSIONS, MAX_EXTENSION_UNITS, MAX_NAME_BYTES, MB, MIME_BY_EXT, OCTET_STREAM, PDF_SOURCE_EXTENSIONS,
    STORAGE_QUOTA_EXCEEDED, UNREADABLE_SOURCE, UPLOAD_QUOTA,
};
pub use crate::features::files::constants::{DOCUMENT_NOT_FINALIZED, MAX_DOCUMENT_UPLOAD_BYTES, MAX_UPLOAD_NAME_UNITS, SOURCE_UPLOAD_KIND};
use crate::features::files::types::*;
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::BODY_REFUSED;
use crate::shared::utils::number::to_fixed;
use crate::shared::utils::text::is_js_space;
use serde_json::Value as Json;

fn notice(title: &str, body: &str) -> Notice {
    Notice {
        title: title.into(),
        body: body.into(),
    }
}

fn ends_with_extension(name: &str, extensions: &[&str]) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| extensions.contains(&ext.to_ascii_lowercase().as_str()))
}

pub fn mime_of(p: &Picked) -> String {
    let ext = p.name.rsplit('.').next().unwrap_or_default().to_lowercase();
    let by_name = MIME_BY_EXT.iter().find(|(e, _)| *e == ext).map(|(_, mime)| *mime);
    by_name
        .or((!p.mime_type.is_empty()).then_some(p.mime_type.as_str()))
        .unwrap_or(OCTET_STREAM)
        .to_string()
}

fn too_big_title(language: &str, limit: f64) -> String {
    let mb = (limit / MB).to_string();
    catalog_text(language, "files.tooBig.title", &[("mb", &mb)])
}

fn rejected(language: &str, purpose: UploadPurpose) -> Notice {
    let body = match purpose {
        UploadPurpose::Chat => catalog_text(language, "files.rejected.chat", &[]),
        UploadPurpose::Material => catalog_text(language, "files.rejected.material", &[]),
    };
    notice(&catalog_text(language, "files.rejected.title", &[]), &body)
}

pub fn upload_failure_kind(f: &ApiFailure) -> UploadFailure {
    let reason = f.details.as_ref().and_then(|d| d.get("reason")).and_then(Json::as_str);
    match f.status {
        _ if f.code == BODY_REFUSED => UploadFailure::NoBody,
        413 if f.code == STORAGE_QUOTA_EXCEEDED => UploadFailure::StorageQuota,
        413 if reason == Some(UPLOAD_QUOTA) => UploadFailure::Quota,
        413 => UploadFailure::TooBig,
        422 if f.code == UNREADABLE_SOURCE => UploadFailure::Unreadable,
        400 | 415 | 422 => UploadFailure::Rejected,
        _ => UploadFailure::Failed,
    }
}

pub fn unreadable_sentence(f: &ApiFailure) -> Option<String> {
    if matches!(f.code.as_str(), "PICTURE_HOLDS_NUMBER" | "PICTURE_NOT_READABLE" | "PICTURE_UPLOADS_OFF") {
        return Some(f.message.clone()).filter(|message| !message.is_empty());
    }
    let reason = f.details.as_ref().and_then(|d| d.get("reason")).and_then(Json::as_str)?;
    let known = matches!(reason, "SCANNED_PAGE" | "LOCKED_OR_DAMAGED" | "TOO_LONG");
    (known && f.code == UNREADABLE_SOURCE && !f.message.is_empty()).then(|| f.message.clone())
}

pub fn storage_size_text(bytes: f64) -> String {
    if bytes >= GB {
        format!("{}GB", to_fixed(bytes / GB, 1))
    } else {
        format!("{}MB", to_fixed(bytes / MB, 1))
    }
}

pub fn storage_quota_text(language: &str, details: Option<&Json>) -> Option<String> {
    let details = details?;
    let limit = details.get("limitBytes").and_then(Json::as_f64)?;
    let used = details.get("usedBytes").and_then(Json::as_f64)?;
    let used = storage_size_text(used);
    let limit = storage_size_text(limit);
    Some(catalog_text(language, "files.quota.body", &[("used", &used), ("limit", &limit)]))
}

pub fn upload_failure_of(language: &str, f: &ApiFailure, purpose: UploadPurpose) -> Notice {
    match upload_failure_kind(f) {
        UploadFailure::Rejected => rejected(language, purpose),
        UploadFailure::Unreadable => notice(
            &catalog_text(language, "files.unreadable.title", &[]),
            &unreadable_sentence(f).unwrap_or_else(|| catalog_text(language, "files.unreadable.body", &[])),
        ),
        UploadFailure::TooBig => notice(
            &too_big_title(language, MAX_DOCUMENT_UPLOAD_BYTES),
            &catalog_text(language, "files.tooBig.body", &[]),
        ),
        UploadFailure::Quota => notice(
            &catalog_text(language, "files.quota.title", &[]),
            &catalog_text(language, "files.quota.full", &[]),
        ),
        UploadFailure::StorageQuota => {
            let details = f.details.as_ref().map(|d| Json::Object(d.clone()));
            let body = storage_quota_text(language, details.as_ref()).unwrap_or_else(|| catalog_text(language, "files.quota.fallback", &[]));
            notice(&catalog_text(language, "files.quota.storageTitle", &[]), &body)
        }
        UploadFailure::NoBody => notice(
            &catalog_text(language, "files.failed.title", &[]),
            &catalog_text(language, "files.failed.retry", &[]),
        ),
        UploadFailure::Failed => notice(
            &catalog_text(language, "files.failed.title", &[]),
            &catalog_text(language, "files.failed.body", &[]),
        ),
    }
}

pub fn refusal_of(language: &str, p: &Picked, purpose: UploadPurpose) -> Option<Notice> {
    let names = match purpose {
        UploadPurpose::Chat => &CHAT_EXTENSIONS[..],
        UploadPurpose::Material => &MATERIAL_EXTENSIONS[..],
    };
    if !ends_with_extension(&p.name, names) {
        return Some(rejected(language, purpose));
    }
    (p.size > MAX_DOCUMENT_UPLOAD_BYTES).then(|| {
        notice(
            &too_big_title(language, MAX_DOCUMENT_UPLOAD_BYTES),
            &catalog_text(language, "files.tooBig.body", &[]),
        )
    })
}

pub fn pdf_name(name: &str) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, ext)) if PDF_SOURCE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) => stem,
        _ => name,
    };
    format!("{stem}.pdf")
}

fn cut_to_bytes(text: &str, max: usize) -> &str {
    let end = text.char_indices().map(|(at, c)| at + c.len_utf8()).take_while(|end| *end <= max).last();
    &text[..end.unwrap_or(0)]
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn file_name_of(name: &str) -> String {
    let unsafe_char = |c: char| c == '/' || c == '\\' || (c as u32) < 32 || c as u32 == 127;
    let mapped: String = name.chars().map(|c| if unsafe_char(c) { '_' } else { c }).collect();
    let safe = mapped.trim_start_matches('.').trim_matches(is_js_space);
    let safe = if safe.is_empty() { FALLBACK_NAME } else { safe };
    if safe.len() <= MAX_NAME_BYTES {
        return safe.to_string();
    }
    let ext = match safe.rfind('.') {
        Some(dot) if dot > 0 && utf16_len(&safe[dot..]) <= MAX_EXTENSION_UNITS => &safe[dot..],
        _ => "",
    };
    let stem = &safe[..safe.len() - ext.len()];
    format!("{}{ext}", cut_to_bytes(stem, MAX_NAME_BYTES.saturating_sub(utf16_len(ext))))
}

pub fn upload_name(name: &str) -> String {
    if utf16_len(name) <= MAX_UPLOAD_NAME_UNITS {
        return name.to_string();
    }
    let ext = match name.rfind('.') {
        Some(dot) if dot > 0 && utf16_len(&name[dot..]) <= MAX_EXTENSION_UNITS => &name[dot..],
        _ => "",
    };
    let room = MAX_UPLOAD_NAME_UNITS - utf16_len(ext);
    let mut units = 0;
    let stem: String = name[..name.len() - ext.len()]
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= room
        })
        .collect();
    format!("{stem}{ext}")
}

pub fn share_error_of(language: &str, kind: ShareKind, code: &str) -> Notice {
    match kind {
        ShareKind::Artifact | ShareKind::Sent => notice(
            &catalog_text(language, "files.open.failed", &[]),
            &catalog_text(language, "chat.error.tryLater", &[]),
        ),
        _ if code == DOCUMENT_NOT_FINALIZED => notice("", &catalog_text(language, "files.share.notFinalized", &[])),
        _ => notice("", &catalog_text(language, "files.share.failed", &[])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_name_past_200_units_is_cut_before_its_extension() {
        assert_eq!(upload_name("이력서.pdf"), "이력서.pdf");
        let long = format!("{}.pdf", "가".repeat(300));
        let cut = upload_name(&long);
        assert_eq!((cut.encode_utf16().count(), cut.ends_with(".pdf")), (200, true));
        let emoji = format!("{}.pdf", "😀".repeat(150));
        let cut = upload_name(&emoji);
        assert!(cut.encode_utf16().count() <= 200 && cut.ends_with(".pdf") && cut.starts_with('😀'));
        let no_ext = "a".repeat(250);
        assert_eq!(upload_name(&no_ext).len(), 200);
    }
    use crate::shared::api::errors::{ApiFailure, ErrorKind};
    use serde_json::json;
    use UploadPurpose::{Chat, Material};

    fn failure(status: u16, code: &str, details: Option<Json>) -> ApiFailure {
        ApiFailure {
            kind: ErrorKind::Unknown,
            status,
            code: code.into(),
            message: String::new(),
            user_message: None,
            details: details.and_then(|d| d.as_object().cloned()),
        }
    }

    fn picked(name: &str, size: f64, mime_type: &str) -> Picked {
        Picked {
            path: "app:/tmp/picked/1.bin".into(),
            name: name.into(),
            mime_type: mime_type.into(),
            size,
        }
    }

    fn named(name: &str) -> Picked {
        picked(name, 10.0, "")
    }

    #[test]
    fn an_unreadable_source_uses_its_own_texts() {
        let unreadable = failure(422, UNREADABLE_SOURCE, Some(json!({ "field": "file", "textQuality": "UNREADABLE" })));
        assert_eq!(upload_failure_kind(&unreadable), UploadFailure::Unreadable);
        assert_eq!(upload_failure_kind(&failure(422, "VALIDATION", None)), UploadFailure::Rejected);
        let ko = upload_failure_of("ko", &unreadable, Chat);
        assert_eq!(ko.title, "글자를 읽을 수 없는 파일이에요");
        assert_eq!(ko.body, "글자를 선택할 수 있는 PDF나 Word 파일로 올려 주세요.");
        let en = upload_failure_of("en", &unreadable, Material);
        assert_eq!(en.title, "We can't read the text in this file");
        assert_eq!(en.body, "Upload a PDF or Word file with text you can select.");
    }

    #[test]
    fn a_reason_for_an_unreadable_source_shows_the_servers_sentence() {
        let refused = |reason: &str| ApiFailure {
            message: "스캔한 쪽이 있어요.".into(),
            ..failure(422, UNREADABLE_SOURCE, Some(json!({ "reason": reason })))
        };
        for reason in ["SCANNED_PAGE", "LOCKED_OR_DAMAGED", "TOO_LONG"] {
            let notice = upload_failure_of("ko", &refused(reason), Material);
            assert_eq!(
                (notice.title.as_str(), notice.body.as_str()),
                ("글자를 읽을 수 없는 파일이에요", "스캔한 쪽이 있어요.")
            );
        }
        let plain = upload_failure_of("ko", &refused("SOMETHING_NEW"), Chat);
        assert_eq!(plain.body, "글자를 선택할 수 있는 PDF나 Word 파일로 올려 주세요.");
    }

    #[test]
    fn chat_takes_pdf_word_and_text_materials_take_pdf_and_word_both_stop_at_the_size_bound() {
        assert_eq!(refusal_of("ko", &named("이력서.PDF"), Chat), None);
        assert_eq!(refusal_of("ko", &named("notes.md"), Chat), None);
        assert_eq!(refusal_of("ko", &named("notes.md"), Material).unwrap().body, "PDF, Word 파일만 올릴 수 있어요.");
        assert_eq!(refusal_of("ko", &named("photo.png"), Chat).unwrap().title, "올릴 수 없는 파일이에요");
        assert_eq!(refusal_of("ko", &picked("a.pdf", MAX_DOCUMENT_UPLOAD_BYTES, ""), Chat), None);
        assert_eq!(
            refusal_of("ko", &picked("a.pdf", MAX_DOCUMENT_UPLOAD_BYTES + 1.0, ""), Chat).unwrap().title,
            "20MB까지 올릴 수 있어요"
        );
    }

    #[test]
    fn a_missing_type_is_read_from_the_name_and_names_become_safe_file_names() {
        assert_eq!(mime_of(&named("a.md")), "text/markdown");
        assert_eq!(mime_of(&picked("a.pdf", 1.0, "application/pdf")), "application/pdf");
        assert_eq!(mime_of(&named("a")), "application/octet-stream");
        assert_eq!(pdf_name("경력기술서.docx"), "경력기술서.pdf");
        assert_eq!(file_name_of("a/b\\c.pdf"), "a_b_c.pdf");
        assert_eq!(file_name_of(".."), "file");
    }

    #[test]
    fn an_artifact_that_will_not_open_alerts_a_share_toasts_why_an_unfinished_document_in_its_own_words() {
        assert_eq!(
            share_error_of("ko", ShareKind::Artifact, ""),
            notice("파일을 열지 못했어요", "잠시 뒤에 다시 해 주세요.")
        );
        assert_eq!(
            share_error_of("ko", ShareKind::Document, "DOCUMENT_NOT_FINALIZED"),
            notice("", "아직 마무리되지 않은 서류라 공유할 수 없어요.")
        );
        assert_eq!(
            share_error_of("ko", ShareKind::Source, "INTERNAL").body,
            "파일을 공유하지 못했어요. 잠시 뒤에 다시 해 주세요."
        );
    }

    #[test]
    fn the_name_decides_the_type_push_be_is_sent_so_a_md_tagged_text_x_markdown_still_goes_up_as_text_markdown() {
        assert_eq!(mime_of(&picked("a.md", 1.0, "text/x-markdown")), "text/markdown");
        assert_eq!(mime_of(&picked("a.weird", 1.0, "application/x-weird")), "application/x-weird");
    }

    #[test]
    fn a_long_name_is_cut_under_the_file_name_limit_with_its_extension_and_control_characters_go() {
        let long = file_name_of(&format!("{}.pdf", "가".repeat(120)));
        assert!(long.len() <= 200);
        assert!(long.ends_with(".pdf"));
        assert_eq!(file_name_of("a\nb.pdf"), "a_b.pdf");
    }

    #[test]
    fn a_refused_upload_says_which_too_large_a_type_push_be_refuses_or_anything_else() {
        assert_eq!(upload_failure_of("ko", &failure(413, "X", None), Material).title, "20MB까지 올릴 수 있어요");
        assert_eq!(
            upload_failure_of("ko", &failure(413, "X", Some(json!({"reason": "UPLOAD_QUOTA"}))), Chat),
            notice("파일을 더 올릴 수 없어요", "올릴 수 있는 파일 수나 용량을 다 썼어요.")
        );
        assert_eq!(
            upload_failure_of("ko", &failure(400, "X", None), Material),
            notice("올릴 수 없는 파일이에요", "PDF, Word 파일만 올릴 수 있어요.")
        );
        assert_eq!(
            upload_failure_of("ko", &failure(500, "X", None), Chat).body,
            "네트워크를 확인하고 다시 올려 주세요."
        );
    }

    #[test]
    fn a_storage_quota_413_names_the_used_and_limit_sizes() {
        let f = failure(413, "STORAGE_QUOTA_EXCEEDED", Some(json!({"limitBytes": 1073741824, "usedBytes": 1073741824})));
        assert_eq!(
            upload_failure_of("ko", &f, Material),
            notice("저장 공간이 가득 찼어요", "1.0GB 중 1.0GB를 쓰고 있어요. 파일을 지우고 다시 올려 주세요.")
        );
        assert_eq!(storage_size_text(200.0 * MB), "200.0MB");
        assert_eq!(storage_size_text(5.0 * GB), "5.0GB");
        assert_eq!(storage_quota_text("ko", Some(&json!({}))), None);
    }

    #[test]
    fn english_upload_words_come_from_the_catalog() {
        assert_eq!(refusal_of("en", &named("photo.png"), Chat).unwrap().title, "This file can't be uploaded");
        assert_eq!(upload_failure_of("en", &failure(413, "X", None), Chat).title, "You can upload up to 20MB");
    }
}
