mod constants;

use crate::domain::text::is_js_space;
use constants::{
    CHAT_EXTENSIONS, FAILED_BODY, FAILED_TITLE, FALLBACK_NAME, MATERIAL_EXTENSIONS, MAX_EXTENSION_UNITS, MAX_NAME_BYTES, MB, MIME_BY_EXT, OCTET_STREAM,
    PDF_SOURCE_EXTENSIONS, QUOTA_BODY, QUOTA_TITLE, REJECTED_CHAT, REJECTED_MATERIAL, REJECTED_TITLE, TOO_BIG_BODY, TOO_BIG_TAIL, UPLOAD_QUOTA,
};
pub use constants::{
    DOCUMENT_NOT_FINALIZED, MAX_UPLOAD_BYTES, MAX_UPLOAD_NAME_UNITS, OPEN_FAILED, SHARE_FAILED, SHARE_NOT_FINALIZED, SOURCE_UPLOAD_KIND, TRY_LATER,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub path: String,
    pub name: String,
    pub mime_type: String,
    pub size: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadPurpose {
    Chat,
    Material,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadFailure {
    TooBig,
    Quota,
    Rejected,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareKind {
    Artifact,
    Source,
    Profile,
    Document,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
}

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

fn too_big_title() -> String {
    format!("{}{TOO_BIG_TAIL}", MAX_UPLOAD_BYTES / MB)
}

fn rejected(purpose: UploadPurpose) -> Notice {
    let body = match purpose {
        UploadPurpose::Chat => REJECTED_CHAT,
        UploadPurpose::Material => REJECTED_MATERIAL,
    };
    notice(REJECTED_TITLE, body)
}

pub fn upload_failure_kind(status: u16, reason: Option<&str>) -> UploadFailure {
    match status {
        413 if reason == Some(UPLOAD_QUOTA) => UploadFailure::Quota,
        413 => UploadFailure::TooBig,
        400 | 415 | 422 => UploadFailure::Rejected,
        _ => UploadFailure::Failed,
    }
}

pub fn upload_failure_of(status: u16, purpose: UploadPurpose, reason: Option<&str>) -> Notice {
    match upload_failure_kind(status, reason) {
        UploadFailure::Rejected => rejected(purpose),
        UploadFailure::TooBig => notice(&too_big_title(), TOO_BIG_BODY),
        UploadFailure::Quota => notice(QUOTA_TITLE, QUOTA_BODY),
        UploadFailure::Failed => notice(FAILED_TITLE, FAILED_BODY),
    }
}

pub fn refusal_of(p: &Picked, purpose: UploadPurpose) -> Option<Notice> {
    let names = match purpose {
        UploadPurpose::Chat => &CHAT_EXTENSIONS[..],
        UploadPurpose::Material => &MATERIAL_EXTENSIONS[..],
    };
    if !ends_with_extension(&p.name, names) {
        return Some(rejected(purpose));
    }
    (p.size > MAX_UPLOAD_BYTES).then(|| notice(&too_big_title(), TOO_BIG_BODY))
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

pub fn share_error_of(kind: ShareKind, code: &str) -> Notice {
    match kind {
        ShareKind::Artifact => notice(OPEN_FAILED, TRY_LATER),
        _ if code == DOCUMENT_NOT_FINALIZED => notice("", SHARE_NOT_FINALIZED),
        _ => notice("", SHARE_FAILED),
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
    use UploadPurpose::{Chat, Material};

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
    fn chat_takes_pdf_word_and_text_materials_take_pdf_and_word_both_stop_at_the_size_bound() {
        assert_eq!(refusal_of(&named("이력서.PDF"), Chat), None);
        assert_eq!(refusal_of(&named("notes.md"), Chat), None);
        assert_eq!(refusal_of(&named("notes.md"), Material).unwrap().body, "PDF, Word 파일만 올릴 수 있어요.");
        assert_eq!(refusal_of(&named("photo.png"), Chat).unwrap().title, "올릴 수 없는 파일이에요");
        assert_eq!(refusal_of(&picked("a.pdf", MAX_UPLOAD_BYTES, ""), Chat), None);
        assert_eq!(
            refusal_of(&picked("a.pdf", MAX_UPLOAD_BYTES + 1.0, ""), Chat).unwrap().title,
            "16MB까지 올릴 수 있어요"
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
            share_error_of(ShareKind::Artifact, ""),
            notice("파일을 열지 못했어요", "잠시 뒤에 다시 해 주세요.")
        );
        assert_eq!(
            share_error_of(ShareKind::Document, "DOCUMENT_NOT_FINALIZED"),
            notice("", "아직 마무리되지 않은 서류라 공유할 수 없어요.")
        );
        assert_eq!(
            share_error_of(ShareKind::Source, "INTERNAL").body,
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
        assert_eq!(upload_failure_of(413, Material, None).title, "16MB까지 올릴 수 있어요");
        assert_eq!(
            upload_failure_of(413, Chat, Some("UPLOAD_QUOTA")),
            notice("파일을 더 올릴 수 없어요", "올릴 수 있는 파일 수나 용량을 다 썼어요.")
        );
        assert_eq!(
            upload_failure_of(400, Material, None),
            notice("올릴 수 없는 파일이에요", "PDF, Word 파일만 올릴 수 있어요.")
        );
        assert_eq!(upload_failure_of(500, Chat, None).body, "네트워크를 확인하고 다시 올려 주세요.");
    }
}
