use crate::features::my::ago_text;
use crate::features::my::api::GoogleIntegrationWire;
use crate::shared::utils::time::Zone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoogleLinkState {
    Connected,
    Disconnected,
    Reauth,
    Unknown,
}

impl GoogleLinkState {
    pub fn as_str(self) -> &'static str {
        match self {
            GoogleLinkState::Connected => "connected",
            GoogleLinkState::Disconnected => "disconnected",
            GoogleLinkState::Reauth => "reauth",
            GoogleLinkState::Unknown => "unknown",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            GoogleLinkState::Connected => "연결됨",
            GoogleLinkState::Disconnected => "연결 안 됨",
            GoogleLinkState::Reauth => "다시 연결 필요",
            GoogleLinkState::Unknown => "확인할 수 없어요",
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
    if wire.connected && gmail == GoogleLinkState::Connected && calendar == GoogleLinkState::Connected {
        return GoogleLinkState::Connected;
    }
    GoogleLinkState::Disconnected
}

pub fn google_synced_text(last_synced_at: Option<&str>, now: f64, zone: Zone) -> String {
    match last_synced_at.filter(|at| !at.is_empty()) {
        Some(at) => format!("마지막 동기화 {}", ago_text(at, now, zone)),
        None => String::new(),
    }
}
