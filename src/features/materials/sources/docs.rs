use exact_runner::Store;
use serde_json::{json, Value};

use super::constants::{ARCHIVED, REVISION_CONFLICT};
use super::once::{answer, send, Once};
use super::reads::{first_version, get, read, Read, Reads};
use crate::app::App;
use crate::features::materials::{
    avatar_src, body_of, copy_body, copy_version_body, document_view, file_view, job_settled, job_stopped, job_tenure_line, missing_doc, paper_contact,
    preview_reply, renamed_file_name, CopyBlock, CopySource, CopyVersion, DocBody, DocView, DocWho, PostingLinks, PreviewState, ProfileDraftCareer,
    ProfileDraftWire, ProfileLink, DOC_COPY_FAILED, DOC_RENAME_FAILED, DOC_TO_PROFILE_FAILED, SET_BASE_FAILED,
};
use crate::domain::errors::{ApiFailure, ErrorKind};
use crate::domain::links::posting_links;
use crate::domain::number::{js_number, json_number};
use crate::domain::text::encode_uri_component;
use crate::features::applications::application;
use crate::features::applications::{posting_id_of, source_url_of};
use crate::infra::flow::{api, data_of, Flow, Got, Next, Reply};
use crate::infra::http::Method;
use crate::shapes;

fn enc(id: &str) -> String {
    encode_uri_component(id)
}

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
        skills: v.skills,
    }
}

fn view(v: DocView) -> Next {
    Next::Done(answer(shape(v)))
}

fn failed(failure: ApiFailure) -> Next {
    Next::Done(Reply::Answer(Err(failure)))
}

fn or_null(read: Read) -> Result<Option<Value>, ApiFailure> {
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
    Parts { doc: Value, job: bool, application: bool, reads: Reads },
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

    fn parts(&self, app: &App, doc: &Value, got: Vec<Read>, job: bool, application_read: bool) -> Next {
        let mut got = got.into_iter();
        let version = match or_null(got.next().unwrap_or(Ok(None))) {
            Ok(v) => v,
            Err(f) => return failed(f),
        };
        let me = got.next().and_then(Result::ok).flatten();
        let job = match job.then(|| or_null(got.next().unwrap_or(Ok(None)))) {
            Some(Err(f)) => return failed(f),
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
        let making = !self.job_id.is_empty() && status.as_deref().is_some_and(|s| !job_settled(s));
        let make_failed = !self.job_id.is_empty() && status.as_deref().is_some_and(job_stopped);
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
        view(document_view(
            &self.id,
            &text(doc, "title"),
            has_posting,
            posting.as_ref(),
            making,
            make_failed,
            &who,
            &DocBody { headline, ..body },
        ))
    }
}

impl Flow for View {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, ViewStep::Start) {
            ViewStep::Start if self.kind == "file" => {
                self.step = ViewStep::File;
                api(Method::Get, format!("sources/{}", enc(&self.id)), None)
            }
            ViewStep::Start => {
                self.step = ViewStep::Head;
                api(Method::Get, format!("documents/{}", enc(&self.id)), None)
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
                    let id = enc(&self.id);
                    let mut asks = vec![first_version(format!("documents/{id}/versions")), get("me/profile")];
                    let job = !self.job_id.is_empty();
                    if job {
                        asks.push(get(format!("ai/jobs/{}", enc(&self.job_id))));
                    }
                    let application_id = opt_text(&doc, "applicationId").filter(|a| !a.is_empty()).map(enc);
                    if let Some(application_id) = &application_id {
                        asks.push(get(format!("applications/{application_id}")));
                    }
                    let mut reads = Reads::new(asks).parallel();
                    let next = reads.step(None).expect("the version is read");
                    self.step = ViewStep::Parts {
                        doc,
                        job,
                        application: application_id.is_some(),
                        reads,
                    };
                    next
                }
            },
            ViewStep::Parts {
                doc,
                job,
                application,
                mut reads,
            } => match reads.step(Some(got)) {
                Some(next) => {
                    self.step = ViewStep::Parts { doc, job, application, reads };
                    next
                }
                None => self.parts(app, &doc, std::mem::take(&mut reads.got), job, application),
            },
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
            let path = if file {
                format!("sources/{}", enc(&self.id))
            } else {
                format!("documents/{}", enc(&self.id))
            };
            return api(Method::Get, path, None);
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
    }
}

fn preview(state: PreviewState, draft: Option<&ProfileDraftWire>, page_count: f64, contact: &str) -> Next {
    let p = preview_reply(state, draft, page_count, contact);
    let v = p.preview;
    Next::Done(answer(shapes::DocPreview {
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
            projects: v.projects,
            skills: v.skills,
        },
    }))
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
            })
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

pub struct Paper {
    kind: String,
    id: String,
    reads: Option<Reads>,
}

impl Paper {
    pub fn new(kind: &str, id: &str) -> Paper {
        Paper {
            kind: kind.into(),
            id: id.into(),
            reads: None,
        }
    }
}

impl Flow for Paper {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if self.kind != "file" {
            return preview(PreviewState::None, None, 0.0, "");
        }
        let id = enc(&self.id);
        let reads = self.reads.get_or_insert_with(|| {
            Reads::new(vec![
                get(format!("sources/{id}/profile-draft")),
                get(format!("materials/file/{id}")),
                get("me/profile"),
                get("me/links"),
            ])
            .parallel()
        });
        if let Some(next) = reads.step((got != Got::Start).then_some(got)) {
            return next;
        }
        let mut got = std::mem::take(&mut reads.got).into_iter();
        let draft = match got.next().unwrap_or(Ok(None)) {
            Ok(draft) => draft_of(&draft.unwrap_or_default()),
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
    }
}

fn reply(ok: bool, error: &str, id: &str, job_id: &str) -> Reply {
    answer(shapes::DocReply {
        ok,
        error: error.into(),
        id: id.into(),
        job_id: job_id.into(),
    })
}

fn done(id: &str, job_id: &str) -> Next {
    Next::Done(reply(true, "", id, job_id))
}

fn refused(error: &str) -> Next {
    Next::Done(reply(false, error, "", ""))
}

pub fn set_base(id: &str) -> Once {
    super::once::call(
        Method::Post,
        format!("documents/{}/base-profile", enc(id)),
        body_options(json!({})),
        |app, _, _, got| match got {
            Ok(_) => {
                app.library().materials.clear();
                reply(true, "", "", "")
            }
            Err(_) => reply(false, SET_BASE_FAILED, "", ""),
        },
    )
}

fn body_options(body: Value) -> crate::infra::http::Options {
    crate::infra::http::Options {
        body: Some(body),
        ..Default::default()
    }
}

pub fn convert(id: &str) -> Once {
    send(Method::Post, format!("documents/{}/profile", enc(id)), Some(json!({})), |got| {
        let made = got.ok().flatten().unwrap_or_default();
        match opt_text(&made, "documentId").filter(|d| !d.is_empty()) {
            Some(document_id) => reply(true, "", document_id, opt_text(&made, "jobId").unwrap_or_default()),
            None => reply(false, DOC_TO_PROFILE_FAILED, "", ""),
        }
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
        api(
            Method::Patch,
            format!("documents/{}", enc(&self.id)),
            Some(json!({ "expectedRevision": json_number(revision), "title": self.next })),
        )
    }
}

impl Flow for Rename {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let path = |kind: &str| format!("{kind}/{}", enc(&self.id));
        if matches!(self.step, RenameStep::Start) {
            let file = self.kind == "file";
            self.step = if file { RenameStep::Source } else { RenameStep::Head };
            return api(Method::Get, path(if file { "sources" } else { "documents" }), None);
        }
        let result = data_of(got);
        match (&self.step, result) {
            (RenameStep::Source, Ok(source)) => {
                let file_name = renamed_file_name(&self.next, &text(&source.unwrap_or_default(), "fileName"));
                self.step = RenameStep::Again;
                api(Method::Patch, path("sources"), Some(json!({ "fileName": file_name })))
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
        let id = enc(&self.id);
        match std::mem::replace(&mut self.step, DuplicateStep::Archived) {
            DuplicateStep::Start => {
                self.step = DuplicateStep::Head;
                api(Method::Get, format!("documents/{id}"), None)
            }
            DuplicateStep::Head => match data_of(got) {
                Ok(doc) => {
                    self.step = DuplicateStep::Version(doc.unwrap_or_default());
                    Reads::new(vec![first_version(format!("documents/{id}/versions"))])
                        .step(None)
                        .expect("one read")
                }
                Err(_) => refused(DOC_COPY_FAILED),
            },
            DuplicateStep::Version(doc) => match read(got, true) {
                Ok(version) => {
                    self.step = DuplicateStep::Made(version);
                    api(Method::Post, "documents", Some(copy_body(&copy_source(&doc))))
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
                            api(
                                Method::Post,
                                format!("documents/{}/versions", enc(&made_id)),
                                Some(copy_version_body(revision, &copy_version(&version))),
                            )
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
                    api(
                        Method::Post,
                        format!("documents/{}/archive", enc(&made_id)),
                        Some(json!({ "expectedRevision": json_number(revision) })),
                    )
                }
            },
            DuplicateStep::Archived => refused(DOC_COPY_FAILED),
        }
    }
}
