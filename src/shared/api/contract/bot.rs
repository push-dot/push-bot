#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotKind {
    Push,
    Company,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotColor {
    Teal,
    Sky,
    Blue,
    Violet,
    Pink,
    Red,
    Coral,
    Amber,
    Green,
    Brown,
    Gray,
}

impl BotColor {
    pub const ALL: [BotColor; 11] = [
        BotColor::Teal,
        BotColor::Sky,
        BotColor::Blue,
        BotColor::Violet,
        BotColor::Pink,
        BotColor::Red,
        BotColor::Coral,
        BotColor::Amber,
        BotColor::Green,
        BotColor::Brown,
        BotColor::Gray,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            BotColor::Teal => "teal",
            BotColor::Sky => "sky",
            BotColor::Blue => "blue",
            BotColor::Violet => "violet",
            BotColor::Pink => "pink",
            BotColor::Red => "red",
            BotColor::Coral => "coral",
            BotColor::Amber => "amber",
            BotColor::Green => "green",
            BotColor::Brown => "brown",
            BotColor::Gray => "gray",
        }
    }

    pub fn of(value: &str) -> Option<BotColor> {
        BotColor::ALL.into_iter().find(|c| c.as_str() == value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotRef {
    pub id: String,
    pub kind: BotKind,
    pub display_name: String,
    pub color: Option<BotColor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Job,
    Github,
    Portfolio,
    Blog,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    File,
    Document,
    Posting,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialSection {
    Doc,
    Bookmark,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Upload,
    Ai,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Material {
    File {
        id: String,
        title: String,
        mime_type: String,
        size: f64,
        page_count: Option<f64>,
        origin: Origin,
        created_by: Option<BotRef>,
        updated_at: String,
    },
    Document {
        id: String,
        title: String,
        doc_kind: String,
        origin: Origin,
        created_by: Option<BotRef>,
        updated_at: String,
    },
    Posting {
        id: String,
        title: String,
        company: String,
        deadline: Option<String>,
        closed: bool,
        career_min: Option<f64>,
        career_max: Option<f64>,
        employment_type: Option<String>,
        location: Option<String>,
        bookmarked_at: String,
    },
    Link {
        id: String,
        title: String,
        url: String,
        host: String,
        link_kind: LinkKind,
        added_at: String,
        last_checked_at: Option<String>,
        last_check_ok: Option<bool>,
    },
}

impl Material {
    pub fn kind(&self) -> MaterialKind {
        match self {
            Material::File { .. } => MaterialKind::File,
            Material::Document { .. } => MaterialKind::Document,
            Material::Posting { .. } => MaterialKind::Posting,
            Material::Link { .. } => MaterialKind::Link,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Material::File { id, .. } | Material::Document { id, .. } | Material::Posting { id, .. } | Material::Link { id, .. } => id,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Material::File { title, .. } | Material::Document { title, .. } | Material::Posting { title, .. } | Material::Link { title, .. } => title,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialsSectionPage {
    pub section: MaterialSection,
    pub items: Vec<Material>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialCounts {
    pub doc: f64,
    pub bookmark: f64,
    pub link: f64,
}

impl MaterialCounts {
    pub fn of(&self, section: MaterialSection) -> f64 {
        match section {
            MaterialSection::Doc => self.doc,
            MaterialSection::Bookmark => self.bookmark,
            MaterialSection::Link => self.link,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialsPage {
    pub counts: MaterialCounts,
    pub sections: Vec<MaterialsSectionPage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialDetail {
    pub material: Material,
    pub used_by: Vec<BotRef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub kind: String,
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnUser {
    pub message_id: String,
    pub text: String,
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnAssistant {
    pub message_id: String,
    pub text: String,
    pub sources: Vec<Attachment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub id: String,
    pub status: String,
    pub created_at: String,
    pub user: Option<TurnUser>,
    pub answer: Option<serde_json::Value>,
    pub events: Vec<serde_json::Value>,
    pub assistant: Option<TurnAssistant>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Live {
    pub turn_id: String,
    pub last_seq: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BotActivity {
    Queued {
        since: String,
        ahead: f64,
    },
    Thinking {
        since: String,
        label: Option<String>,
    },
    Working {
        since: String,
        label: String,
    },
    Waiting {
        since: String,
        waiting_for: String,
        card_id: String,
        card_title: String,
        expires_at: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotOutcome {
    pub kind: String,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LastMessage {
    pub preview: String,
    pub at: String,
    pub from_bot: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bot {
    pub id: String,
    pub kind: BotKind,
    pub display_name: String,
    pub company_name: String,
    pub color: Option<BotColor>,
    pub posting_id: Option<String>,
    pub notifications_muted: bool,
    pub revision: f64,
    pub created_at: String,
    pub last_activity_at: String,
    pub last_message: Option<LastMessage>,
    pub unread: bool,
    pub activity: Option<BotActivity>,
    pub outcome: Option<BotOutcome>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotPosting {
    pub id: String,
    pub title: String,
    pub deadline: Option<String>,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllowedSite {
    pub id: String,
    pub host: String,
    pub allowed_at: String,
    pub kind: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BotFit {
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotDetail {
    pub bot: Bot,
    pub posting: Option<BotPosting>,
    pub fit: Option<BotFit>,
    pub material_count: Option<f64>,
    pub allowed_sites: Option<Vec<AllowedSite>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitTable {
    pub free: f64,
    pub pro: f64,
    pub ultra: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotLimit {
    pub plan: String,
    pub max: Option<f64>,
    pub used: f64,
    pub table: LimitTable,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkPreview {
    Found {
        posting_id: String,
        company: String,
        title: String,
        deadline: Option<String>,
        career_min: Option<f64>,
        career_max: Option<f64>,
        location: Option<String>,
        host: String,
    },
    NotAPosting,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PostingWire {
    pub id: String,
    pub company: String,
    pub title: String,
    pub deadline: Option<String>,
    pub career_min: f64,
    pub career_max: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotSchedule {
    pub id: String,
    pub bot_id: String,
    pub prompt: String,
    pub cadence: String,
    pub hour: f64,
    pub weekday: Option<f64>,
    pub enabled: bool,
    pub next_run_at: String,
    pub last_run_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationTarget {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppNotification {
    pub id: String,
    pub notification_type: String,
    pub title: String,
    pub body: String,
    pub target: NotificationTarget,
    pub read_at: Option<String>,
    pub created_at: String,
}
