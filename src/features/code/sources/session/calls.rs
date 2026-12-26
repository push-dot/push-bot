use crate::app::drafts::SaveDraft;
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::chat::NEEDS_PERSON;
use crate::features::code::api::{delete_need, post_cancel, AttachmentWire};
use crate::features::code::constants::{DELETE_FAILED, SEND_FAILED};
use crate::features::code::sources::session::request::title_of;
use crate::features::code::sources::session::thread::Step;
use crate::features::code::sources::session::view::{answer, md_user_blocks, Line};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{failure_text, ApiFailure};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::sensitive::mask;
use exact_runner::Store;

pub struct Retry {
    route: String,
}

impl Retry {
    pub fn new(route: &str) -> Retry {
        Retry { route: route.into() }
    }
}

impl crate::app::flow::Flow for Retry {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let slot = app.code().slot(&self.route);
        slot.resume = true;
        slot.reload = true;
        slot.gone_once = true;
        slot.retries = 0;
        slot.reconnect_since = None;
        slot.view.error.clear();
        slot.view.error_code.clear();
        slot.view.link = "resume".into();
        slot.view.delay_ms = 0.0;
        slot.view.running = true;
        slot.view.bump();
        answer(&slot.view.clone())
    }
}

pub struct Send {
    route: String,
    text: String,
    model: String,
    key_source: String,
    attachments: Vec<String>,
    files: Vec<AttachmentWire>,
}

impl Send {
    pub fn new(route: &str, text: &str, model: &str, attachments: Vec<String>, files: Vec<AttachmentWire>) -> Send {
        Send {
            route: route.into(),
            text: text.into(),
            model: model.into(),
            key_source: String::new(),
            attachments,
            files,
        }
    }

    pub fn on_key_source(mut self, key_source: &str) -> Send {
        self.key_source = key_source.into();
        self
    }
}

impl crate::app::flow::Flow for Send {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, _got: Got) -> Next {
        let shown = mask(&self.text, now).text;
        let default_title = app_text(app, "code.session.new", &[]);
        let slot = app.code().slot(&self.route);
        if let Some(dead) = slot.unstarted_line.take() {
            slot.view.lines.retain(|line| line.id != dead);
        }
        slot.view.lines.push(Line {
            id: format!("local-{}", slot.view.lines.len() + 1),
            role: "user".into(),
            body: shown.clone(),
            blocks: md_user_blocks(&shown),
            paragraphs: vec![],
            attachments: self.files.clone(),
            plan: false,
            plan_title: String::new(),
        });
        if slot.view.title.is_empty() || slot.view.title == default_title {
            slot.view.title = title_of(&shown);
        }
        slot.pending = Some(self.text.clone());
        slot.pending_model = self.model.clone();
        slot.pending_key_source = self.key_source.clone();
        slot.pending_attachments = self.attachments.clone();
        slot.accepted = false;
        slot.unsure = false;
        slot.view.taken.clear();
        slot.view.error.clear();
        slot.view.error_code.clear();
        slot.view.error_attachment.clear();
        slot.view.error_limit.clear();
        slot.view.error_reason.clear();
        slot.view.error_opens_at.clear();
        slot.view.error_key_source.clear();
        slot.view.purchased_credits = false;
        slot.view.running = true;
        slot.view.loaded = true;
        slot.view.link = "send".into();
        slot.view.delay_ms = 0.0;
        slot.resume = false;
        slot.cancel = false;
        slot.terminal = false;
        slot.retries = 0;
        slot.reconnect_since = None;
        slot.gone_once = false;
        slot.reload = false;
        slot.publish_dirty = false;
        slot.actions_dirty = false;
        slot.view.publish_error.clear();
        slot.view.bump();
        answer(&slot.view.clone())
    }
}

pub struct Stop {
    route: String,
    at: Step,
}

impl Stop {
    pub fn new(route: &str) -> Stop {
        Stop {
            route: route.into(),
            at: Step::Start,
        }
    }
}

impl crate::app::flow::Flow for Stop {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                let slot = app.code().slot(&route);
                slot.cancel = true;
                slot.view.running = false;
                slot.view.stopping = true;
                slot.view.note.clear();
                slot.view.link.clear();
                slot.view.bump();
                let id = slot.view.id.clone();
                if id.is_empty() {
                    return answer(&slot.view.clone());
                }
                self.at = Step::Loading;
                post_cancel(&id)
            }
            (_, Got::Api(result)) => {
                let slot = app.code().slot(&route);
                let mut refused = false;
                match data_of(Got::Api(result)) {
                    Ok(_) => slot.view.status = "cancelled".into(),
                    Err(failure) => {
                        if failure.status != 409 {
                            refused = true;
                            slot.view.error_code = failure.code.clone();
                            slot.view.error = if failure.code == NEEDS_PERSON {
                                failure.user_message.clone().unwrap_or_default()
                            } else {
                                failure_text(&slot.view.language, &failure, SEND_FAILED)
                            };
                        }
                    }
                }
                slot.view.running = refused;
                slot.view.stopping = false;
                if refused {
                    slot.cancel = false;
                    slot.resume = true;
                }
                slot.view.bump();
                answer(&slot.view.clone())
            }
            _ => {
                let view = app.code().slot(&route).view.clone();
                answer(&view)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeleteStep {
    Start,
    Cancel,
    Delete,
    Wait,
    Clear,
    Done,
}

pub struct DeleteSession {
    id: String,
    stop_first: bool,
    cancel_on_busy: bool,
    cancel_ok: bool,
    tries: u32,
    at: DeleteStep,
    clear: Option<SaveDraft>,
}

impl DeleteSession {
    pub fn new(id: &str, stop_first: bool, cancel_on_busy: bool) -> DeleteSession {
        DeleteSession {
            id: id.into(),
            stop_first,
            cancel_on_busy,
            cancel_ok: true,
            tries: 0,
            at: DeleteStep::Start,
            clear: None,
        }
    }

    fn answer(&self, ok: bool, error: String, busy: bool) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::CodeDeleteResult { ok, error, busy }.to_value())))
    }

    fn fail(&mut self, app: &mut App, failure: &ApiFailure) -> Next {
        self.at = DeleteStep::Done;
        let error = failure_text(&app.language, failure, DELETE_FAILED);
        self.answer(false, error, false)
    }

    fn after_clear(&mut self, next: Next) -> Next {
        match next {
            Next::Done(_) | Next::Halt(_) => {
                self.at = DeleteStep::Done;
                self.answer(true, String::new(), false)
            }
            other => other,
        }
    }

    fn succeed(&mut self, app: &mut App, store: &mut Store, now: f64) -> Next {
        app.code().forget_session(&self.id);
        let mut clear = SaveDraft::new(&self.id, "");
        let next = clear.step(app, store, now, Got::Start);
        self.clear = Some(clear);
        self.at = DeleteStep::Clear;
        self.after_clear(next)
    }
}

impl crate::app::flow::Flow for DeleteSession {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.at {
            DeleteStep::Start => {
                if self.id.is_empty() {
                    self.at = DeleteStep::Done;
                    return self.answer(false, catalog_text(&app.language, DELETE_FAILED, &[]), false);
                }
                if self.stop_first {
                    self.at = DeleteStep::Cancel;
                    return post_cancel(&self.id);
                }
                self.at = DeleteStep::Delete;
                delete_need(&self.id)
            }
            DeleteStep::Cancel => {
                self.cancel_ok = data_of(got).is_ok();
                self.at = DeleteStep::Delete;
                delete_need(&self.id)
            }
            DeleteStep::Delete => {
                let failure = match data_of(got) {
                    Ok(_) => None,
                    Err(failure) => Some(failure),
                };
                match failure {
                    None => self.succeed(app, store, now),
                    Some(failure) if failure.status == 404 => self.succeed(app, store, now),
                    Some(failure) if failure.status == 409 && failure.code == "SESSION_BUSY" => {
                        if self.cancel_on_busy {
                            self.cancel_on_busy = false;
                            self.tries += 1;
                            self.at = DeleteStep::Cancel;
                            post_cancel(&self.id)
                        } else if !self.cancel_ok && self.tries < 30 {
                            self.tries += 1;
                            self.at = DeleteStep::Cancel;
                            post_cancel(&self.id)
                        } else if self.tries < 30 {
                            self.tries += 1;
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                self.at = DeleteStep::Wait;
                                Next::Need(Need::After(1000.0))
                            }
                            #[cfg(target_arch = "wasm32")]
                            {
                                self.at = DeleteStep::Done;
                                self.answer(false, String::new(), true)
                            }
                        } else {
                            self.at = DeleteStep::Done;
                            self.answer(false, String::new(), true)
                        }
                    }
                    Some(failure) => self.fail(app, &failure),
                }
            }
            DeleteStep::Wait => {
                self.at = DeleteStep::Delete;
                delete_need(&self.id)
            }
            DeleteStep::Clear => {
                let next = self.clear.as_mut().expect("clear flow").step(app, store, now, got);
                self.after_clear(next)
            }
            DeleteStep::Done => self.answer(false, String::new(), false),
        }
    }
}
