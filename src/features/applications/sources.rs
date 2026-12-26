mod kept;
use exact_runner::{Store, Value};
use serde_json::{json, Value as Json};

use super::api::{application_detail, detail, fetch, page, page_from, raw_page_from, sent, withdraw, Detail, Page};
use crate::app::cache::{self, CacheRead};
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::applications::{month_day_in, posting_id_of, row_of_in, Application, ApplicationStage};
use crate::features::auth::PREVIEW_DIR;
use crate::features::materials::{content_lines, file_size, job_tenure_line};
use crate::features::my::{career_period_in, careers, skills_counted, tenure};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{is_aborted, malformed_failure, ApiFailure};
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::links::{jobs_links, posting_links};
use crate::shared::utils::time::Zone;

#[derive(Debug, Default)]
pub struct Feed {
    epoch: Option<f64>,
    items: Vec<Application>,
    cursor: Option<String>,
    total: Option<f64>,
    generation: u64,
    list: u64,
    saved_line: String,
}

impl Feed {
    pub fn clear(&mut self) {
        self.generation += 1;
        self.epoch = None;
        self.items.clear();
        self.cursor = None;
        self.total = None;
        self.list += 1;
        self.saved_line.clear();
    }

    fn append(&mut self, page: Page) {
        let fresh: Vec<Application> = page.items.into_iter().filter(|a| !self.items.iter().any(|s| s.id == a.id)).collect();
        self.items.extend(fresh);
        self.cursor = page.next_cursor;
        self.total = page.total;
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn view(&self, language: &str, zone: Zone, epoch: f64) -> shapes::ApplicationsView {
        let jobs = jobs_links();
        shapes::ApplicationsView {
            epoch,
            rows: self.items.iter().map(|a| item(language, zone, a)).collect(),
            total: self.total.unwrap_or(self.items.len() as f64),
            has_more: self.cursor.is_some(),
            jobs_app_url: jobs.app,
            jobs_web_url: jobs.web,
            updated_at: self.saved_line.clone(),
        }
    }
}

fn links_of(a: &Application) -> (String, String) {
    let posting_id = posting_id_of(a);
    if posting_id.is_empty() {
        return (String::new(), String::new());
    }
    let links = posting_links(&posting_id);
    (links.app, links.web)
}

fn item(language: &str, zone: Zone, a: &Application) -> shapes::ApplicationItem {
    let (app_url, web_url) = links_of(a);
    let row = row_of_in(language, a, zone);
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

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn cached_view(kept: &Json, language: &str, zone: Zone, epoch: f64) -> shapes::ApplicationsView {
    let mut cached = Feed::default();
    for body in kept.as_array().into_iter().flatten() {
        if let Some(page) = page(body) {
            cached.append(page);
        }
    }
    cached.view(language, zone, epoch)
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
    pending: Option<Result<shapes::ApplicationsView, ApiFailure>>,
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

    fn start(&mut self, language: &str, zone: Zone, feed: &Feed) -> Next {
        if feed.epoch == Some(self.epoch) {
            return answer(feed.view(language, zone, self.epoch));
        }
        self.started = feed.generation;
        self.wanted = feed.items.len();
        self.pages.clear();
        self.raw_pages.clear();
        fetch(None)
    }

    fn cached_or(&self, failure: ApiFailure, app: &mut App, store: &Store) -> Next {
        let entry = self.cache.entry_for(&app.user_id, cache::APPLICATIONS, "").cloned();
        let zone = app.time_zone(store);
        let line = entry.as_ref().map(|e| cache::updated_line_in(&app.language, e.saved_at, zone));
        let language = app.language.clone();
        let feed = &mut app.library().applications;
        if !feed.items.is_empty() {
            feed.epoch = Some(self.epoch);
            feed.saved_line = line.unwrap_or_default();
            return answer(feed.view(&language, zone, self.epoch));
        }
        if let Some(entry) = entry {
            let mut view = cached_view(&entry.view, &app.language, zone, self.epoch);
            view.updated_at = line.unwrap_or_default();
            return answer(view);
        }
        Next::Done(Reply::Answer(Err(failure)))
    }
}

impl Flow for Load {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let zone = app.time_zone(store);
        if got == Got::Start {
            let _ = app.library();
            if app.user_id.is_empty() {
                let language = app.language.clone();
                let feed = &mut app.library().applications;
                return self.start(&language, zone, feed);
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
                    app.library().applications.clear();
                    let need = self.cache.refused(cache::APPLICATIONS, &failure, app);
                    let Some(need) = need else { return Next::Done(Reply::Answer(Err(failure))) };
                    self.pending = Some(Err(failure));
                    return Next::Need(need);
                }
                return self.cached_or(failure, app, store);
            }
            let language = app.language.clone();
            let feed = &mut app.library().applications;
            return self.start(&language, zone, feed);
        }
        let (raw, page) = match raw_page_from(got) {
            Ok(pair) => pair,
            Err(failure) => {
                if is_aborted(&failure) {
                    return Next::Done(Reply::Answer(Err(failure)));
                }
                if !failure.refused() && app.user_id.is_empty() && Sessions::load(store).is_none() {
                    return Next::Done(Reply::Answer(Err(failure)));
                }
                app.library().refusals.mark(cache::APPLICATIONS, &failure);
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
            return self.start(&language, zone, feed);
        }
        feed.items.clear();
        feed.saved_line.clear();
        for page in self.pages.drain(..) {
            feed.append(page);
        }
        feed.list += 1;
        feed.epoch = Some(self.epoch);
        let view = feed.view(&language, zone, self.epoch);
        let raw = Json::Array(self.raw_pages.clone());
        if let Some(need) = self.cache.save(cache::APPLICATIONS, "", raw, now, app) {
            self.pending = Some(Ok(view));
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

fn page_of_one(language: &str, zone: Zone, d: Detail, copy: &str) -> shapes::ApplicationDetail {
    let a = &d.application;
    let (app_url, web_url) = links_of(a);
    let row = row_of_in(language, a, zone);
    let closed = matches!(a.stage, ApplicationStage::Accepted | ApplicationStage::Rejected | ApplicationStage::Withdrawn);
    shapes::ApplicationDetail {
        id: row.id,
        company: a.company.clone(),
        title: row.title,
        initial: row.initial,
        brand: row.brand,
        badge: row.badge,
        solid: row.solid,
        date: month_day_in(language, Some(a.applied_at.as_deref().unwrap_or(&a.created_at)), zone),
        stage: d.stage,
        revision: d.revision,
        source_url: row.source_url,
        app_url,
        web_url,
        sent: d.sent,
        withdrawable: d.sent && !closed,
        copy: copy.into(),
    }
}

fn read_one(got: Got) -> Result<Detail, ApiFailure> {
    data_of(got)?.as_ref().and_then(application_detail).ok_or_else(|| malformed_failure(200))
}

pub struct One {
    id: String,
    read: Option<Detail>,
}

impl Flow for One {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        let zone = app.time_zone(store);
        if got == Got::Start {
            return detail(&self.id);
        }
        if let Some(d) = self.read.take() {
            let copy = match data_of(got) {
                Ok(Some(body)) if body["copy"] == "KEPT" => "kept",
                Ok(_) => "",
                Err(_) => "failed",
            };
            return answer(page_of_one(&app.language, zone, d, copy));
        }
        match read_one(got) {
            Ok(d) if d.sent => {
                self.read = Some(d);
                sent(&self.id)
            }
            Ok(d) => answer(page_of_one(&app.language, zone, d, "")),
            Err(failure) => Next::Done(Reply::Answer(Err(failure))),
        }
    }
}

fn copy_of(language: &str, id: &str, v: &Json) -> shapes::SentCopy {
    let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
    let of = |v: &Json, key: &str| v[key].as_str().unwrap_or_default().to_string();
    let profile = &v["profile"];
    let mut copy = shapes::SentCopy {
        id: id.into(),
        documents: list("documents")
            .iter()
            .map(|d| shapes::SentDocument {
                id: of(d, "id"),
                title: of(d, "title"),
                lines: content_lines(&d["content"])
                    .into_iter()
                    .enumerate()
                    .map(|(at, (heading, text))| shapes::SentLine {
                        id: at.to_string(),
                        heading,
                        text,
                    })
                    .collect(),
            })
            .collect(),
        files: list("files")
            .iter()
            .map(|f| shapes::SentFile {
                id: of(f, "id"),
                name: of(f, "fileName"),
                size: file_size(f["size"].as_f64().unwrap_or_default()),
            })
            .collect(),
        profile: false,
        headline: of(profile, "headline"),
        job: job_tenure_line(language, profile["jobCategory"].as_str(), tenure(profile)),
        careers: careers(profile)
            .into_iter()
            .enumerate()
            .map(|(at, c)| shapes::SentCareer {
                id: at.to_string(),
                period: career_period_in(language, c.started_on.as_deref(), c.ended_on.as_deref()),
                title: [c.company, c.role].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "),
                description: c.description,
            })
            .collect(),
        skills: skills_counted(profile).0.join(", "),
        name: of(&v["contact"], "displayName"),
        email: of(&v["contact"], "email"),
    };
    copy.profile = !(copy.headline.is_empty() && copy.job.is_empty() && copy.careers.is_empty() && copy.skills.is_empty());
    copy
}

pub struct Sent {
    id: String,
    cleared: bool,
}

impl Flow for Sent {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            return Next::Need(Need::Storage("fs.rm", json!({ "path": PREVIEW_DIR })));
        }
        if !self.cleared {
            self.cleared = true;
            return sent(&self.id);
        }
        let failure = match data_of(got) {
            Ok(Some(body)) if body["copy"] == "KEPT" => return answer(copy_of(&app.language, &self.id, &body)),
            Ok(_) => malformed_failure(200),
            Err(failure) => failure,
        };
        Next::Done(Reply::Answer(Err(failure)))
    }
}

pub struct Withdraw {
    id: String,
    revision: f64,
    stage: String,
    reading: bool,
}

fn told(app: &App, ok: bool, key: &str) -> Next {
    answer(shapes::WithdrawResult {
        ok,
        message: catalog_text(&app.language, key, &[]),
    })
}

impl Flow for Withdraw {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        const DONE: &str = "applications.withdraw.done";
        const FAILED: &str = "applications.withdraw.failed";
        if got == Got::Start {
            return withdraw(&self.id, self.revision);
        }
        if self.reading {
            return match read_one(got) {
                Ok(d) if d.application.stage == ApplicationStage::Withdrawn => told(app, true, DONE),
                Ok(d) if d.stage != self.stage => told(app, false, "applications.withdraw.stageChanged"),
                _ => told(app, false, FAILED),
            };
        }
        match data_of(got) {
            Ok(_) => told(app, true, DONE),
            Err(f) if matches!(f.code.as_str(), "REVISION_CONFLICT" | "INVALID_TRANSITION") => {
                self.reading = true;
                detail(&self.id)
            }
            Err(_) => told(app, false, FAILED),
        }
    }
}

pub const SOURCES: [&str; 6] = [
    "applications",
    "applicationsKept",
    "moreApplications",
    "application",
    "applicationSent",
    "withdrawApplication",
];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let epoch = args.first().and_then(Value::as_number).unwrap_or_default();
    Some(match source {
        "applications" => Box::new(Load::new(epoch)),
        "applicationsKept" => Box::new(kept::Kept::default()),
        "moreApplications" => Box::new(More::new(epoch)),
        "application" => Box::new(One { id: text(args, 0), read: None }),
        "applicationSent" => Box::new(Sent {
            id: text(args, 0),
            cleared: false,
        }),
        "withdrawApplication" => Box::new(Withdraw {
            id: text(args, 0),
            revision: args.get(1).and_then(Value::as_number).unwrap_or_default(),
            stage: text(args, 2),
            reading: false,
        }),
        _ => return None,
    })
}
