use crate::app::cache::Refusals;
use crate::features::materials::{Feed, Stage};

#[derive(Debug, Default)]
pub struct Library {
    sign_in: u64,
    cache_clear_pending: bool,
    pub refusals: Refusals,
    pub materials: Feed,
    pub stage: Stage,
    pub applications: crate::features::applications::Feed,
    pub files: crate::features::files::Shared,
}

impl Library {
    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            self.sign_in = sign_in;
            self.cache_clear_pending = true;
            self.materials.clear();
            self.stage.clear();
            self.applications.clear();
        }
    }

    pub fn take_cache_clear(&mut self) -> bool {
        std::mem::take(&mut self.cache_clear_pending)
    }
}
