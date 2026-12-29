use crate::features::my::ago_text_in;
use crate::features::my::api::GoogleIntegrationWire;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::time::Zone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoogleLinkState {
    Connected,
    CalendarOnly,
    GmailOnly,
    Disconnected,
    Reauth,
    Unknown,
}

impl GoogleLinkState {
    pub fn as_str(self) -> &'static str {
        match self {
            GoogleLinkState::Connected => "connected",
            GoogleLinkState::CalendarOnly => "calendarOnly",
            GoogleLinkState::GmailOnly => "gmailOnly",
            GoogleLinkState::Disconnected => "disconnected",
            GoogleLinkState::Reauth => "reauth",
            GoogleLinkState::Unknown => "unknown",
        }
    }

    #[cfg(test)]
    pub fn text(self) -> String {
        self.text_in("ko")
    }

    pub fn text_in(self, language: &str) -> String {
        match self {
            GoogleLinkState::Connected => catalog_text(language, "common.connected", &[]),
            GoogleLinkState::CalendarOnly => catalog_text(language, "connections.calendarOnly", &[]),
            GoogleLinkState::GmailOnly => catalog_text(language, "connections.gmailOnly", &[]),
            GoogleLinkState::Disconnected => catalog_text(language, "common.notConnected", &[]),
            GoogleLinkState::Reauth => catalog_text(language, "connections.reauthShort", &[]),
            GoogleLinkState::Unknown => catalog_text(language, "connections.unknown", &[]),
        }
    }
}

pub fn google_link_state(status: &str) -> GoogleLinkState {
    match status {
        "CONNECTED" => GoogleLinkState::Connected,
        "DISCONNECTED" | "DISABLED" => GoogleLinkState::Disconnected,
        "NEEDS_REAUTH" => GoogleLinkState::Reauth,
        _ => GoogleLinkState::Unknown,
    }
}

pub fn google_connection_state(wire: &GoogleIntegrationWire) -> GoogleLinkState {
    let gmail = google_link_state(&wire.gmail_status);
    let calendar = google_link_state(&wire.calendar_status);
    if wire.needs_reauth || gmail == GoogleLinkState::Reauth || calendar == GoogleLinkState::Reauth {
        return GoogleLinkState::Reauth;
    }
    if gmail == GoogleLinkState::Unknown || calendar == GoogleLinkState::Unknown {
        return GoogleLinkState::Unknown;
    }
    if wire.gmail_status == "DISABLED" {
        return calendar;
    }
    if wire.connected {
        return match (gmail, calendar) {
            (GoogleLinkState::Connected, GoogleLinkState::Connected) => GoogleLinkState::Connected,
            (GoogleLinkState::Connected, GoogleLinkState::Disconnected) => GoogleLinkState::GmailOnly,
            (GoogleLinkState::Disconnected, GoogleLinkState::Connected) => GoogleLinkState::CalendarOnly,
            _ => GoogleLinkState::Disconnected,
        };
    }
    GoogleLinkState::Disconnected
}

#[cfg(test)]
pub fn google_synced_text(last_synced_at: Option<&str>, now: f64, zone: Zone) -> String {
    google_synced_text_in("ko", last_synced_at, now, zone)
}

pub fn google_synced_text_in(language: &str, last_synced_at: Option<&str>, now: f64, zone: Zone) -> String {
    match last_synced_at.filter(|at| !at.is_empty()) {
        Some(at) => catalog_text(language, "connections.lastSync", &[("ago", &ago_text_in(language, at, now, zone))]),
        None => String::new(),
    }
}
