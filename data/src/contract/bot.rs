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
