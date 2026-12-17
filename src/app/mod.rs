pub mod flow;
#[cfg(test)]
pub mod kit;
pub mod library;
#[cfg(test)]
pub mod parity;
pub mod runtime;
pub mod seq;
pub mod steps;
#[cfg(test)]
mod stream_tests;
pub mod task;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub mod world;

use exact_runner::{Native, Store};

use crate::features::auth::Auth;
use crate::features::billing::Billing;
use crate::features::bots::Bots;
use crate::features::chat::Chat;
use crate::features::code::Desk;
use crate::shared::infra::expo::Expo;
use crate::shared::utils::time::{Zone, KOREA, MAX_OFFSET_MIN};
use library::Library;

pub const ZONE_TOPIC: &str = "pushbot:zone";

pub struct App {
    pub auth: Auth,
    pub bots: Bots,
    pub billing: Billing,
    pub chat: Chat,
    pub code: Desk,
    pub expo: Expo,
    pub zone: Zone,
    pub library: Library,
}

impl App {
    pub fn new(base: impl Into<String>, keys: impl FnMut(&Store) -> String + Send + 'static, expo: Expo) -> App {
        App {
            auth: Auth::new(base, keys),
            bots: Bots::default(),
            billing: Billing::default(),
            chat: Chat::default(),
            code: Desk::default(),
            expo,
            zone: KOREA,
            library: Library::default(),
        }
    }

    pub fn chat(&mut self) -> &mut Chat {
        self.chat.sync(self.auth.sessions.sign_in());
        &mut self.chat
    }

    pub fn code(&mut self) -> &mut Desk {
        self.code.sync(self.auth.sessions.sign_in());
        &mut self.code
    }

    pub fn library(&mut self) -> &mut Library {
        self.library.sync(self.auth.sessions.sign_in());
        &mut self.library
    }

    pub fn time_zone(&self, store: &Store) -> Zone {
        store.observe_topic(ZONE_TOPIC);
        self.zone
    }

    pub fn set_time_offset(&mut self, minutes: f64, native: &Native) -> bool {
        if !minutes.is_finite() || minutes.fract() != 0.0 || minutes.abs() > MAX_OFFSET_MIN {
            return false;
        }
        let zone = Zone::new(minutes as i32);
        if zone != self.zone {
            self.zone = zone;
            native.changed(ZONE_TOPIC);
        }
        true
    }
}
