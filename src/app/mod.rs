pub mod cache;
pub mod crash;
pub mod diagnostics;
pub mod drafts;
pub mod flow;
pub mod intents;
pub mod keeping;
pub mod kept_views;
#[cfg(test)]
pub mod kit;
pub mod library;
#[cfg(test)]
mod native_access_tests;
#[cfg(test)]
mod native_tests;
#[cfg(test)]
mod native_upload_tests;
pub mod outgoing;
#[cfg(test)]
mod outgoing_tests;
#[cfg(test)]
pub mod parity;
pub mod replies;
#[cfg(test)]
mod route_tests;
pub mod runtime;
pub mod sent;
pub mod seq;
#[cfg(test)]
mod server_paths;
pub mod shape;
pub mod steps;
#[cfg(test)]
mod stream_tests;
pub mod task;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transfer_tests;
#[cfg(test)]
pub mod world;

use crate::shared::infra::secret::Sessions;
use exact_runner::{Changed, Store};

use crate::app::crash::Crash;
use crate::app::diagnostics::Startup;
use crate::features::auth::Auth;
use crate::features::billing::Billing;
use crate::features::bots::Bots;
use crate::features::chat::Chat;
use crate::features::code::Desk;
use crate::shared::infra::expo::Expo;
use crate::shared::infra::gate::RequiredGate;
use crate::shared::infra::route::Route;
use crate::shared::infra::update::UpdateGate;
use crate::shared::utils::time::{Zone, KOREA, MAX_OFFSET_MIN};
use crate::shared::utils::version::DEFAULT_APP_VERSION;
use library::Library;

pub const ZONE_TOPIC: &str = "pushbot:zone";
pub const UPDATE_TOPIC: &str = "pushbot:update";
pub const UPLOAD_TOPIC: &str = "pushbot:upload";
pub const GATE_TOPIC: &str = "pushbot:gate";

pub struct ConnectionGrant {
    pub user_id: String,
    pub service: String,
    pub origin: String,
    pub seq: u64,
}

pub struct App {
    pub auth: Auth,
    pub bots: Bots,
    pub billing: Billing,
    pub chat: Chat,
    pub code: Desk,
    pub expo: Expo,
    pub zone: Zone,
    pub library: Library,
    pub user_id: String,
    pub version: String,
    pub language: String,
    pub time_zone: String,
    pub build: String,
    pub startup: Startup,
    pub crash: Crash,
    pub update: UpdateGate,
    pub gate: RequiredGate,
    pub notion_search_seq: u64,
    pub notion_importing: Vec<(String, f64)>,
    pub connection_grant: Option<ConnectionGrant>,
    pub connection_grant_seq: u64,
    pub code_key_saved: bool,
    pub ai_transfer_off_at: f64,
    pub logs: Vec<String>,
    pub web: bool,
    pub route: Route,
}

impl App {
    pub fn take_user(&mut self, store: &Store) {
        if self.user_id.is_empty() {
            self.user_id = Sessions::load(store).map(|session| session.user_id).unwrap_or_default();
        }
    }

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
            user_id: String::new(),
            version: DEFAULT_APP_VERSION.into(),
            language: "en".into(),
            time_zone: String::new(),
            build: String::new(),
            startup: Startup::default(),
            crash: Crash::default(),
            update: UpdateGate::default(),
            gate: RequiredGate::default(),
            notion_search_seq: 0,
            notion_importing: Vec::new(),
            connection_grant: None,
            connection_grant_seq: 0,
            code_key_saved: false,
            ai_transfer_off_at: 0.0,
            logs: Vec::new(),
            web: cfg!(target_arch = "wasm32"),
            route: Route::default(),
        }
    }

    pub fn routed(mut self, short_origin: &str) -> App {
        self.route = Route::new(short_origin);
        self
    }

    pub fn log(&mut self, line: impl Into<String>) {
        self.logs.push(line.into());
    }

    pub fn set_client_version(&mut self, version: &str) {
        if version.is_empty() || self.version == version {
            return;
        }
        self.version = version.into();
        self.auth.refresher.set_client_version(version);
        crash::set_version(&self.version, &self.build);
    }

    pub fn set_language(&mut self, language: &str) {
        let language = language.trim();
        let normalized = if language.get(..2).is_some_and(|prefix| prefix.eq_ignore_ascii_case("ko")) {
            "ko"
        } else {
            "en"
        };
        self.language = normalized.into();
        self.code.set_language(normalized);
        self.auth.refresher.set_language(normalized);
    }

    pub fn set_time_zone(&mut self, name: &str) {
        let name = name.trim();
        let ok = (1..=64).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '+' | '-'));
        let name = if ok { name } else { "" };
        self.time_zone = name.into();
        self.auth.refresher.set_time_zone(name);
    }

    pub fn set_build(&mut self, build: &str) {
        if !build.is_empty() {
            self.build = build.into();
            crash::set_version(&self.version, &self.build);
        }
    }

    pub fn chat(&mut self) -> &mut Chat {
        self.chat.sync(self.auth.sessions.sign_in());
        self.chat.set_language(&self.language);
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

    pub fn views(&mut self) -> &mut kept_views::Views {
        self.library.views.sync(self.auth.sessions.sign_in());
        &mut self.library.views
    }

    pub fn time_zone(&self, store: &Store) -> Zone {
        store.observe_topic(ZONE_TOPIC);
        self.zone
    }

    pub fn unwatched_time_zone(&self) -> Zone {
        self.zone
    }

    pub fn set_time_offset(&mut self, minutes: f64, changes: &Changed) -> bool {
        if !minutes.is_finite() || minutes.fract() != 0.0 || minutes.abs() > MAX_OFFSET_MIN {
            return false;
        }
        let zone = Zone::new(minutes as i32);
        if zone != self.zone {
            self.zone = zone;
            changes.topic(ZONE_TOPIC);
        }
        true
    }
}
