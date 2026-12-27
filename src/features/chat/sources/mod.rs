mod attach;
mod card;
#[cfg(test)]
mod chip_tests;
mod clipboard;
mod core;
#[cfg(test)]
mod gap_tests;
mod kept;
#[cfg(test)]
mod leaving_tests;
mod owned;
#[cfg(test)]
mod parity;
mod session;
#[cfg(test)]
mod session_tests;
mod sources;
mod sweep;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod tests;
mod thread;
mod vault;
#[cfg(test)]
mod vault_tests;
mod view;

pub(crate) use view::{block as block_shape, line as line_shape};

use std::collections::HashMap;

use crate::features::chat::ReviewLine;
use crate::features::chat::{MentionGroup, QsData};
use crate::features::my::BillingLike;
pub use session::{Outgoing, SendDiag};

pub fn forgetting(bot: String, delete: crate::app::steps::Steps) -> Box<dyn crate::app::flow::Flow> {
    owned::boxed(kept::ForgetBot::new(bot, delete))
}
pub use sources::{shape, SOURCES};
pub use thread::{keep_upload, take_aborted_uploads, upload_landed, upload_leaving, Upload};

pub fn start(
    app: &mut crate::app::App,
    store: &mut exact_runner::Store,
    source: &str,
    args: &[exact_runner::Value],
) -> Option<Result<crate::app::runtime::Start, exact_runner::DataError>> {
    sources::start(app, store, source, args).map(|started| started.map(Into::into))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Copied {
    Reading(u64),
    Read(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mentionable {
    Reading { at: f64, id: u64 },
    Ready { at: f64, groups: Vec<MentionGroup> },
    Failed { id: u64 },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileLine {
    pub sign: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilePreview {
    pub text: String,
    pub lines: Vec<FileLine>,
}

#[derive(Debug, Default)]
pub struct Chat {
    sign_in: u64,
    reviews: HashMap<String, Vec<ReviewLine>>,
    file_previews: HashMap<String, FilePreview>,
    changing: HashMap<String, String>,
    refused_at: HashMap<String, BillingLike>,
    drafts: HashMap<String, Vec<String>>,
    copied: HashMap<String, Copied>,
    quick: HashMap<String, QsData>,
    quick_views: HashMap<String, crate::shapes::QuickView>,
    quick_ready: HashMap<String, Outgoing>,
    bot_names: HashMap<String, String>,
    mentions: Option<Mentionable>,
    reads: u64,
    sessions: session::Sessions,
    kept: kept::ChatKept,
    leaving: Option<Upload>,
    uploads: HashMap<u64, Upload>,
    aborted: Vec<u64>,
}

impl Chat {
    pub fn set_language(&mut self, language: &str) {
        self.sessions.set_language(language);
    }

    pub fn read_settled(&self, read: u64) -> bool {
        let mentions = matches!(self.mentions, Some(Mentionable::Reading { id, .. }) if id == read);
        !mentions && !self.copied.values().any(|c| *c == Copied::Reading(read))
    }

    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            let sessions = std::mem::take(&mut self.sessions).forgotten();
            let mut aborted = std::mem::take(&mut self.aborted);
            aborted.extend(self.uploads.keys());
            *self = Chat {
                sign_in,
                sessions,
                aborted,
                reads: self.reads,
                ..Chat::default()
            };
        }
    }

    pub(crate) fn remember_bot(&mut self, id: &str, name: &str) {
        if !id.is_empty() && !name.is_empty() {
            self.bot_names.insert(id.into(), name.into());
        }
    }

    pub(crate) fn bot_name(&self, id: &str) -> Option<&str> {
        self.bot_names.get(id).map(String::as_str)
    }
}
