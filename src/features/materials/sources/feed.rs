use exact_runner::Store;
use serde_json::Value;

use super::shape::{tab_of, view as shape_view};
use crate::app::cache::{self, CacheRead};
use crate::app::diagnostics::note_dropped;
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::materials::api::get_materials;
use crate::features::materials::api::{page as page_of, page_counted};
use crate::features::materials::{materials_view, merge_pages, AddAction, ListState, MaterialTab};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::{MaterialCounts, MaterialKind, MaterialsPage};
use crate::shared::api::errors::{is_aborted, malformed_failure, ApiFailure};
use crate::shared::infra::language::app_language;
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::links::postings_links;

#[derive(Debug, Default)]
pub struct Feed {
    key: Option<String>,
    page: Option<MaterialsPage>,
    shown: u64,
    generation: u64,
    latest: String,
}

impl Feed {
    pub fn title(&self, file: bool, id: &str) -> Option<&str> {
        let kind = if file { MaterialKind::File } else { MaterialKind::Document };
        let items = self.page.iter().flat_map(|page| &page.sections).flat_map(|section| &section.items);
        items.into_iter().find(|item| item.kind() == kind && item.id() == id).map(|item| item.title())
    }

    pub(super) fn held(&self, wanted: &str) -> Option<MaterialsPage> {
        let (scope, _) = wanted.rsplit_once('|')?;
        let same = self.key.as_deref().and_then(|key| key.rsplit_once('|')).is_some_and(|(held, _)| held == scope);
        self.page.clone().filter(|_| same)
    }

    pub(super) fn none() -> exact_runner::Value {
        shapes::MaterialsView::default().to_value()
    }

    pub fn clear(&mut self) {
        self.generation += 1;
        self.key = None;
        self.page = None;
        self.shown += 1;
    }
}

pub(super) fn key_of(tab: &str, q: &str, epoch: f64) -> String {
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
    get_materials(query)
}

pub(super) fn view(app: &App, store: &Store, now: f64, tab: MaterialTab, q: &str, page: Option<&MaterialsPage>, updated_at: &str) -> shapes::MaterialsView {
    let empty = MaterialsPage {
        counts: MaterialCounts {
            doc: 0.0,
            bookmark: 0.0,
            link: 0.0,
        },
        sections: vec![],
    };
    let mut v = materials_view(app_language(app), page.unwrap_or(&empty), tab, q, &app.time_zone(store).at(now));
    if v.state == ListState::Empty && v.action == AddAction::Browse {
        let links = postings_links();
        v.app_url = links.app;
        v.web_url = links.web;
    }
    let mut view = shape_view(&v);
    view.updated_at = updated_at.into();
    view
}

pub(super) fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

pub struct Load {
    tab: String,
    q: String,
    epoch: f64,
    started: Option<u64>,
    cache: CacheRead,
    cache_key: String,
    cache_started: bool,
    cache_ready: bool,
    failure: Option<ApiFailure>,
    pending: Option<Result<shapes::MaterialsView, ApiFailure>>,
}

impl Load {
    pub fn new(tab: &str, q: &str, epoch: f64) -> Load {
        Load {
            tab: tab.into(),
            q: q.into(),
            epoch,
            started: None,
            cache: CacheRead::default(),
            cache_key: format!("{tab}|{}", q.trim()),
            cache_started: false,
            cache_ready: false,
            failure: None,
            pending: None,
        }
    }

    fn ask(&mut self, app: &mut App, store: &Store, now: f64, tab: MaterialTab) -> Next {
        let wanted = key_of(&self.tab, &self.q, self.epoch);
        let feed = &mut app.library().materials;
        feed.latest = wanted.clone();
        if feed.key.as_deref() == Some(wanted.as_str()) {
            let page = feed.page.clone();
            return answer(view(app, store, now, tab, &self.q, page.as_ref(), ""));
        }
        self.started = Some(feed.generation);
        list(&self.tab, &self.q, None)
    }

    fn cached_or(&self, failure: ApiFailure, app: &App, store: &Store, now: f64, tab: MaterialTab) -> Next {
        if let Some(entry) = self.cache.entry_for(&app.user_id, cache::MATERIALS, &self.cache_key).cloned() {
            if let Some(page) = page_of(&entry.view) {
                let updated = cache::updated_line_in(app_language(app), entry.saved_at, app.time_zone(store));
                return answer(view(app, store, now, tab, &self.q, Some(&page), &updated));
            }
        }
        Next::Done(Reply::Answer(Err(failure)))
    }
}

impl Flow for Load {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let Some(tab) = tab_of(&self.tab) else {
            return Next::Done(Reply::Answer(Err(malformed_failure(0))));
        };
        if got == Got::Start {
            let _ = app.library();
            if app.user_id.is_empty() {
                return self.ask(app, store, now, tab);
            }
            self.cache_started = true;
            return Next::Need(self.cache.start(app));
        }
        if let Some(pending) = self.pending.take() {
            if let Some(need) = self.cache.next_write(app) {
                self.pending = Some(pending);
                return Next::Need(need);
            }
            return pending.map_or_else(|failure| Next::Done(Reply::Answer(Err(failure))), answer);
        }
        if self.cache_started && !self.cache_ready {
            if let Some(need) = self.cache.advance(app, now, &got) {
                return Next::Need(need);
            }
            self.cache_ready = true;
            if let Some(failure) = self.failure.take() {
                if failure.refused() {
                    app.library().materials.clear();
                    let need = self.cache.refused(cache::MATERIALS, &failure, app);
                    let Some(need) = need else { return Next::Done(Reply::Answer(Err(failure))) };
                    self.pending = Some(Err(failure));
                    return Next::Need(need);
                }
                return self.cached_or(failure, app, store, now, tab);
            }
            return self.ask(app, store, now, tab);
        }
        let (raw, first) = match data_of(got) {
            Ok(v) => {
                let raw = v.unwrap_or(Value::Null);
                match page_counted(&raw) {
                    (Some(page), dropped) => {
                        if dropped > 0 {
                            note_dropped(app, "materials", dropped);
                        }
                        (raw, page)
                    }
                    (None, _) => return Next::Done(Reply::Answer(Err(malformed_failure(200)))),
                }
            }
            Err(failure) => {
                if is_aborted(&failure) {
                    return Next::Done(Reply::Answer(Err(failure)));
                }
                if !failure.refused() && app.user_id.is_empty() && Sessions::load(store).is_none() {
                    return Next::Done(Reply::Answer(Err(failure)));
                }
                app.library().refusals.mark(cache::MATERIALS, &failure);
                self.failure = Some(failure);
                self.cache_started = true;
                self.cache_ready = false;
                return Next::Need(self.cache.start(app));
            }
        };
        let wanted = key_of(&self.tab, &self.q, self.epoch);
        let feed = &mut app.library().materials;
        if self.started != Some(feed.generation) {
            return self.ask(app, store, now, tab);
        }
        if feed.latest != wanted {
            return answer(view(app, store, now, tab, &self.q, Some(&first), ""));
        }
        feed.page = Some(first);
        feed.key = Some(wanted);
        feed.shown += 1;
        let page = feed.page.clone();
        let view = view(app, store, now, tab, &self.q, page.as_ref(), "");
        if let Some(need) = self.cache.save(cache::MATERIALS, &self.cache_key, raw, now, app) {
            self.pending = Some(Ok(view));
            return Next::Need(need);
        }
        answer(view)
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
        if got == Got::Start {
            let feed = &mut app.library().materials;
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
            Ok(v) => {
                let raw = v.unwrap_or(Value::Null);
                match page_counted(&raw) {
                    (Some(page), dropped) => {
                        if dropped > 0 {
                            note_dropped(app, "materials", dropped);
                        }
                        page
                    }
                    (None, _) => return done(false),
                }
            }
            Err(_) => return done(false),
        };
        let feed = &mut app.library().materials;
        if self.started == (feed.generation, feed.shown) {
            if let Some(page) = feed.page.take() {
                feed.page = merge_pages(&[page, next]);
                feed.shown += 1;
            }
        }
        done(true)
    }
}
