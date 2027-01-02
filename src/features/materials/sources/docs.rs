use exact_runner::Store;
use serde_json::Value;

use super::one;
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::applications::application;
use crate::features::applications::{posting_id_of, source_url_of};
use crate::features::chat::{block_shape, line_depth};
use crate::features::materials::api::{
    archive_document, delete_document_share, first_of, first_version, first_version_of, get_application, get_document, get_file_material, get_first_version,
    get_job, get_profile, get_source, get_source_head, patch_document_title, patch_source_name, post_base_profile, post_document, post_document_share,
    post_profile, post_version,
};
use crate::features::materials::constants::{ARCHIVED, REVISION_CONFLICT};
use crate::features::materials::{
    avatar_src, body_of, copy_body, copy_version_body, document_view, file_size, file_view, grouped, job_settled, job_stopped, job_tenure_line, marked_blocks,
    missing_doc, plain_text, removed_original_notice, renamed_file_name, without_rules, CopyBlock, CopySource, CopyVersion, DocBody, DocFacts, DocLine,
    DocView, DocWho, PostingLinks, UNREADABLE_SOURCE,
};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::infra::language::{app_language, app_text};
use crate::shared::utils::links::posting_links;
use crate::shared::utils::number::js_number;
use crate::shared::utils::time::{clock_text_in, month_day_in, Zone};

fn is_missing(f: &ApiFailure) -> bool {
    matches!(f.kind, ErrorKind::NotFound | ErrorKind::Forbidden | ErrorKind::Invalid)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn opt_text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn lines(v: Vec<DocLine>) -> Vec<shapes::DocLine> {
    v.into_iter().map(|l| shapes::DocLine { id: l.id, text: l.text }).collect()
}

fn plain_lines(v: Vec<DocLine>) -> Vec<shapes::DocLine> {
    v.into_iter()
        .map(|l| shapes::DocLine {
            id: l.id,
            text: plain_text(&l.text),
        })
        .collect()
}

pub fn marks(sections: Vec<shapes::DocSection>, careers: Vec<shapes::ProfileCareer>, projects: Vec<shapes::ProfileProject>) -> Steps {
    let texts = sections
        .into_iter()
        .flat_map(|s| s.lines)
        .chain(careers.into_iter().flat_map(|c| c.lines))
        .map(|line| line.text)
        .chain(projects.into_iter().map(|p| p.description));
    let mut items: Vec<shapes::DocMark> = vec![];
    for value in texts {
        let blocks = marked_blocks(&value);
        if !blocks.is_empty() && !items.iter().any(|item| item.value == value) {
            items.push(shapes::DocMark {
                depth: f64::from(line_depth(&value)),
                blocks: blocks.into_iter().map(block_shape).collect(),
                value,
            });
        }
    }
    Steps::new(vec![], move |_, _, _, _| Ok(shapes::DocMarks { items: items.clone() }.to_value()))
}

fn shape(v: DocView) -> shapes::DocView {
    shapes::DocView {
        found: v.found,
        kind: v.kind,
        id: v.id,
        title: v.title,
        doc_kind: v.doc_kind,
        kind_label: v.kind_label,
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
        headline: plain_lines(v.headline),
        intro: without_rules(&v.intro),
        careers: v
            .careers
            .into_iter()
            .map(|c| shapes::ProfileCareer {
                id: c.id,
                company: plain_text(&c.company),
                role: plain_text(&c.role),
                period: plain_text(&c.period),
                lines: lines(grouped(c.lines)),
                ended: c.ended,
            })
            .collect(),
        projects: v
            .projects
            .into_iter()
            .map(|p| shapes::ProfileProject {
                id: p.id,
                name: plain_text(&p.name),
                description: p.description,
            })
            .collect(),
        skills: plain_lines(v.skills),
        sections: v
            .sections
            .into_iter()
            .map(|s| shapes::DocSection {
                id: s.id,
                kind: s.kind,
                heading: plain_text(&s.heading),
                lines: lines(grouped(s.lines)),
            })
            .collect(),
        is_copy: v.is_copy,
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
    let language = app_language(app);
    let body = version.as_ref().map(|v| body_of(language, &v["content"], &blocks_text(v))).unwrap_or_default();
    let me = me.unwrap_or(Value::Null);
    let who = DocWho {
        name: text(&me, "displayName"),
        avatar: avatar_src(opt_text(&me, "avatarUrl"), &format!("{}/", app.auth.base)),
        job_line: job_tenure_line(language, opt_text(&me, "jobCategory"), me.get("tenureYears").and_then(Value::as_f64)),
    };
    let headline = if body.headline.is_empty() {
        text(&me, "headline")
    } else {
        body.headline.clone()
    };
    let has_posting = truthy(doc.get("applicationId"));
    let is_copy = opt_text(doc, "baseDocumentId").is_some_and(|id| !id.is_empty());
    Ok(shape(document_view(
        language,
        DocFacts {
            id,
            title: &text(doc, "title"),
            doc_kind: &text(doc, "kind"),
            has_posting,
            is_copy,
            posting: posting.as_ref(),
            making,
            make_failed,
        },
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
                Ok(source) => view(file_view(app_language(app), &self.id, &text(&source.unwrap_or_default(), "fileName"))),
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
                    name(true, file_view(app_language(_app), &self.id, &text(&v, "fileName")).title)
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

fn original(state: &str, mime_type: &str, size: f64, notice: String) -> Result<exact_runner::Value, ApiFailure> {
    Ok(shapes::DocPreview {
        state: state.into(),
        mime_type: mime_type.into(),
        size_label: if size > 0.0 { file_size(size) } else { String::new() },
        notice,
    }
    .to_value())
}

pub fn paper(kind: &str, id: &str) -> Steps {
    if kind != "file" {
        return Steps::new(vec![], |_, _, _, _| original("none", "", 0.0, String::new()));
    }
    Steps::new(vec![get_source_head(id), get_file_material(id)], |app, _, _, got| {
        let mut got = got.into_iter();
        let head = got.next().unwrap_or(Ok(None));
        let facts = got.next().and_then(Result::ok).flatten().unwrap_or_default();
        let state = match &head {
            Ok(Some(h)) if opt_text(h, "textQuality") == Some("UNREADABLE") => "unreadable",
            Ok(_) => "ready",
            Err(_) => "failed",
        };
        let mime_type = text(&facts, "mimeType");
        let notice = match &head {
            Ok(Some(h)) => removed_original_notice(
                app_language(app),
                crate::shared::utils::sensitive::removed_reason(h).as_deref(),
                &mime_type,
                opt_text(h, "fileName").unwrap_or_default(),
            ),
            _ => String::new(),
        };
        original(state, &mime_type, facts.get("size").and_then(Value::as_f64).unwrap_or_default(), notice)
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
            Err(_) => value(false, &app_text(app, "materials.setBase.failed", &[]), "", ""),
        })
    })
}

fn share_expiry(language: &str, iso: &str, zone: Zone) -> String {
    zone.parse(iso)
        .map(|at| format!("{} {}", month_day_in(language, &at), clock_text_in(language, &at)))
        .unwrap_or_default()
}

pub fn share_link(id: &str) -> Steps {
    Steps::new(vec![post_document_share(id)], move |app, _, _, got| {
        let zone = app.zone;
        Ok(match one(got) {
            Ok(Some(body)) => shapes::DocShareLink {
                ok: true,
                error: String::new(),
                path: text(&body, "path"),
                token: text(&body, "token"),
                expires_at: share_expiry(app_language(app), &text(&body, "expiresAt"), zone),
            },
            _ => shapes::DocShareLink {
                ok: false,
                error: app_text(app, "materials.share.linkFailed", &[]),
                path: String::new(),
                token: String::new(),
                expires_at: String::new(),
            },
        }
        .to_value())
    })
}

pub fn revoke_share(id: &str) -> Steps {
    Steps::new(vec![delete_document_share(id)], move |app, _, _, got| {
        Ok(match one(got) {
            Ok(body) => shapes::DocShareRevoke {
                ok: true,
                error: String::new(),
                revoked: body.as_ref().and_then(|b| b.get("revoked")).and_then(Value::as_bool).unwrap_or(true),
            },
            Err(_) => shapes::DocShareRevoke {
                ok: false,
                error: app_text(app, "materials.share.revokeFailed", &[]),
                revoked: false,
            },
        }
        .to_value())
    })
}

pub fn convert(id: &str) -> Steps {
    Steps::new(vec![post_profile(id)], |app, _, _, got| {
        let made = match one(got) {
            Err(f) if f.code == UNREADABLE_SOURCE => {
                return Ok(value(false, &app_text(app, "materials.docUnreadable", &[]), "", ""));
            }
            made => made.ok().flatten().unwrap_or_default(),
        };
        Ok(match opt_text(&made, "documentId").filter(|d| !d.is_empty()) {
            Some(document_id) => value(true, "", document_id, opt_text(&made, "jobId").unwrap_or_default()),
            None => value(false, &app_text(app, "materials.makeFailed", &[]), "", ""),
        })
    })
}

pub(super) fn current_revision(f: &ApiFailure) -> f64 {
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
                    return refused(&app_text(_app, "materials.rename.failed", &[]));
                }
                self.step = RenameStep::Again;
                self.write(current)
            }
            (RenameStep::Write(_) | RenameStep::Again, Ok(_)) => done("", ""),
            _ => refused(&app_text(_app, "materials.rename.failed", &[])),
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
                Err(_) => refused(&app_text(_app, "materials.copy.failed", &[])),
            },
            DuplicateStep::Version(doc) => match first_version_of(got) {
                Ok(version) => {
                    self.step = DuplicateStep::Made(version);
                    post_document(copy_body(app_language(_app), &copy_source(&doc)))
                }
                Err(_) => refused(&app_text(_app, "materials.copy.failed", &[])),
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
                Err(_) => refused(&app_text(_app, "materials.copy.failed", &[])),
            },
            DuplicateStep::Copied { id: made_id, revision } => match data_of(got) {
                Ok(_) => done(&made_id, ""),
                Err(_) => {
                    self.step = DuplicateStep::Archived;
                    archive_document(&made_id, revision)
                }
            },
            DuplicateStep::Archived => refused(&app_text(_app, "materials.copy.failed", &[])),
        }
    }
}
