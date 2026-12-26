use crate::app::flow::{data_of, Got, Next};
use crate::app::sent;
use crate::app::App;
use crate::features::code::api::{
    events as read_events, get_actions_need, get_publish_need, messages as read_messages, outcome_failure, session as read_session,
};
use crate::features::code::constants::{MODEL_NOT_ALLOWED_MESSAGE, SEND_FAILED, SESSIONS_FAILED};
use crate::features::code::sources::session::frames::{apply_actions, apply_frame, apply_publish, apply_saved, fold_live, frame_of, Frame};
use crate::features::code::sources::session::request::{accept, is_attachment_failure, model_rejected_outcome, model_rejection, send_failure};
use crate::features::code::sources::session::thread::{fill_session, stream_gone, used_own_key, After, AfterActions, AfterPublish, Keep, Step, Then, Thread};
use crate::features::code::sources::session::view::{consent_refusal, mark_unstarted, surely_refused};
use crate::shared::api::errors::failure_text;
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use exact_runner::Store;

impl Thread {
    pub(super) fn advance(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let route = self.route.clone();
        match (std::mem::replace(&mut self.at, Step::Start), got) {
            (Step::Start, _) => {
                let slot = app.code().slot(&route);
                if let Some(text) = slot.pending.take() {
                    return self.token(Then::Send(text));
                }
                if slot.resume && !slot.view.id.is_empty() {
                    if slot.reload {
                        slot.resume = false;
                        slot.reload = false;
                        let id = slot.view.id.clone();
                        return self.load(&id);
                    }
                    return self.token(Then::Follow);
                }
                if route == "new" && slot.view.id.is_empty() {
                    slot.view.loaded = true;
                    return self.done(app);
                }
                let id = if slot.view.id.is_empty() { route } else { slot.view.id.clone() };
                self.load(&id)
            }
            (Step::Keep(Keep::Claim(mut claim), after), got) => match claim.step(&got) {
                Some(need) => {
                    self.at = Step::Keep(Keep::Claim(claim), after);
                    Next::Need(need)
                }
                None => {
                    self.at = Step::Keep(Keep::Read, after);
                    Next::Need(sent::read(&app.user_id, sent::CODE))
                }
            },
            (Step::Keep(Keep::Read, after), got) => {
                if matches!(after, After::Create(..)) {
                    let kept = sent::found(&got, &app.user_id, &route);
                    if let After::Create(text, body) = &after {
                        self.key_create(app, store, now, text, body, kept);
                    }
                }
                self.at = Step::Keep(Keep::Dir(Box::new(got)), after);
                Next::Need(sent::make_dir())
            }
            (Step::Keep(Keep::Dir(file), after), _) => {
                let slot = app.code().slot(&route);
                let kept = slot.kept.clone().filter(|_| !slot.forget);
                if slot.forget {
                    slot.forget = false;
                    if !slot.unsure {
                        slot.kept = None;
                    }
                }
                self.at = Step::Keep(Keep::Write, after);
                Next::Need(sent::write(&file, &app.user_id, &route, kept.as_ref()))
            }
            (Step::Keep(Keep::Write, after), _) => self.kept_then(app, after),
            (Step::Recall(loaded), got) => {
                let kept = sent::found(&got, &app.user_id, &route);
                let slot = app.code().slot(&route);
                slot.recalled = true;
                slot.kept = slot.kept.take().or(kept);
                self.at = Step::Loading;
                self.advance(app, store, now, *loaded)
            }
            (Step::Token(then), Got::Access(token)) => match then {
                Then::Send(text) => self.begin_send(app, store, now, token.as_deref(), text),
                Then::Follow => self.follow(app, token.as_deref()),
            },
            (Step::Creating, Got::Api(result)) => match data_of(Got::Api(result)) {
                Ok(Some(body)) => match read_session(&body) {
                    Some(session) => {
                        let default_title = app_text(app, "code.session.new", &[]);
                        let (cancel, session_id) = {
                            let slot = app.code().slot(&route);
                            slot.view.id = session.id.clone();
                            if slot.view.title.is_empty() || slot.view.title == default_title {
                                slot.view.title = session.title.clone();
                            }
                            slot.view.status = session.outcome.clone().unwrap_or_else(|| session.status.clone());
                            slot.view.model = session.model.clone().unwrap_or_default();
                            slot.view.key_source = session.key_source.clone();
                            slot.view.used_own_key = used_own_key(&session);
                            slot.view.loaded = true;
                            accept(slot);
                            slot.forget = slot.kept.is_some();
                            (slot.cancel, session.id.clone())
                        };
                        self.keep(app, After::Created(cancel, session_id))
                    }
                    None => self.fail_send(app, "", app_text(app, SEND_FAILED, &[]), None),
                },
                Ok(None) => self.fail_send(app, "", app_text(app, SEND_FAILED, &[]), None),
                Err(failure) => {
                    if surely_refused(failure.status) {
                        let slot = app.code().slot(&route);
                        mark_unstarted(slot);
                        slot.forget = slot.kept.is_some();
                    }
                    if is_attachment_failure(&failure) || failure.status == 413 {
                        let (message, id) = send_failure(&app.language, &failure);
                        let slot = app.code().slot(&route);
                        slot.view.error_attachment = id;
                        self.fail_send(app, "", message, None)
                    } else if model_rejection(&failure.code) {
                        let message = app_text(app, MODEL_NOT_ALLOWED_MESSAGE, &[]);
                        let slot = app.code().slot(&route);
                        slot.view.model_rejected = true;
                        self.fail_send(app, "", message, None)
                    } else {
                        self.fail_send(app, &failure.code, send_failure(&app.language, &failure).0, failure.user_message.clone())
                    }
                }
            },
            (Step::Loading, got @ Got::Api(Ok(_))) if !app.user_id.is_empty() && !app.code().slot(&route).recalled => {
                self.at = Step::Recall(Box::new(got));
                Next::Need(sent::read(&app.user_id, sent::CODE))
            }
            (Step::Loading, Got::Api(result)) => match data_of(Got::Api(result.clone())) {
                Ok(Some(body)) => {
                    let session = read_session(&body);
                    let messages = read_messages(&body);
                    let events = read_events(&body);
                    let zone = app.unwatched_time_zone();
                    let running = {
                        let slot = app.code().slot(&route);
                        if let Some(session) = session.as_ref() {
                            fill_session(&mut slot.view, session);
                        }
                        let language = slot.view.language.clone();
                        slot.view.error.clear();
                        slot.view.error_code.clear();
                        slot.view.error_limit.clear();
                        slot.view.error_reason.clear();
                        slot.view.error_opens_at.clear();
                        slot.view.error_key_source.clear();
                        if let Some(kept) = slot.kept.clone().filter(|kept| {
                            kept.stored_in(
                                messages
                                    .iter()
                                    .filter(|message| message.role == "user")
                                    .map(|message| (message.id.as_str(), message.body.as_str())),
                            )
                        }) {
                            slot.view.taken = kept.text;
                            slot.unsure = false;
                            accept(slot);
                            slot.forget = true;
                        }
                        apply_saved(&language, now, zone, &mut slot.view, messages, events);
                        slot.view.loaded = true;
                        slot.view.deleted = false;
                        slot.view.status == "running"
                    };
                    self.adopt_session_route(app);
                    let id = app.code().slot(&self.route).view.id.clone();
                    if !id.is_empty() {
                        app.code().slot(&self.route).view.running = running;
                        self.at = Step::Publish(AfterPublish::Open);
                        return get_publish_need(&id);
                    }
                    let slot = app.code().slot(&self.route);
                    if running {
                        slot.view.running = true;
                        self.token(Then::Follow)
                    } else {
                        fold_live(&mut slot.view);
                        slot.view.live.clear();
                        slot.view.running = false;
                        slot.view.note.clear();
                        slot.view.link.clear();
                        self.done(app)
                    }
                }
                Ok(None) => {
                    let slot = app.code().slot(&route);
                    slot.view.loaded = true;
                    slot.view.error = catalog_text(&slot.view.language, SESSIONS_FAILED, &[]);
                    self.done(app)
                }
                Err(failure) => {
                    let retry = {
                        let slot = app.code().slot(&route);
                        slot.view.loaded = true;
                        if failure.status == 404 {
                            slot.resume = false;
                            slot.reload = false;
                            slot.gone_once = false;
                            slot.reconnect_since = None;
                            slot.retries = 0;
                            slot.view.deleted = true;
                            slot.view.error.clear();
                            slot.view.error_code.clear();
                            slot.view.plan_gate = false;
                            slot.view.running = false;
                            slot.view.link.clear();
                            slot.view.note.clear();
                            false
                        } else if slot.gone_once {
                            true
                        } else {
                            slot.view.plan_gate = failure.code == "CODE_PLAN_REQUIRED";
                            slot.view.error = if slot.view.plan_gate {
                                String::new()
                            } else {
                                failure_text(&slot.view.language, &failure, SESSIONS_FAILED)
                            };
                            false
                        }
                    };
                    if retry {
                        return self.retry_load(app, now);
                    }
                    self.done(app)
                }
            },
            (Step::Publish(after), Got::Api(result)) => {
                {
                    let slot = app.code().slot(&route);
                    apply_publish(&mut slot.view, data_of(Got::Api(result)));
                    slot.view.bump();
                }
                match after {
                    AfterPublish::Open => {
                        let id = app.code().slot(&route).view.id.clone();
                        if !id.is_empty() {
                            self.at = Step::Actions(AfterActions::Open);
                            return get_actions_need(&id);
                        }
                        self.finish_open(app, now)
                    }
                    AfterPublish::Stream => {
                        let (id, dirty) = {
                            let slot = app.code().slot(&route);
                            (slot.view.id.clone(), slot.actions_dirty)
                        };
                        if dirty && !id.is_empty() {
                            let slot = app.code().slot(&route);
                            slot.actions_dirty = false;
                            self.at = Step::Actions(AfterActions::Stream);
                            return get_actions_need(&id);
                        }
                        let slot = app.code().slot(&route);
                        slot.view.running = false;
                        slot.view.link.clear();
                        self.done(app)
                    }
                }
            }
            (Step::Actions(after), Got::Api(result)) => {
                {
                    let slot = app.code().slot(&route);
                    apply_actions(&mut slot.view, data_of(Got::Api(result)));
                    slot.view.bump();
                }
                match after {
                    AfterActions::Open => self.finish_open(app, now),
                    AfterActions::Stream => {
                        let slot = app.code().slot(&route);
                        slot.view.running = false;
                        slot.view.link.clear();
                        self.done(app)
                    }
                }
            }
            (Step::Streaming, Got::Message(message)) => {
                let cancel = app.code().slot(&route).cancel;
                if cancel {
                    app.code().slot(&route).view.running = false;
                    return self.show(app);
                }
                if let Some(frame) = frame_of(&app.language, &message.data) {
                    let pending = matches!(&frame, Frame::PublishPending { .. });
                    let action_pending = matches!(&frame, Frame::ActionPending { .. });
                    let zone = app.unwatched_time_zone();
                    let slot = app.code().slot(&route);
                    if pending {
                        slot.publish_dirty = true;
                    }
                    if action_pending {
                        slot.actions_dirty = true;
                    }
                    accept(slot);
                    slot.retries = 0;
                    slot.reconnect_since = None;
                    slot.gone_once = false;
                    slot.reload = false;
                    let language = slot.view.language.clone();
                    slot.terminal = apply_frame(&language, now, zone, &mut slot.view, frame);
                }
                self.at = Step::Streaming;
                self.show(app)
            }
            (Step::Cancelling, _) => {
                let slot = app.code().slot(&route);
                slot.view.running = false;
                slot.view.stopping = false;
                slot.view.status = "cancelled".into();
                slot.view.link.clear();
                self.done(app)
            }
            (Step::Streaming, Got::Ended(outcome)) => {
                let slot = app.code().slot(&route);
                if slot.terminal || slot.cancel {
                    slot.view.running = false;
                    slot.view.link.clear();
                    let id = slot.view.id.clone();
                    if slot.publish_dirty && !id.is_empty() {
                        slot.publish_dirty = false;
                        self.at = Step::Publish(AfterPublish::Stream);
                        return get_publish_need(&id);
                    }
                    if slot.actions_dirty && !id.is_empty() {
                        slot.actions_dirty = false;
                        self.at = Step::Actions(AfterActions::Stream);
                        return get_actions_need(&id);
                    }
                    return self.done(app);
                }
                if let Some(failure) = outcome_failure(&outcome) {
                    if !slot.accepted && surely_refused(failure.status) {
                        slot.forget = slot.kept.is_some();
                    }
                    if consent_refusal(&failure.code) && !slot.accepted {
                        let message = failure_text(&slot.view.language, &failure, SEND_FAILED);
                        return self.fail_send(app, &failure.code, message, failure.user_message.clone());
                    }
                    if is_attachment_failure(&failure) || failure.status == 413 {
                        let (message, id) = send_failure(&slot.view.language, &failure);
                        if !slot.accepted {
                            mark_unstarted(slot);
                        }
                        slot.view.error_attachment = id;
                        return self.fail_send(app, "", message, None);
                    }
                }
                if matches!(&outcome, exact_runner::Outcome::Response(response) if (200..300).contains(&response.status)) {
                    accept(slot);
                }
                if model_rejected_outcome(&outcome) {
                    if !slot.accepted {
                        mark_unstarted(slot);
                    }
                    slot.view.model_rejected = true;
                    slot.view.error = catalog_text(&slot.view.language, MODEL_NOT_ALLOWED_MESSAGE, &[]);
                    slot.view.running = false;
                    slot.view.link.clear();
                    slot.view.bump();
                    return self.done(app);
                }
                if self.following && stream_gone(&outcome) {
                    if !slot.gone_once {
                        slot.gone_once = true;
                        slot.reconnect_since = Some(now);
                        slot.retries = 0;
                        slot.resume = false;
                        let id = slot.view.id.clone();
                        if !id.is_empty() {
                            return self.load(&id);
                        }
                    }
                    return self.lost(app, now);
                }
                self.lost(app, now)
            }
            _ => self.done(app),
        }
    }
}
