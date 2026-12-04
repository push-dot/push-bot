use exact_runner::Store;

use super::constants::PAGE_SIZE;
use super::wire::{page as page_of, Page};
use crate::app::App;
use crate::features::applications::{posting_id_of, row_of, Application};
use crate::domain::errors::malformed_failure;
use crate::domain::links::{jobs_links, posting_links};
use crate::infra::flow::{Flow, Got, Need, Next, Reply};
use crate::infra::http::{envelope, Method, Options};
use crate::shapes::{self, ContractValue};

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

    fn view(&self, epoch: f64) -> shapes::ApplicationsView {
        let jobs = jobs_links();
        shapes::ApplicationsView {
            epoch,
            rows: self.items.iter().map(item).collect(),
            total: self.total.unwrap_or(self.items.len() as f64),
            has_more: self.cursor.is_some(),
            jobs_app_url: jobs.app,
            jobs_web_url: jobs.web,
        }
    }
}

fn item(a: &Application) -> shapes::ApplicationItem {
    let posting_id = posting_id_of(a);
    let (app_url, web_url) = if posting_id.is_empty() {
        (String::new(), String::new())
    } else {
        let links = posting_links(&posting_id);
        (links.app, links.web)
    };
    let row = row_of(a);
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

fn fetch(cursor: Option<&str>) -> Next {
    let mut query = vec![("limit".to_string(), PAGE_SIZE.to_string()), ("applied".into(), "true".into())];
    if let Some(cursor) = cursor {
        query.push(("cursor".into(), cursor.into()));
    }
    Next::Need(Need::Api(Method::Get, "applications".into(), Options { query, ..Options::default() }))
}

fn page_from(got: Got) -> Result<Page, crate::domain::errors::ApiFailure> {
    match got {
        Got::Api(Ok(response)) => envelope(&response).and_then(|body| page_of(&body).ok_or_else(|| malformed_failure(response.status))),
        Got::Api(Err(failure)) => Err(failure),
        _ => Ok(Page {
            items: vec![],
            next_cursor: None,
            total: None,
        }),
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
        }
    }

    fn start(&mut self, feed: &Feed) -> Next {
        if feed.epoch == Some(self.epoch) {
            return answer(feed.view(self.epoch));
        }
        self.started = feed.generation;
        self.wanted = feed.items.len();
        self.pages.clear();
        fetch(None)
    }
}

impl Flow for Load {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let feed = &mut app.library().applications;
        if got == Got::Start {
            return self.start(feed);
        }
        let page = match page_from(got) {
            Ok(page) => page,
            Err(failure) => return Next::Done(Reply::Answer(Err(failure))),
        };
        let stuck = !self.pages.is_empty() && (page.items.is_empty() || page.next_cursor == self.next);
        self.next = if stuck { None } else { page.next_cursor.clone() };
        self.count = if self.pages.is_empty() {
            page.items.len()
        } else {
            self.count + page.items.len()
        };
        self.pages.push(page);
        if let Some(next) = self.next.clone().filter(|_| self.count < self.wanted) {
            return fetch(Some(&next));
        }
        if self.started != feed.generation {
            return self.start(feed);
        }
        feed.items.clear();
        for page in self.pages.drain(..) {
            feed.append(page);
        }
        feed.list += 1;
        feed.epoch = Some(self.epoch);
        answer(feed.view(self.epoch))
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
