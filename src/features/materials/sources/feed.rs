use exact_runner::Store;
use serde_json::Value;

use super::shape::{tab_of, view as shape_view};
use super::wire::page as page_of;
use crate::app::App;
use crate::contract::{MaterialCounts, MaterialsPage};
use crate::domain::errors::malformed_failure;
use crate::domain::links::postings_links;
use crate::features::materials::{materials_view, merge_pages, AddAction, ListState, MaterialTab};
use crate::infra::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::infra::http::{Method, Options};
use crate::shapes::{self, ContractValue};

#[derive(Debug, Default)]
pub struct Feed {
    key: Option<String>,
    page: Option<MaterialsPage>,
    shown: u64,
    generation: u64,
    latest: String,
}

impl Feed {
    pub fn clear(&mut self) {
        self.generation += 1;
        self.key = None;
        self.page = None;
        self.shown += 1;
    }
}

fn key_of(tab: &str, q: &str, epoch: f64) -> String {
    format!("{tab}|{}|{epoch}", q.trim())
}

fn list(tab: &str, q: &str, cursor: Option<&str>) -> Next {
    let mut query = vec![("tab".to_string(), tab.to_string())];
    if !q.trim().is_empty() {
        query.push(("q".into(), q.trim().into()));
    }
    if let Some(cursor) = cursor {
        query.push(("cursor".into(), cursor.into()));
    }
    Next::Need(Need::Api(Method::Get, "materials".into(), Options { query, ..Options::default() }))
}

fn view(app: &App, store: &Store, now: f64, tab: MaterialTab, q: &str, page: Option<&MaterialsPage>) -> shapes::MaterialsView {
    let empty = MaterialsPage {
        counts: MaterialCounts {
            doc: 0.0,
            bookmark: 0.0,
            link: 0.0,
        },
        sections: vec![],
    };
    let mut v = materials_view(page.unwrap_or(&empty), tab, q, &app.time_zone(store).at(now));
    if v.state == ListState::Empty && v.action == AddAction::Browse {
        let links = postings_links();
        v.app_url = links.app;
        v.web_url = links.web;
    }
    shape_view(&v)
}

fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

pub struct Load {
    tab: String,
    q: String,
    epoch: f64,
    started: Option<u64>,
}

impl Load {
    pub fn new(tab: &str, q: &str, epoch: f64) -> Load {
        Load {
            tab: tab.into(),
            q: q.into(),
            epoch,
            started: None,
        }
    }

    fn ask(&mut self, app: &mut App, store: &Store, now: f64, tab: MaterialTab) -> Next {
        let wanted = key_of(&self.tab, &self.q, self.epoch);
        let feed = &mut app.library().materials;
        feed.latest = wanted.clone();
        if feed.key.as_deref() == Some(wanted.as_str()) {
            let page = feed.page.clone();
            return answer(view(app, store, now, tab, &self.q, page.as_ref()));
        }
        self.started = Some(feed.generation);
        list(&self.tab, &self.q, None)
    }
}

impl Flow for Load {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let Some(tab) = tab_of(&self.tab) else {
            return Next::Done(Reply::Answer(Err(malformed_failure(0))));
        };
        if got == Got::Start {
            return self.ask(app, store, now, tab);
        }
        let first = match data_of(got) {
            Ok(v) => match page_of(&v.unwrap_or(Value::Null)) {
                Some(page) => page,
                None => return Next::Done(Reply::Answer(Err(malformed_failure(200)))),
            },
            Err(failure) => return Next::Done(Reply::Answer(Err(failure))),
        };
        let wanted = key_of(&self.tab, &self.q, self.epoch);
        let feed = &mut app.library().materials;
        if self.started != Some(feed.generation) {
            return self.ask(app, store, now, tab);
        }
        if feed.latest != wanted {
            return answer(view(app, store, now, tab, &self.q, Some(&first)));
        }
        feed.page = Some(first);
        feed.key = Some(wanted);
        feed.shown += 1;
        let page = feed.page.clone();
        answer(view(app, store, now, tab, &self.q, page.as_ref()))
    }
}

pub struct More {
    tab: String,
    q: String,
    epoch: f64,
    started: (u64, u64),
}

impl More {
    pub fn new(tab: &str, q: &str, epoch: f64) -> More {
        More {
            tab: tab.into(),
            q: q.into(),
            epoch,
            started: (0, 0),
        }
    }
}

fn done(ok: bool) -> Next {
    answer(shapes::MoreDone { ok })
}

impl Flow for More {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let feed = &mut app.library().materials;
        if got == Got::Start {
            let cursor = if self.tab == "all" {
                None
            } else {
                feed.page.as_ref().and_then(|p| p.sections.first()).and_then(|s| s.next_cursor.clone())
            };
            let (Some(cursor), true, true) = (cursor, feed.key == Some(key_of(&self.tab, &self.q, self.epoch)), feed.page.is_some()) else {
                return done(true);
            };
            self.started = (feed.generation, feed.shown);
            return list(&self.tab, &self.q, Some(&cursor));
        }
        let next = match data_of(got) {
            Ok(v) => match page_of(&v.unwrap_or(Value::Null)) {
                Some(page) => page,
                None => return done(false),
            },
            Err(_) => return done(false),
        };
        if self.started == (feed.generation, feed.shown) {
            if let Some(page) = feed.page.take() {
                feed.page = merge_pages(&[page, next]);
                feed.shown += 1;
            }
        }
        done(true)
    }
}
