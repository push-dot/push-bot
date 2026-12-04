pub mod constants;
pub mod entry;
pub mod flow;
pub mod push_devices;
pub mod refresher;
pub mod task;
#[cfg(test)]
pub mod world;

use entry::Entry;
use push_devices::PushDevices;
use refresher::Refresher;

use crate::infra::secret::Sessions;

pub struct Auth {
    pub sessions: Sessions,
    pub refresher: Refresher,
    pub entry: Entry,
    pub push: PushDevices,
    pub base: String,
    keys: Box<dyn FnMut() -> String>,
}

impl Auth {
    pub fn new(base: impl Into<String>, keys: impl FnMut() -> String + 'static) -> Auth {
        Auth {
            sessions: Sessions::default(),
            refresher: Refresher::default(),
            entry: Entry::default(),
            push: PushDevices::default(),
            base: base.into(),
            keys: Box::new(keys),
        }
    }

    pub fn key(&mut self) -> String {
        (self.keys)()
    }
}
