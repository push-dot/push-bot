mod constants;
#[cfg(test)]
mod parity;
mod sources;
#[cfg(test)]
mod tests;
mod wire;

use std::collections::HashMap;

use crate::domain::chat::ReviewLine;
use crate::domain::me::BillingLike;
use crate::domain::quick_start::{MentionGroup, QsData};

pub use sources::{shape, start, SOURCES};

#[derive(Debug, Default)]
pub struct Chat {
    sign_in: u64,
    reviews: HashMap<String, Vec<ReviewLine>>,
    changing: HashMap<String, String>,
    refused_at: HashMap<String, BillingLike>,
    drafts: HashMap<String, Vec<String>>,
    copied: HashMap<String, String>,
    quick: HashMap<String, QsData>,
    mentions: Option<(f64, Vec<MentionGroup>)>,
}

impl Chat {
    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            *self = Chat { sign_in, ..Chat::default() };
        }
    }
}
