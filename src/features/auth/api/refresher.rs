use std::collections::HashSet;

use exact_runner::{Outcome, Request, Store};
use serde_json::json;

use crate::features::auth::constants::{REFRESH_FAILED, REFRESH_MAX_BYTES, REFRESH_PATH};
use crate::shared::api::errors::{failure_from, malformed_failure, network_failure, ApiFailure, ErrorKind};
use crate::shared::api::session::{is_access_expiring, parse_grant, session_from_grant, SessionGrant};
use crate::shared::infra::constants::{
    ACCEPT_HEADER, ACCEPT_LANGUAGE_HEADER, CLIENT_VERSION_HEADER, CONTENT_TYPE_HEADER, JSON_TYPE, NETWORK_ERROR_MESSAGE, TIME_ZONE_HEADER,
};
use crate::shared::infra::http::{json_of, url_of};
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::version::DEFAULT_APP_VERSION;

pub type Waiter = u64;

#[allow(clippy::large_enum_variant, reason = "made and read once per request, so a box would only add an allocation")]
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Now(bool),
    Start(u64, Request),
    Wait,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Landed {
    pub renewed: bool,
    pub waiters: Vec<Waiter>,
    pub failure: Option<ApiFailure>,
}

#[derive(Debug, Default)]
struct Generation {
    sign_in: u64,
    rotated: HashSet<String>,
    in_flight: Option<u64>,
    frozen: bool,
}

#[derive(Debug)]
struct Flight {
    id: u64,
    sign_in: u64,
    refresh_token: String,
    access_token: String,
    waiters: Vec<Waiter>,
}

#[derive(Debug, Default)]
pub struct Refresher {
    generation: Generation,
    flights: Vec<Flight>,
    next: u64,
    client_version: Option<String>,
    language: Option<String>,
    time_zone: Option<String>,
}

impl Refresher {
    pub fn set_client_version(&mut self, version: &str) {
        self.client_version = Some(version.into());
    }

    pub fn set_language(&mut self, language: &str) {
        self.language = Some(language.into());
    }

    pub fn set_time_zone(&mut self, name: &str) {
        self.time_zone = Some(name.into());
    }

    fn client_version(&self) -> &str {
        self.client_version.as_deref().unwrap_or(DEFAULT_APP_VERSION)
    }

    fn language(&self) -> &str {
        self.language.as_deref().unwrap_or("en")
    }

    fn time_zone(&self) -> &str {
        self.time_zone.as_deref().unwrap_or("")
    }
}

pub fn exchange_request(base: &str, refresh_token: &str, version: &str, language: &str, time_zone: &str) -> Request {
    let mut headers = vec![
        (ACCEPT_HEADER.into(), JSON_TYPE.into()),
        (CONTENT_TYPE_HEADER.into(), JSON_TYPE.into()),
        (CLIENT_VERSION_HEADER.into(), version.into()),
        (ACCEPT_LANGUAGE_HEADER.into(), language.into()),
    ];
    if !time_zone.is_empty() {
        headers.push((TIME_ZONE_HEADER.into(), time_zone.into()));
    }
    let request = Request {
        method: "POST".into(),
        headers,
        body: json!({ "refreshToken": refresh_token }).to_string().into_bytes(),
        ..Request::get(&url_of(base, REFRESH_PATH, &[]))
    };
    request.independent_http(REFRESH_MAX_BYTES)
}

pub fn exchange_reply(outcome: Outcome) -> Result<SessionGrant, ApiFailure> {
    let response = match outcome {
        Outcome::Response(response) => response,
        Outcome::Failed { message, .. } if !message.is_empty() => return Err(network_failure(&message)),
        _ => return Err(network_failure(NETWORK_ERROR_MESSAGE)),
    };
    let body = json_of(&response.body);
    if !(200..300).contains(&response.status) {
        return Err(failure_from(response.status, body.as_ref(), REFRESH_FAILED));
    }
    body.as_ref()
        .and_then(|b| b.get("data"))
        .and_then(parse_grant)
        .ok_or_else(|| malformed_failure(response.status))
}

fn is_session_refusal(failure: &ApiFailure) -> bool {
    matches!(failure.kind, ErrorKind::Unauthorized | ErrorKind::Invalid)
}

impl Refresher {
    fn sync(&mut self, sessions: &Sessions) {
        if self.generation.sign_in != sessions.sign_in() {
            self.generation = Generation {
                sign_in: sessions.sign_in(),
                ..Generation::default()
            };
        }
    }

    fn join(&mut self, flight: u64, waiter: Waiter) {
        self.flights.iter_mut().filter(|f| f.id == flight).for_each(|f| f.waiters.push(waiter));
    }

    pub fn refresh(&mut self, store: &Store, sessions: &Sessions, base: &str, sent: Option<&str>, waiter: Waiter) -> Ask {
        self.sync(sessions);
        let (Some(current), Some(sent)) = (Sessions::load(store), sent) else {
            return Ask::Now(false);
        };
        if current.access_token != sent {
            return Ask::Now(self.generation.rotated.contains(sent));
        }
        if let Some(flight) = self.generation.in_flight {
            self.join(flight, waiter);
            return Ask::Wait;
        }
        if self.generation.frozen {
            return Ask::Now(false);
        }
        let id = self.next;
        self.next += 1;
        self.generation.in_flight = Some(id);
        self.flights.push(Flight {
            id,
            sign_in: self.generation.sign_in,
            refresh_token: current.refresh_token.clone(),
            access_token: current.access_token,
            waiters: vec![waiter],
        });
        Ask::Start(
            id,
            exchange_request(base, &current.refresh_token, self.client_version(), self.language(), self.time_zone()),
        )
    }

    pub fn fresh(&mut self, store: &Store, sessions: &Sessions, base: &str, now: f64, renew: bool, waiter: Waiter) -> Ask {
        match Sessions::load(store) {
            Some(session) if renew || is_access_expiring(&session, now) => self.refresh(store, sessions, base, Some(&session.access_token), waiter),
            _ => Ask::Now(false),
        }
    }

    pub fn freeze(&mut self, sessions: &Sessions, waiter: Waiter) -> bool {
        self.sync(sessions);
        self.generation.frozen = true;
        match self.generation.in_flight {
            Some(flight) => {
                self.join(flight, waiter);
                false
            }
            None => true,
        }
    }

    pub fn abandon(&mut self, flight: u64, owner: Waiter) -> Vec<Waiter> {
        if self.generation.in_flight == Some(flight) {
            self.generation.in_flight = None;
        }
        let Some(index) = self.flights.iter().position(|f| f.id == flight) else {
            return vec![];
        };
        self.flights.remove(index).waiters.into_iter().filter(|w| *w != owner).collect()
    }

    pub fn thaw(&mut self, sessions: &Sessions) {
        self.sync(sessions);
        self.generation.frozen = false;
    }

    pub fn leave(&mut self, waiter: Waiter) {
        self.flights.iter_mut().for_each(|f| f.waiters.retain(|w| *w != waiter));
    }

    pub fn landed(&mut self, store: &mut Store, sessions: &mut Sessions, flight: u64, outcome: Outcome, now: f64) -> Landed {
        let Some(index) = self.flights.iter().position(|f| f.id == flight) else {
            return Landed {
                renewed: false,
                waiters: vec![],
                failure: None,
            };
        };
        let flight = self.flights.remove(index);
        self.sync(sessions);
        let own = &mut self.generation;
        if own.in_flight == Some(flight.id) {
            own.in_flight = None;
        }
        let same_sign_in = own.sign_in == flight.sign_in;
        let stored = Sessions::read(store).map(|s| s.is_some_and(|s| s.refresh_token == flight.refresh_token));
        let still_current = same_sign_in && stored == Ok(true);
        let mut failure = None;
        let renewed = match exchange_reply(outcome) {
            Ok(grant) if same_sign_in && stored != Ok(false) => {
                own.rotated.insert(flight.access_token);
                sessions.renew(store, session_from_grant(&grant, now)).is_ok()
            }
            Ok(_) => false,
            Err(refused) => {
                if is_session_refusal(&refused) && still_current {
                    let _ = sessions.clear(store);
                    if refused.kind == ErrorKind::Unauthorized {
                        failure = Some(refused);
                    }
                }
                false
            }
        };
        Landed {
            renewed,
            waiters: flight.waiters,
            failure,
        }
    }
}

pub fn access_token(store: &Store) -> Option<String> {
    Sessions::load(store).map(|s| s.access_token)
}
