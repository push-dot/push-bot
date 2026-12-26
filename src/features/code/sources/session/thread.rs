use crate::app::drafts::Claim;
use crate::app::flow::{Got, Need, Next};
use crate::app::sent::Kept;
use crate::app::App;
use crate::features::chat::NEEDS_PERSON;
use crate::features::code::api::{active_stream, get_one, message_stream, outcome_failure, post_cancel, post_create, SessionWire};
use crate::features::code::constants::{SEND_FAILED, STREAM_LOST, STREAM_LOST_CODE};
use crate::features::code::sources::keys;
use crate::features::code::sources::session::frames::fold_live;
use crate::features::code::sources::session::request::{title_of, with_attachments, with_key_source, with_model};
use crate::features::code::sources::session::view::{answer, clear_consent_send, consent_refusal, emit, View};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::resume::next_resume_ms;
use exact_runner::Store;
use serde_json::{json, Value as Json};

mod advance;

pub(super) enum Then {
    Send(String),
    Follow,
}

pub(super) enum AfterPublish {
    Open,
    Stream,
}

pub(super) enum AfterActions {
    Open,
    Stream,
}

pub(super) enum Step {
    Start,
    Token(Then),
    Creating,
    Loading,
    Publish(AfterPublish),
    Actions(AfterActions),
    Cancelling,
    Streaming,
    Keep(Keep, After),
    Recall(Box<Got>),
}

pub(super) enum Keep {
    Claim(Claim),
    Read,
    Dir(Box<Got>),
    Write,
}

pub(super) enum After {
    Create(String, Json),
    Message(String, Json, Option<String>),
    Created(bool, String),
    Done,
}

pub struct Thread {
    route: String,
    at: Step,
    following: bool,
}

impl Thread {
    pub fn new(route: &str) -> Thread {
        Thread {
            route: route.into(),
            at: Step::Start,
            following: false,
        }
    }

    fn done(&self, app: &mut App) -> Next {
        let view = app.code().slot(&self.route).view.clone();
        answer(&view)
    }

    fn adopt_session_route(&mut self, app: &mut App) {
        let id = app.code().slot(&self.route).view.id.clone();
        if id.is_empty() || self.route == id {
            return;
        }
        app.code().rename_slot(&self.route, &id);
        self.route = id;
    }

    fn show(&self, app: &mut App) -> Next {
        let slot = app.code().slot(&self.route);
        slot.view.bump();
        emit(&slot.view.clone())
    }

    fn token(&mut self, then: Then) -> Next {
        self.at = Step::Token(then);
        Next::Need(Need::Token(false))
    }

    fn key_create(&self, app: &mut App, store: &Store, now: f64, text: &str, body: &Json, filed: Option<Kept>) {
        let held = app.code().slot(&self.route).kept.clone().filter(|kept| kept.body.is_some()).or(filed);
        let next = Kept::create(app, store, now, held.as_ref(), text, body);
        let slot = app.code().slot(&self.route);
        slot.unsure = held.is_some_and(|held| held.key == next.key && held.raw.is_none() && next.text != text);
        slot.kept = Some(next);
    }

    fn keep(&mut self, app: &mut App, after: After) -> Next {
        if app.user_id.is_empty() {
            return self.kept_then(app, after);
        }
        let (claim, need) = Claim::new(&app.user_id);
        self.at = Step::Keep(Keep::Claim(claim), after);
        Next::Need(need)
    }

    fn kept_then(&mut self, app: &mut App, after: After) -> Next {
        match after {
            After::Create(_, body) => {
                let key = app.code().slot(&self.route).kept.as_ref().map(|kept| kept.key.clone()).unwrap_or_default();
                self.at = Step::Creating;
                post_create(body, &key)
            }
            After::Message(id, body, token) => self.open_stream(message_stream(app, &id, &body, token.as_deref())),
            After::Created(cancel, session_id) => {
                self.adopt_session_route(app);
                if cancel {
                    self.at = Step::Cancelling;
                    return post_cancel(&session_id);
                }
                self.token(Then::Follow)
            }
            After::Done => self.done(app),
        }
    }

    fn open_stream(&mut self, request: exact_runner::Request) -> Next {
        self.at = Step::Streaming;
        Next::Need(Need::Stream(request))
    }

    fn follow(&mut self, app: &mut App, token: Option<&str>) -> Next {
        self.following = true;
        let slot = app.code().slot(&self.route);
        let id = slot.view.id.clone();
        slot.resume = false;
        slot.reload = false;
        slot.terminal = false;
        slot.view.link.clear();
        slot.view.running = true;
        if id.is_empty() {
            slot.view.error = catalog_text(&slot.view.language, SEND_FAILED, &[]);
            slot.view.running = false;
            return self.done(app);
        }
        let seq_n = slot.view.seq;
        self.open_stream(active_stream(app, &id, seq_n, token))
    }

    fn begin_send(&mut self, app: &mut App, store: &Store, now: f64, token: Option<&str>, text: String) -> Next {
        self.following = false;
        let default_title = app_text(app, "code.session.new", &[]);
        let slot = app.code().slot(&self.route);
        slot.terminal = false;
        slot.cancel = false;
        slot.retries = 0;
        slot.reconnect_since = None;
        slot.gone_once = false;
        slot.reload = false;
        slot.view.error.clear();
        slot.view.error_code.clear();
        slot.view.error_limit.clear();
        slot.view.error_reason.clear();
        slot.view.error_opens_at.clear();
        slot.view.error_key_source.clear();
        slot.view.model_rejected = false;
        slot.view.publish_error.clear();
        slot.view.purchased_credits = false;
        slot.view.stopping = false;
        slot.view.status.clear();
        slot.publish_dirty = false;
        slot.actions_dirty = false;
        slot.view.running = true;
        slot.view.link.clear();
        let model = slot.pending_model.clone();
        let attachments = slot.pending_attachments.clone();
        let key_source = slot.pending_key_source.clone();
        if slot.view.id.is_empty() {
            let body = with_attachments(with_model(json!({ "title": title_of(&text), "text": text }), &model), &attachments);
            let body = with_key_source(body, &key_source);
            if app.user_id.is_empty() {
                self.key_create(app, store, now, &text, &body, None);
            }
            return self.keep(app, After::Create(text, body));
        }
        let id = slot.view.id.clone();
        let body = with_key_source(with_attachments(with_model(json!({ "text": text }), &model), &attachments), &key_source);
        let known = slot
            .view
            .lines
            .iter()
            .filter(|line| !line.id.starts_with("local-"))
            .map(|line| line.id.clone())
            .collect();
        slot.kept = Some(Kept::message(now, &text, known));
        let _ = store;
        self.keep(app, After::Message(id, body, token.map(str::to_string)))
    }

    fn retry(&mut self, app: &mut App, now: f64, reload: bool) -> Next {
        let route = self.route.clone();
        let stop = {
            let slot = app.code().slot(&route);
            slot.terminal || slot.cancel
        };
        if stop {
            let slot = app.code().slot(&route);
            slot.resume = false;
            slot.reload = false;
            slot.view.running = false;
            slot.view.link.clear();
            return self.done(app);
        }
        let slot = app.code().slot(&route);
        let since = slot.reconnect_since.unwrap_or(now);
        let Some(delay) = next_resume_ms(slot.retries, (now - since).max(0.0)) else {
            slot.resume = false;
            slot.reload = false;
            slot.retries = 0;
            slot.reconnect_since = None;
            slot.gone_once = false;
            slot.view.running = false;
            slot.view.link.clear();
            slot.view.note.clear();
            slot.view.error_code = STREAM_LOST_CODE.into();
            slot.view.error = catalog_text(&slot.view.language, STREAM_LOST, &[]);
            slot.view.bump();
            return answer(&slot.view.clone());
        };
        slot.retries += 1;
        slot.reconnect_since = Some(since);
        slot.resume = true;
        slot.reload = reload;
        slot.view.running = true;
        slot.view.link = "resume".into();
        slot.view.delay_ms = delay;
        slot.view.bump();
        answer(&slot.view.clone())
    }

    fn lost(&mut self, app: &mut App, now: f64) -> Next {
        self.retry(app, now, false)
    }

    fn retry_load(&mut self, app: &mut App, now: f64) -> Next {
        self.retry(app, now, true)
    }

    fn fail_send(&mut self, app: &mut App, code: &str, message: String, user_message: Option<String>) -> Next {
        let slot = app.code().slot(&self.route);
        if consent_refusal(code) {
            clear_consent_send(slot);
            return self.done(app);
        }
        slot.view.error_code = code.into();
        slot.view.error_limit.clear();
        slot.view.error_reason.clear();
        slot.view.error_opens_at.clear();
        slot.view.error_key_source.clear();
        let own = slot.pending_key_source == "OWN_KEY" || (slot.pending_key_source.is_empty() && slot.view.key_source == "OWN_KEY");
        let model = if slot.pending_model.is_empty() {
            &slot.view.model
        } else {
            &slot.pending_model
        };
        let keyed = keys::refusal_text(&slot.view.language, code, "", model, own);
        slot.view.error = match keyed {
            Some(text) => text,
            None if code == NEEDS_PERSON => user_message.unwrap_or_default(),
            None => message,
        };
        slot.view.running = false;
        slot.view.stopping = false;
        slot.view.loaded = true;
        slot.view.link.clear();
        slot.view.bump();
        self.done(app)
    }

    fn finish_open(&mut self, app: &mut App, now: f64) -> Next {
        let (running, gone_once) = {
            let slot = app.code().slot(&self.route);
            (slot.view.running, slot.gone_once)
        };
        if running {
            if gone_once {
                return self.lost(app, now);
            }
            return self.token(Then::Follow);
        }
        let slot = app.code().slot(&self.route);
        slot.gone_once = false;
        slot.reload = false;
        slot.reconnect_since = None;
        slot.retries = 0;
        fold_live(&mut slot.view);
        slot.view.live.clear();
        slot.view.running = false;
        slot.view.note.clear();
        slot.view.link.clear();
        self.done(app)
    }

    fn load(&mut self, id: &str) -> Next {
        self.at = Step::Loading;
        get_one(id)
    }
}

impl crate::app::flow::Flow for Thread {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let next = self.advance(app, store, now, got);
        if matches!(next, Next::Done(_)) && app.code().slot(&self.route).forget {
            return self.keep(app, After::Done);
        }
        next
    }
}

pub(super) fn ended_no_active_stream(outcome: &exact_runner::Outcome) -> bool {
    match outcome {
        exact_runner::Outcome::Response(response) if response.status == 409 => {
            outcome_failure(outcome).is_some_and(|failure| failure.code == "NO_ACTIVE_STREAM")
        }
        exact_runner::Outcome::Failed { message, .. } => message.contains("NO_ACTIVE_STREAM") || message.contains("no active stream"),
        _ => false,
    }
}

fn stream_gone(outcome: &exact_runner::Outcome) -> bool {
    ended_no_active_stream(outcome)
        || matches!(outcome, exact_runner::Outcome::Response(response) if response.status == 204 || response.status == 404)
        || matches!(
            outcome,
            exact_runner::Outcome::Failed {
                kind: exact_runner::FailureKind::NotFound,
                ..
            }
        )
}

pub(super) fn used_own_key(session: &SessionWire) -> bool {
    session.used_own_key.unwrap_or(session.key_source == "OWN_KEY")
}

fn fill_session(view: &mut View, session: &SessionWire) {
    view.id = session.id.clone();
    view.title = session.title.clone();
    view.status = session.outcome.clone().unwrap_or_else(|| session.status.clone());
    view.model = session.model.clone().unwrap_or_default();
    view.key_source = session.key_source.clone();
    view.used_own_key = used_own_key(session);
    view.from_bot_plan = session.is_bot_plan();
}
