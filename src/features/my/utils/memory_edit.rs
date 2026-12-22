use crate::features::my::utils::failed_text_in;
use crate::shared::utils::catalog::catalog_text;

pub const MEMORY_DRAFT_MAX: usize = 300;
pub const SAVED_TOAST: &str = "저장됐어요";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRow {
    pub id: String,
    pub text: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerMemory {
    pub text: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MemoryEditState {
    pub items: Vec<MemoryRow>,
    pub editing: String,
    pub draft: String,
    pub original: String,
    pub original_updated_at: String,
    pub saving: bool,
    pub conflict: Option<ServerMemory>,
    pub toast: String,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryEditEvent {
    Edit { id: String, text: String, updated_at: String },
    Type(String),
    Cancel,
    ListRefreshed(Vec<MemoryRow>),
    SaveRequested,
    Saved { updated_at: String },
    SaveFailed { error: String },
    Conflicted(ServerMemory),
    UseServer,
    Retry,
    ToastCleared,
}

impl MemoryEditState {
    pub fn can_save(&self) -> bool {
        let draft = self.draft.trim();
        !self.saving && !self.editing.is_empty() && !draft.is_empty() && draft.encode_utf16().count() <= MEMORY_DRAFT_MAX && draft != self.original
    }

    fn start_save(&mut self) {
        self.saving = true;
        self.conflict = None;
        self.error.clear();
        self.toast.clear();
    }
}

pub fn reduce(state: &MemoryEditState, event: &MemoryEditEvent) -> MemoryEditState {
    reduce_in("ko", state, event)
}

pub fn reduce_in(language: &str, state: &MemoryEditState, event: &MemoryEditEvent) -> MemoryEditState {
    let mut next = state.clone();
    match event {
        MemoryEditEvent::Edit { id, text, updated_at } => {
            next.editing = id.clone();
            next.draft = text.clone();
            next.original = text.clone();
            next.original_updated_at = updated_at.clone();
            next.saving = false;
            next.conflict = None;
            next.error.clear();
            next.toast.clear();
        }
        MemoryEditEvent::Type(value) => next.draft = value.clone(),
        MemoryEditEvent::Cancel => {
            next.editing.clear();
            next.saving = false;
            next.conflict = None;
            next.error.clear();
        }
        MemoryEditEvent::ListRefreshed(rows) => {
            let editing = next.editing.clone();
            let previous = next.items.iter().find(|row| row.id == editing).cloned();
            let mut merged = Vec::with_capacity(rows.len() + 1);
            let mut kept = false;
            for row in rows {
                if !editing.is_empty() && row.id == editing {
                    if let Some(previous) = &previous {
                        merged.push(previous.clone());
                        kept = true;
                        continue;
                    }
                }
                merged.push(row.clone());
            }
            if !kept && !editing.is_empty() {
                if let Some(previous) = previous {
                    merged.push(previous);
                }
            }
            next.items = merged;
        }
        MemoryEditEvent::SaveRequested => {
            if next.can_save() {
                next.start_save();
            }
        }
        MemoryEditEvent::Saved { updated_at } => {
            next.saving = false;
            if updated_at.is_empty() {
                next.error = failed_text_in(language, "my.failed.memoryUpdate");
            } else {
                next.editing.clear();
                next.original = next.draft.clone();
                next.original_updated_at = updated_at.clone();
                next.conflict = None;
                next.error.clear();
                next.toast = catalog_text(language, "memories.saved", &[]);
            }
        }
        MemoryEditEvent::SaveFailed { error } => {
            next.saving = false;
            next.error = error.clone();
        }
        MemoryEditEvent::Conflicted(server) => {
            next.saving = false;
            next.conflict = Some(server.clone());
            next.error.clear();
        }
        MemoryEditEvent::UseServer => {
            if let Some(server) = &state.conflict {
                next.draft = server.text.clone();
                next.original = server.text.clone();
                next.original_updated_at = server.updated_at.clone();
                next.conflict = None;
            }
        }
        MemoryEditEvent::Retry => {
            let retryable =
                state.conflict.is_some() && !state.saving && !state.draft.trim().is_empty() && state.draft.trim().encode_utf16().count() <= MEMORY_DRAFT_MAX;
            if retryable {
                if let Some(server) = &state.conflict {
                    next.original_updated_at = server.updated_at.clone();
                }
                next.start_save();
            }
        }
        MemoryEditEvent::ToastCleared => next.toast.clear(),
    }
    next
}
