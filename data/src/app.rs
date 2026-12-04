use exact_runner::Store;

use crate::auth::Auth;
use crate::bots::Bots;
use crate::infra::expo::Expo;

pub struct App {
    pub auth: Auth,
    pub bots: Bots,
    pub expo: Expo,
}

impl App {
    pub fn new(base: impl Into<String>, keys: impl FnMut(&Store) -> String + 'static, expo: Expo) -> App {
        App {
            auth: Auth::new(base, keys),
            bots: Bots::default(),
            expo,
        }
    }
}
