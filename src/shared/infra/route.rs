use exact_runner::{FailureKind, Outcome};

use super::http::{base_url, json_of, Method};

pub const PROVED_MS: f64 = 600_000.0;
pub const DOWN_MS: f64 = 300_000.0;
pub const CONNECT_MS: u32 = 2_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Way {
    Short,
    #[default]
    Present,
}

#[derive(Debug, Default)]
pub struct Route {
    short: String,
    proved_until: f64,
    down_until: f64,
}

fn is_upload(method: Method, path: &str) -> bool {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    method == Method::Post
        && matches!(
            parts.as_slice(),
            ["sources"] | ["uploads", "images"] | ["code", "attachments"] | ["conversations", _, "attachments"]
        )
}

pub fn failed(outcome: &Outcome) -> bool {
    match outcome {
        Outcome::Failed { kind, .. } => matches!(kind, FailureKind::Network | FailureKind::Timeout),
        Outcome::Response(response) => matches!(response.status, 502..=504) || (response.status == 429 && json_of(&response.body).is_none()),
        _ => false,
    }
}

impl Route {
    pub fn new(origin: &str) -> Route {
        Route {
            short: if origin.is_empty() { String::new() } else { base_url(origin) },
            ..Route::default()
        }
    }

    pub fn way(&self, method: Method, path: &str, slow: bool, now: f64) -> Way {
        if self.short.is_empty() || now < self.down_until || is_upload(method, path) {
            Way::Present
        } else if (method == Method::Get && !slow) || now < self.proved_until {
            Way::Short
        } else {
            Way::Present
        }
    }

    pub fn base(&self, way: Way, present: &str) -> String {
        match way {
            Way::Short => self.short.clone(),
            Way::Present => present.into(),
        }
    }

    pub fn took_short(&self, url: &str) -> bool {
        !self.short.is_empty() && url.strip_prefix(&self.short).is_some_and(|rest| rest.starts_with('/'))
    }

    pub fn good(&mut self, now: f64) {
        self.proved_until = now + PROVED_MS;
    }

    pub fn bad(&mut self, now: f64) {
        self.down_until = now + DOWN_MS;
        self.proved_until = 0.0;
    }
}
