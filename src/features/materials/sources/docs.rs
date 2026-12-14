use exact_runner::Store;
use serde_json::Value;

use super::one;
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::applications::application;
use crate::features::applications::{posting_id_of, source_url_of};
use crate::features::materials::api::{
    archive_document, first_of, first_version, first_version_of, get_application, get_document, get_file_material, get_first_version, get_job, get_links,
    get_profile, get_profile_draft, get_source, patch_document_title, patch_source_name, post_base_profile, post_document, post_profile, post_version,
};
use crate::features::materials::constants::{ARCHIVED, REVISION_CONFLICT};
use crate::features::materials::{
    avatar_src, body_of, copy_body, copy_version_body, document_view, file_view, job_settled, job_stopped, job_tenure_line, missing_doc, paper_contact,
    preview_reply, renamed_file_name, CopyBlock, CopySource, CopyVersion, DocBody, DocView, DocWho, PostingLinks, PreviewProject, PreviewState,
    ProfileDraftCareer, ProfileDraftWire, ProfileLink, DOC_COPY_FAILED, DOC_RENAME_FAILED, DOC_TO_PROFILE_FAILED, DOC_UNREADABLE, SET_BASE_FAILED,
    UNREADABLE_SOURCE,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::links::posting_links;
use crate::shared::utils::number::js_number;

fn is_missing(f: &ApiFailure) -> bool {
    matches!(f.kind, ErrorKind::NotFound | ErrorKind::Forbidden | ErrorKind::Invalid)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn opt_text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn shape(v: DocView) -> shapes::DocView {
    shapes::DocView {
        found: v.found,
        kind: v.kind,
        id: v.id,
        title: v.title,
        file_name: v.file_name,
        delete_body: v.delete_body,
        has_posting: v.has_posting,
        posting_app: v.posting_app,
        posting_web: v.posting_web,
        making: v.making,
        make_failed: v.make_failed,
        name: v.name,
        avatar: v.avatar,
        job_line: v.job_line,
        headline: v.headline,
        intro: v.intro,
        careers: v
            .careers
            .into_iter()
            .map(|c| shapes::ProfileCareer {
                company: c.company,
                role: c.role,
                period: c.period,
                description: c.description,
                ended: c.ended,
            })
            .collect(),
        projects: v
            .projects
            .into_iter()
            .map(|p| shapes::ProfileProject {
                name: p.name,
                description: p.description,
            })
            .collect(),
        skills: v.skills,
    }
}

fn answer(v: impl ContractValue) -> Reply {
    Reply::Answer(Ok(v.to_value()))
}

fn view(v: DocView) -> Next {
    Next::Done(answer(shape(v)))
}

fn failed(failure: ApiFailure) -> Next {
    Next::Done(Reply::Answer(Err(failure)))
}

fn or_null(read: Fetched) -> Result<Option<Value>, ApiFailure> {
    match read {
        Err(f) if is_missing(&f) => Ok(None),
        other => other,
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn blocks_text(version: &Value) -> Vec<String> {
    version["blocks"].as_array().into_iter().flatten().map(|b| text(b, "text")).collect()
}

enum ViewStep {
    Start,
    File,
    Head,
    Parts(Steps),
}

pub struct View {
    kind: String,
    id: String,
    job_id: String,
    step: ViewStep,
}

impl View {
    pub fn new(kind: &str, id: &str, job_id: &str) -> View {
        View {
            kind: kind.into(),
            id: id.into(),
            job_id: job_id.into(),
            step: ViewStep::Start,
        }
    }

    fn missing(&self) -> Next {
        view(missing_doc(&self.kind, &self.id))
    }
}

fn parts(app: &App, id: &str, job_id: &str, doc: &Value, got: Vec<Fetched>, job: bool, application_read: bool) -> Result<exact_runner::Value, ApiFailure> {
    let mut got = got.into_iter();
    let version = match or_null(first_of(got.next().unwrap_or(Ok(None)))) {
        Ok(v) => v,
        Err(f) => return Err(f),
    };
    let me = got.next().and_then(Result::ok).flatten();
    let job = match job.then(|| or_null(got.next().unwrap_or(Ok(None)))) {
        Some(Err(f)) => return Err(f),
        Some(Ok(job)) => job,
        None => None,
    };
    let application = application_read
        .then(|| got.next().and_then(Result::ok).flatten().map(|a| application(&a)))
        .flatten();
    let posting_id = application.as_ref().map(posting_id_of).unwrap_or_default();
    let source_url = application.as_ref().filter(|_| posting_id.is_empty()).map(source_url_of).unwrap_or_default();
    let posting = if !posting_id.is_empty() {
        Some(posting_links(&posting_id))
    } else if !source_url.is_empty() {
        Some(PostingLinks {
            app: String::new(),
            web: source_url,
        })
    } else {
        None
    };
    let status = job.as_ref().map(|j| text(j, "status"));
    let making = !job_id.is_empty() && status.as_deref().is_some_and(|s| !job_settled(s));
    let make_failed = !job_id.is_empty() && status.as_deref().is_some_and(job_stopped);
    let body = version.as_ref().map(|v| body_of(&v["content"], &blocks_text(v))).unwrap_or_default();
    let me = me.unwrap_or(Value::Null);
    let who = DocWho {
        name: text(&me, "displayName"),
        avatar: avatar_src(opt_text(&me, "avatarUrl"), &format!("{}/", app.auth.base)),
        job_line: job_tenure_line(opt_text(&me, "jobCategory"), me.get("tenureYears").and_then(Value::as_f64)),
    };
    let headline = if body.headline.is_empty() {
        text(&me, "headline")
    } else {
        body.headline.clone()
    };
    let has_posting = truthy(doc.get("applicationId"));
    Ok(shape(document_view(
        id,
        &text(doc, "title"),
        has_posting,
        posting.as_ref(),
        making,
        make_failed,
        &who,
        &DocBody { headline, ..body },
    ))
    .to_value())
}

impl Flow for View {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, ViewStep::Start) {
            ViewStep::Start if self.kind == "file" => {
                self.step = ViewStep::File;
                get_source(&self.id)
            }
            ViewStep::Start => {
                self.step = ViewStep::Head;
                get_document(&self.id)
            }
            ViewStep::File => match data_of(got) {
                Ok(source) => view(file_view(&self.id, &text(&source.unwrap_or_default(), "fileName"))),
                Err(f) if is_missing(&f) => self.missing(),
                Err(f) => failed(f),
            },
            ViewStep::Head => match data_of(got) {
                Err(f) if is_missing(&f) => self.missing(),
                Err(f) => failed(f),
                Ok(doc) => {
                    let doc = doc.unwrap_or_default();
                    if text(&doc, "status") == ARCHIVED {
                        return self.missing();
                    }
                    let mut asks = vec![first_version(&self.id), get_profile()];
                    let job = !self.job_id.is_empty();
                    if job {
                        asks.push(get_job(&self.job_id));
                    }
                    let application_id = opt_text(&doc, "applicationId").filter(|a| !a.is_empty());
                    if let Some(application_id) = application_id {
                        asks.push(get_application(application_id));
                    }
                    let application = application_id.is_some();
                    let (id, job_id) = (self.id.clone(), self.job_id.clone());
                    let mut steps = Steps::new(asks, move |app, _, _, got| parts(app, &id, &job_id, &doc, got, job, application)).parallel();
                    let next = steps.step(app, store, now, Got::Start);
                    self.step = ViewStep::Parts(steps);
                    next
                }
            },
            ViewStep::Parts(mut steps) => {
                let next = steps.step(app, store, now, got);
                self.step = ViewStep::Parts(steps);
                next
            }
        }
    }
}

fn name(found: bool, title: String) -> Next {
    Next::Done(answer(shapes::DocName { found, title }))
}

pub struct Name {
    kind: String,
    id: String,
}

impl Name {
    pub fn new(kind: &str, id: &str) -> Name {
        Name {
            kind: kind.into(),
            id: id.into(),
        }
    }
}

impl Flow for Name {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let file = self.kind == "file";
        if got == Got::Start {
            return if file { get_source(&self.id) } else { get_document(&self.id) };
        }
        match data_of(got) {
            Ok(v) => {
                let v = v.unwrap_or_default();
                if file {
                    name(true, file_view(&self.id, &text(&v, "fileName")).title)
                } else if text(&v, "status") == ARCHIVED {
                    name(false, String::new())
                } else {
                    name(true, text(&v, "title"))
                }
            }
            Err(f) if is_missing(&f) => name(false, String::new()),
            Err(f) => failed(f),
        }
    }
}

fn preview_state(state: PreviewState) -> &'static str {
    match state {
        PreviewState::Ready => "ready",
        PreviewState::None => "none",
        PreviewState::Failed => "failed",
        PreviewState::Unreadable => "unreadable",
    }
}

fn preview(state: PreviewState, draft: Option<&ProfileDraftWire>, page_count: f64, contact: &str) -> Result<exact_runner::Value, ApiFailure> {
    let p = preview_reply(state, draft, page_count, contact);
    let v = p.preview;
    Ok((shapes::DocPreview {
        state: preview_state(p.state).into(),
        page_count: p.page_count,
        preview: shapes::Preview {
            has: v.has,
            label: v.label,
            name: v.name,
            contact: v.contact,
            intro: v.intro,
            careers: v
                .careers
                .into_iter()
                .map(|c| shapes::PreviewCareer {
                    company: c.company,
                    role: c.role,
                    period: c.period,
                    bullets: c.bullets,
                })
                .collect(),
            projects: v
                .projects
                .into_iter()
                .map(|p| shapes::PreviewProject {
                    name: p.name,
                    description: p.description,
                })
                .collect(),
            skills: v.skills,
        },
    })
    .to_value())
}

fn draft_of(v: &Value) -> ProfileDraftWire {
    ProfileDraftWire {
        display_name: text(v, "displayName"),
        headline: text(v, "headline"),
        tenure_years: v.get("tenureYears").and_then(Value::as_f64),
        intro: text(v, "intro"),
        careers: v["careers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| ProfileDraftCareer {
                company: text(c, "company"),
                title: text(c, "title"),
                start: text(c, "start"),
                end: text(c, "end"),
                description: text(c, "description"),
            })
            .collect(),
        projects: v["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| PreviewProject {
                name: text(p, "name"),
                description: text(p, "description"),
            })
            .filter(|p| !p.name.is_empty())
            .collect(),
        skills: v["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    }
}

pub fn paper(kind: &str, id: &str) -> Steps {
    if kind != "file" {
        return Steps::new(vec![], |_, _, _, _| preview(PreviewState::None, None, 0.0, ""));
    }
    let fetches = vec![get_profile_draft(id), get_file_material(id), get_profile(), get_links()];
    Steps::new(fetches, |_, _, _, got| {
        let mut got = got.into_iter();
        let draft = match got.next().unwrap_or(Ok(None)) {
            Ok(draft) => draft_of(&draft.unwrap_or_default()),
            Err(f) if f.code == UNREADABLE_SOURCE => return preview(PreviewState::Unreadable, None, 0.0, ""),
            Err(f) if matches!(f.kind, ErrorKind::Invalid | ErrorKind::NotFound) => return preview(PreviewState::None, None, 0.0, ""),
            Err(_) => return preview(PreviewState::Failed, None, 0.0, ""),
        };
        let facts = got.next().and_then(Result::ok).flatten();
        let me = got.next().and_then(Result::ok).flatten().unwrap_or_default();
        let links: Vec<ProfileLink> = got
            .next()
            .and_then(Result::ok)
            .flatten()
            .and_then(|l| l.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|l| ProfileLink {
                kind: text(l, "kind"),
                url: text(l, "url"),
            })
            .collect();
        let page_count = facts.as_ref().and_then(|f| f.get("pageCount")).and_then(Value::as_f64).unwrap_or_default();
        preview(PreviewState::Ready, Some(&draft), page_count, &paper_contact(opt_text(&me, "contact"), &links))
    })
    .parallel()
}

fn value(ok: bool, error: &str, id: &str, job_id: &str) -> exact_runner::Value {
    shapes::DocReply {
        ok,
        error: error.into(),
        id: id.into(),
        job_id: job_id.into(),
    }
    .to_value()
}

fn reply(ok: bool, error: &str, id: &str, job_id: &str) -> Reply {
    Reply::Answer(Ok(value(ok, error, id, job_id)))
}

fn done(id: &str, job_id: &str) -> Next {
    Next::Done(reply(true, "", id, job_id))
}

fn refused(error: &str) -> Next {
    Next::Done(reply(false, error, "", ""))
}

pub fn set_base(id: &str) -> Steps {
    Steps::new(vec![post_base_profile(id)], |app, _, _, got| {
        Ok(match one(got) {
            Ok(_) => {
                app.library().materials.clear();
                value(true, "", "", "")
            }
            Err(_) => value(false, SET_BASE_FAILED, "", ""),
        })
    })
}

pub fn convert(id: &str) -> Steps {
    Steps::new(vec![post_profile(id)], |_, _, _, got| {
        let made = match one(got) {
            Err(f) if f.code == UNREADABLE_SOURCE => return Ok(value(false, DOC_UNREADABLE, "", "")),
            made => made.ok().flatten().unwrap_or_default(),
        };
        Ok(match opt_text(&made, "documentId").filter(|d| !d.is_empty()) {
            Some(document_id) => value(true, "", document_id, opt_text(&made, "jobId").unwrap_or_default()),
            None => value(false, DOC_TO_PROFILE_FAILED, "", ""),
        })
    })
}

fn current_revision(f: &ApiFailure) -> f64 {
    if f.code != REVISION_CONFLICT {
        return f64::NAN;
    }
    match f.details.as_ref().and_then(|d| d.get("currentRevision")) {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js_number(s),
        Some(_) => f64::NAN,
    }
}

enum RenameStep {
    Start,
    Source,
    Head,
    Write(f64),
    Again,
}

pub struct Rename {
    kind: String,
    id: String,
    next: String,
    step: RenameStep,
}

impl Rename {
    pub fn new(kind: &str, id: &str, next: &str) -> Rename {
        Rename {
            kind: kind.into(),
            id: id.into(),
            next: next.into(),
            step: RenameStep::Start,
        }
    }

    fn write(&mut self, revision: f64) -> Next {
        patch_document_title(&self.id, revision, &self.next)
    }
}

impl Flow for Rename {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if matches!(self.step, RenameStep::Start) {
            let file = self.kind == "file";
            self.step = if file { RenameStep::Source } else { RenameStep::Head };
            return if file { get_source(&self.id) } else { get_document(&self.id) };
        }
        let result = data_of(got);
        match (&self.step, result) {
            (RenameStep::Source, Ok(source)) => {
                let file_name = renamed_file_name(&self.next, &text(&source.unwrap_or_default(), "fileName"));
                self.step = RenameStep::Again;
                patch_source_name(&self.id, &file_name)
            }
            (RenameStep::Head, Ok(doc)) => {
                let revision = doc.unwrap_or_default().get("revision").and_then(Value::as_f64).unwrap_or(f64::NAN);
                self.step = RenameStep::Write(revision);
                self.write(revision)
            }
            (RenameStep::Write(revision), Err(f)) => {
                let current = current_revision(&f);
                if current.fract() != 0.0 || !current.is_finite() || current == *revision {
                    return refused(DOC_RENAME_FAILED);
                }
                self.step = RenameStep::Again;
                self.write(current)
            }
            (RenameStep::Write(_) | RenameStep::Again, Ok(_)) => done("", ""),
            _ => refused(DOC_RENAME_FAILED),
        }
    }
}

enum DuplicateStep {
    Start,
    Head,
    Version(Value),
    Made(Option<Value>),
    Copied { id: String, revision: f64 },
    Archived,
}

pub struct Duplicate {
    id: String,
    step: DuplicateStep,
}

impl Duplicate {
    pub fn new(id: &str) -> Duplicate {
        Duplicate {
            id: id.into(),
            step: DuplicateStep::Start,
        }
    }
}

fn copy_source(v: &Value) -> CopySource {
    CopySource {
        application_id: opt_text(v, "applicationId").map(str::to_string),
        title: text(v, "title"),
        kind: text(v, "kind"),
        template: opt_text(v, "template").map(str::to_string),
        language: opt_text(v, "language").map(str::to_string),
    }
}

fn copy_version(v: &Value) -> CopyVersion {
    CopyVersion {
        content: v["content"].clone(),
        blocks: v["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|b| CopyBlock {
                id: text(b, "id"),
                text: text(b, "text"),
                evidence_refs: b.get("evidenceRefs").cloned(),
            })
            .collect(),
    }
}

impl Flow for Duplicate {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, DuplicateStep::Archived) {
            DuplicateStep::Start => {
                self.step = DuplicateStep::Head;
                get_document(&self.id)
            }
            DuplicateStep::Head => match data_of(got) {
                Ok(doc) => {
                    self.step = DuplicateStep::Version(doc.unwrap_or_default());
                    get_first_version(&self.id)
                }
                Err(_) => refused(DOC_COPY_FAILED),
            },
            DuplicateStep::Version(doc) => match first_version_of(got) {
                Ok(version) => {
                    self.step = DuplicateStep::Made(version);
                    post_document(copy_body(&copy_source(&doc)))
                }
                Err(_) => refused(DOC_COPY_FAILED),
            },
            DuplicateStep::Made(version) => match data_of(got) {
                Ok(made) => {
                    let made = made.unwrap_or_default();
                    let made_id = text(&made, "id");
                    match version.filter(|v| truthy(v.get("content"))) {
                        Some(version) => {
                            let revision = made.get("revision").and_then(Value::as_f64).unwrap_or(f64::NAN);
                            self.step = DuplicateStep::Copied { id: made_id.clone(), revision };
                            post_version(&made_id, copy_version_body(revision, &copy_version(&version)))
                        }
                        None => done(&made_id, ""),
                    }
                }
                Err(_) => refused(DOC_COPY_FAILED),
            },
            DuplicateStep::Copied { id: made_id, revision } => match data_of(got) {
                Ok(_) => done(&made_id, ""),
                Err(_) => {
                    self.step = DuplicateStep::Archived;
                    archive_document(&made_id, revision)
                }
            },
            DuplicateStep::Archived => refused(DOC_COPY_FAILED),
        }
    }
}
