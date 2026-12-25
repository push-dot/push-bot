use exact_runner::{Store, Value};
use serde_json::Value as Json;

use super::api::{fetch, page, page_from, raw_page_from, Page};
use crate::app::cache::{self, CacheRead};
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::applications::{posting_id_of, row_of_in, Application};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{is_aborted, ApiFailure, ErrorKind};
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::links::{jobs_links, posting_links};

#[derive(Debug, Default)]
pub struct Feed {
    epoch: Option<f64>,
    items: Vec<Application>,
    cursor: Option<String>,
    total: Option<f64>,
    generation: u64,
    list: u64,
}

impl Feed {
    pub fn clear(&mut self) {
        self.generation += 1;
        self.epoch = None;
        self.items.clear();
        self.cursor = None;
        self.total = None;
        self.list += 1;
    }

    fn append(&mut self, page: Page) {
        let fresh: Vec<Application> = page.items.into_iter().filter(|a| !self.items.iter().any(|s| s.id == a.id)).collect();
        self.items.extend(fresh);
        self.cursor = page.next_cursor;
        self.total = page.total;
    }

    fn view(&self, language: &str, epoch: f64) -> shapes::ApplicationsView {
        let jobs = jobs_links();
        shapes::ApplicationsView {
            epoch,
            rows: self.items.iter().map(|a| item(language, a)).collect(),
            total: self.total.unwrap_or(self.items.len() as f64),
            has_more: self.cursor.is_some(),
            jobs_app_url: jobs.app,
            jobs_web_url: jobs.web,
            updated_at: String::new(),
        }
    }
}

fn item(language: &str, a: &Application) -> shapes::ApplicationItem {
    let posting_id = posting_id_of(a);
    let (app_url, web_url) = if posting_id.is_empty() {
        (String::new(), String::new())
    } else {
        let links = posting_links(&posting_id);
        (links.app, links.web)
    };
    let row = row_of_in(language, a);
    shapes::ApplicationItem {
        id: row.id,
        source_url: row.source_url,
        initial: row.initial,
        brand: row.brand,
        title: row.title,
        meta: row.meta,
        badge: row.badge,
        solid: row.solid,
        label: row.label,
        app_url,
        web_url,
    }
}

fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

pub struct Load {
    epoch: f64,
    started: u64,
    wanted: usize,
    pages: Vec<Page>,
    next: Option<String>,
    count: usize,
    cache: CacheRead,
    cache_started: bool,
    cache_ready: bool,
    failure: Option<ApiFailure>,
    pending: Option<shapes::ApplicationsView>,
    raw_pages: Vec<Json>,
}

impl Load {
    pub fn new(epoch: f64) -> Load {
        Load {
            epoch,
            started: 0,
            wanted: 0,
            pages: vec![],
            next: None,
            count: 0,
            cache: CacheRead::default(),
            cache_started: false,
            cache_ready: false,
            failure: None,
            pending: None,
            raw_pages: vec![],
        }
    }

    fn start(&mut self, language: &str, feed: &Feed) -> Next {
        if feed.epoch == Some(self.epoch) {
            return answer(feed.view(language, self.epoch));
        }
        self.started = feed.generation;
        self.wanted = feed.items.len();
        self.pages.clear();
        self.raw_pages.clear();
        fetch(None)
    }

    fn cached_or(&self, failure: ApiFailure, app: &App, store: &Store) -> Next {
        if let Some(entry) = self.cache.entry_for(&app.user_id, cache::APPLICATIONS, "").cloned() {
            let mut cached = Feed::default();
            for body in entry.view.as_array().into_iter().flatten() {
                if let Some(page) = page(body) {
                    cached.append(page);
                }
            }
            let mut view = cached.view(&app.language, self.epoch);
            view.updated_at = cache::updated_line_in(&app.language, entry.saved_at, app.time_zone(store));
            return answer(view);
        }
        Next::Done(Reply::Answer(Err(failure)))
    }
}

impl Flow for Load {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            let _ = app.library();
            if app.user_id.is_empty() {
                let language = app.language.clone();
                let feed = &mut app.library().applications;
                return self.start(&language, feed);
            }
            self.cache_started = true;
            return Next::Need(self.cache.start(app));
        }
        if let Some(pending) = self.pending.take() {
            if let Some(need) = self.cache.next_write(app.auth.sessions.sign_in()) {
                self.pending = Some(pending);
                return Next::Need(need);
            }
            return answer(pending);
        }
        if self.cache_started && !self.cache_ready {
            if let Some(need) = self.cache.advance(app, now, &got) {
                return Next::Need(need);
            }
            self.cache_ready = true;
            if let Some(failure) = self.failure.take() {
                return self.cached_or(failure, app, store);
            }
            let language = app.language.clone();
            let feed = &mut app.library().applications;
            return self.start(&language, feed);
        }
        let (raw, page) = match raw_page_from(got) {
            Ok(pair) => pair,
            Err(failure) => {
                if matches!(failure.kind, ErrorKind::Unauthorized | ErrorKind::Forbidden) || is_aborted(&failure) {
                    return Next::Done(Reply::Answer(Err(failure)));
                }
                if app.user_id.is_empty() && Sessions::load(store).is_none() {
                    return Next::Done(Reply::Answer(Err(failure)));
                }
                self.failure = Some(failure);
                self.cache_started = true;
                self.cache_ready = false;
                return Next::Need(self.cache.start(app));
            }
        };
        let language = app.language.clone();
        let feed = &mut app.library().applications;
        let stuck = !self.pages.is_empty() && (page.items.is_empty() || page.next_cursor == self.next);
        self.next = if stuck { None } else { page.next_cursor.clone() };
        self.count = if self.pages.is_empty() {
            page.items.len()
        } else {
            self.count + page.items.len()
        };
        self.pages.push(page);
        self.raw_pages.push(raw);
        if let Some(next) = self.next.clone().filter(|_| self.count < self.wanted) {
            return fetch(Some(&next));
        }
        if self.started != feed.generation {
            return self.start(&language, feed);
        }
        feed.items.clear();
        for page in self.pages.drain(..) {
            feed.append(page);
        }
        feed.list += 1;
        feed.epoch = Some(self.epoch);
        let mut view = feed.view(&language, self.epoch);
        view.updated_at = String::new();
        let raw = Json::Array(self.raw_pages.clone());
        if let Some(need) = self.cache.save(cache::APPLICATIONS, "", raw, now, app) {
            self.pending = Some(view);
            return Next::Need(need);
        }
        answer(view)
    }
}

pub struct More {
    epoch: f64,
    started: u64,
}

impl More {
    pub fn new(epoch: f64) -> More {
        More { epoch, started: 0 }
    }
}

impl Flow for More {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let feed = &mut app.library().applications;
        if got == Got::Start {
            let Some(cursor) = feed.cursor.clone().filter(|_| feed.epoch == Some(self.epoch)) else {
                return answer(shapes::DoneHome { ok: true });
            };
            self.started = feed.list;
            return fetch(Some(&cursor));
        }
        match page_from(got) {
            Err(_) => answer(shapes::DoneHome { ok: false }),
            Ok(page) => {
                if self.started == feed.list {
                    feed.append(page);
                }
                answer(shapes::DoneHome { ok: true })
            }
        }
    }
}

pub const SOURCES: [&str; 2] = ["applications", "moreApplications"];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let epoch = args.first().and_then(Value::as_number).unwrap_or_default();
    Some(match source {
        "applications" => Box::new(Load::new(epoch)),
        "moreApplications" => Box::new(More::new(epoch)),
        _ => return None,
    })
}
