pub const FILE_NAME_HEADER: &str = "X-File-Name";
pub const PDF_FORMAT: &str = "PDF";
pub const PHOTO_ON: &str = "1";

pub const MB: f64 = 1024.0 * 1024.0;
pub const GB: f64 = 1024.0 * MB;
pub const MAX_DOCUMENT_UPLOAD_BYTES: f64 = 20.0 * MB;
pub const SOURCE_UPLOAD_KIND: &str = "RESUME";
pub const UPLOAD_QUOTA: &str = "UPLOAD_QUOTA";
pub const STORAGE_QUOTA_EXCEEDED: &str = "STORAGE_QUOTA_EXCEEDED";
pub const DOCUMENT_NOT_FINALIZED: &str = "DOCUMENT_NOT_FINALIZED";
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

pub const REJECTED_TITLE: &str = "올릴 수 없는 파일이에요";
pub const REJECTED_CHAT: &str = "PDF, Word, 텍스트 파일만 올릴 수 있어요.";
pub const REJECTED_MATERIAL: &str = "PDF, Word 파일만 올릴 수 있어요.";
pub const TOO_BIG_TAIL: &str = "MB까지 올릴 수 있어요";
pub const TOO_BIG_BODY: &str = "크기를 줄여서 다시 올려 주세요.";
pub const FAILED_TITLE: &str = "파일을 올리지 못했어요";
pub const FAILED_BODY: &str = "네트워크를 확인하고 다시 올려 주세요.";
pub const QUOTA_TITLE: &str = "파일을 더 올릴 수 없어요";
pub const QUOTA_BODY: &str = "올릴 수 있는 파일 수나 용량을 다 썼어요.";

pub const SHARE_FAILED: &str = "파일을 공유하지 못했어요. 잠시 뒤에 다시 해 주세요.";
pub const SHARE_NOT_FINALIZED: &str = "아직 마무리되지 않은 서류라 공유할 수 없어요.";
pub const OPEN_FAILED: &str = "파일을 열지 못했어요";
pub const TRY_LATER: &str = "잠시 뒤에 다시 해 주세요.";
pub const MAX_UPLOAD_NAME_UNITS: usize = 200;
