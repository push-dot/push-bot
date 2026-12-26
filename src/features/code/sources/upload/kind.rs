use super::Upload;
use crate::app::App;
use crate::shared::infra::language::app_language;
use crate::shared::utils::sensitive::{kinds_text, removed_reason};

impl Upload {
    pub(super) fn announce_painted(&mut self, app: &App, body: &serde_json::Value) {
        if let Some(reason) = removed_reason(body).filter(|_| self.notice.is_empty() && self.is_image()) {
            self.notice = kinds_text(app_language(app), "code.upload.photoMasked", &[&reason]);
        }
    }

    pub(super) fn extension(&self) -> String {
        self.name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase()
    }

    pub(super) fn is_pdf(&self) -> bool {
        self.mime == "application/pdf" || self.extension() == "pdf"
    }

    pub(super) fn is_word(&self) -> bool {
        matches!(self.extension().as_str(), "doc" | "docx")
            || self.mime == "application/msword"
            || self.mime == "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
    }

    pub(super) fn is_text(&self) -> bool {
        self.mime.starts_with("text/") || matches!(self.extension().as_str(), "txt" | "md")
    }

    pub(super) fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
            || matches!(
                self.extension().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "heif" | "tif" | "tiff" | "bmp"
            )
    }

    pub(super) fn text_name(&self) -> String {
        match self.name.rfind('.') {
            Some(dot) if dot > 0 && self.name.len() - dot <= 5 => format!("{}.txt", &self.name[..dot]),
            _ => format!("{}.txt", self.name),
        }
    }
}

pub(super) fn utf16_text(bytes: &[u8]) -> Option<String> {
    let read: fn([u8; 2]) -> u16 = match bytes.get(..2)? {
        [0xFF, 0xFE] => u16::from_le_bytes,
        [0xFE, 0xFF] => u16::from_be_bytes,
        _ => return None,
    };
    let rest = &bytes[2..];
    if rest.len() % 2 != 0 {
        return None;
    }
    char::decode_utf16(rest.chunks_exact(2).map(|pair| read([pair[0], pair[1]])))
        .collect::<Result<_, _>>()
        .ok()
}
