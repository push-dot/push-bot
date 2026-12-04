pub mod constants;
pub mod entry;
pub mod push_devices;
pub mod refresher;
pub mod sources;

use entry::Entry;
use push_devices::PushDevices;
use refresher::Refresher;

use exact_runner::Store;

use crate::infra::secret::Sessions;

pub struct Auth {
    pub sessions: Sessions,
    pub refresher: Refresher,
    pub entry: Entry,
    pub push: PushDevices,
    pub base: String,
    keys: Box<dyn FnMut(&Store) -> String + Send>,
}

impl Auth {
    pub fn new(base: impl Into<String>, keys: impl FnMut(&Store) -> String + Send + 'static) -> Auth {
        Auth {
            sessions: Sessions::default(),
            refresher: Refresher::default(),
            entry: Entry::default(),
            push: PushDevices::default(),
            base: base.into(),
            keys: Box::new(keys),
        }
    }

    pub fn key(&mut self, store: &Store) -> String {
        (self.keys)(store)
    }
}
