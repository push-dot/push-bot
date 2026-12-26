#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub path: String,
    pub name: String,
    pub mime_type: String,
    pub size: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedUpload {
    pub body_path: String,
    pub content_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadPurpose {
    Chat,
    Material,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadFailure {
    Unreadable,
    TooBig,
    Quota,
    StorageQuota,
    Rejected,
    NoBody,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareKind {
    Artifact,
    Source,
    Profile,
    Document,
    Sent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
}
