pub const FILE_NAME_HEADER: &str = "X-File-Name";
pub const PDF_FORMAT: &str = "PDF";
pub const PHOTO_ON: &str = "1";

pub const MB: f64 = 1024.0 * 1024.0;
pub const GB: f64 = 1024.0 * MB;
pub const MAX_DOCUMENT_UPLOAD_BYTES: f64 = 20.0 * MB;
pub const SOURCE_UPLOAD_KIND: &str = "RESUME";
pub const UPLOAD_QUOTA: &str = "UPLOAD_QUOTA";
pub const UNREADABLE_SOURCE: &str = "UNREADABLE_SOURCE";
pub const STORAGE_QUOTA_EXCEEDED: &str = "STORAGE_QUOTA_EXCEEDED";
pub const DOCUMENT_NOT_FINALIZED: &str = "DOCUMENT_NOT_FINALIZED";
pub const UNREADABLE_SOURCE: &str = "UNREADABLE_SOURCE";
pub const OCTET_STREAM: &str = "application/octet-stream";
pub const FALLBACK_NAME: &str = "file";
pub const MAX_NAME_BYTES: usize = 200;
pub const MAX_EXTENSION_UNITS: usize = 10;

pub const CHAT_EXTENSIONS: [&str; 4] = ["pdf", "docx", "txt", "md"];
pub const MATERIAL_EXTENSIONS: [&str; 2] = ["pdf", "docx"];
pub const PDF_SOURCE_EXTENSIONS: [&str; 7] = ["pdf", "doc", "docx", "hwp", "hwpx", "txt", "md"];

pub const MIME_BY_EXT: [(&str, &str); 4] = [
    ("pdf", "application/pdf"),
    ("docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
    ("txt", "text/plain"),
    ("md", "text/markdown"),
];

pub const MAX_UPLOAD_NAME_UNITS: usize = 200;
