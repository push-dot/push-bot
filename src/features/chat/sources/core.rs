use exact_runner::{DataError, Store, Value};

use super::card::edit_of;
use super::owned::ChatFlow;
use super::session::{refs_of, Outgoing, Pick};
use super::sweep::Sweep;
use super::thread::{Clear, Grant, Handover, PageBack, Paged, Resend, RetryAnswer, Stop, Thread};
use crate::app::App;
use crate::app::UPLOAD_TOPIC;
use crate::features::materials::MAX_ATTACHMENTS;
use crate::shapes::{self, ContractValue};
use crate::shared::utils::sensitive::mask;

type Started = Option<Result<super::owned::Started, DataError>>;

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn number(args: &[Value], at: usize) -> f64 {
    args.get(at).and_then(Value::as_number).unwrap_or_default()
}

fn flow(f: impl ChatFlow + 'static) -> Started {
    super::owned::logged(f)
}

fn plain(f: impl ChatFlow + 'static) -> Started {
    super::owned::plain(f)
}

struct Change {
    bot: String,
    change: Option<Box<dyn FnOnce(&mut App, &str, f64) + Send>>,
}

impl ChatFlow for Change {
    fn again(&mut self, app: &mut App, now: f64) -> Option<crate::app::flow::Next> {
        let mut again = Change {
            bot: self.bot.clone(),
            change: None,
        };
        Some(again.run(app, now))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, _got: crate::app::flow::Got) -> crate::app::flow::Next {
        self.run(app, now)
    }
}

impl Change {
    fn run(&mut self, app: &mut App, now: f64) -> crate::app::flow::Next {
        if let Some(change) = self.change.take() {
            change(app, &self.bot, now);
        }
        let language = crate::shared::infra::language::app_language(app).to_string();
        let (mut view, last_event_at, last_byte_at) = {
            let s = app.chat().sessions.of(&self.bot);
            (s.view(&language, now, ""), s.state.liveness.last_event_at, s.state.liveness.last_byte_at)
        };
        view.diagnostics_pending = app.startup.send_dirty;
        view.last_event_at = last_event_at;
        view.last_byte_at = last_byte_at;
        crate::app::flow::Next::Done(crate::app::flow::Reply::Answer(Ok(view.to_value())))
    }
}

fn now_flow(bot: String, change: impl FnOnce(&mut App, &str, f64) + Send + 'static) -> Started {
    flow(Change {
        bot,
        change: Some(Box::new(change)),
    })
}

fn now_flow_plain(bot: String, change: impl FnOnce(&mut App, &str, f64) + Send + 'static) -> Started {
    plain(Change {
        bot,
        change: Some(Box::new(change)),
    })
}

pub fn outgoing(app: &mut App, bot: &str, text: &str, quick: Option<(String, String)>, now: f64) -> Outgoing {
    let asked: Vec<(String, String)> = quick
        .as_ref()
        .filter(|(_, d)| !d.is_empty())
        .map(|(_, d)| vec![("document".to_string(), d.clone())])
        .unwrap_or_default();
    let mut staged = app.library().stage.take(bot);
    let keep = MAX_ATTACHMENTS.saturating_sub(asked.len());
    let drop = staged.len().saturating_sub(keep);
    let dropped: Vec<_> = staged.drain(..drop).collect();
    app.library().stage.discard(dropped);
    let file = staged.iter().find_map(|a| a.file.clone());
    let scan = staged.iter().find(|a| a.file.is_some()).and_then(|a| a.scan.clone());
    let mut attachments = refs_of(&staged);
    attachments.extend(asked);
    Outgoing {
        text: mask(text, now).text,
        attachments,
        intent: quick.map(|(intent, _)| intent),
        file,
        scan,
        chips: (!staged.is_empty()).then(|| staged.iter().map(|a| mask(&a.title, now).text).collect()),
        key: String::new(),
        upload_key: String::new(),
        restored: false,
        tapped_at: 0.0,
        known_turns: None,
    }
}

pub fn upload_key(app: &mut App, store: &Store, bot: &str) -> String {
    let has_file = app.library().stage.peek(bot).iter().any(|staged| staged.file.is_some());
    if has_file {
        app.auth.key(store)
    } else {
        String::new()
    }
}

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Started {
    let bot = text(args, 0);
    match source {
        "chatThread" => {
            store.observe_topic(UPLOAD_TOPIC);
            plain(Sweep::before(Thread::new(&bot, number(args, 1))))
        }
        "chatSend" => {
            let text = text(args, 1);
            let upload_key = upload_key(app, store, &bot);
            let key = app.auth.key(store);
            now_flow(bot, move |app, bot, at| {
                let mut body = outgoing(app, bot, &text, None, at);
                body.upload_key = upload_key;
                body.key = key;
                app.chat().sessions.of(bot).send(body, at);
            })
        }
        "chatResend" => flow(Resend::new(&bot, &text(args, 1))),
        "chatConsentDeclined" => now_flow(bot, move |app, bot, at| {
            let s = app.chat().sessions.of(bot);
            let Some(body) = s.consent.take() else {
                return;
            };
            let id = if s.consent_id.is_empty() {
                s.sending_id.clone()
            } else {
                s.consent_id.clone()
            };
            s.consent_id = String::new();
            if s.sending.is_none() {
                s.sending = Some(body.clone());
                s.sending_id = id.clone();
                s.sending_key = body.key.clone();
                s.mark_errors();
            }
            s.fail_sending(at, Some(403), Some("consent_declined".into()), true);
            let held: Vec<_> = s.held.drain(..).collect();
            for body in held {
                s.sent += 1;
                let local = format!("local-{}", s.sent);
                s.fail_body(local, body, at, Some(403), Some("consent_declined".into()), true);
            }
            s.version += 1.0;
            let diags = s.take_send_diags();
            for diag in diags {
                crate::app::diagnostics::note_send(app, diag.into());
            }
        }),
        "chatRetryAnswer" => flow(RetryAnswer::new(&bot, &text(args, 1))),
        "chatReconnectTick" => {
            let clock = number(args, 1);
            let relative = number(args, 2);
            now_flow_plain(bot, move |app, bot, now| {
                let at = if clock > 0.0 { clock } else { now };
                let s = app.chat().sessions.of(bot);
                s.tick_at(at, relative, now);
                let diags = s.take_send_diags();
                for diag in diags {
                    crate::app::diagnostics::note_send(app, diag.into());
                }
            })
        }
        "chatReread" => now_flow(bot, move |app, bot, _at| {
            let s = app.chat().sessions.of(bot);
            s.state.liveness.reread_ms = 1.0;
            s.state.liveness.reread_key += 1.0;
            s.version += 1.0;
        }),
        "chatWriteDiagnostics" => now_flow(bot, move |_app, _bot, _at| {}),
        "chatAnswer" => {
            let pick = Pick {
                surface_id: text(args, 1),
                option_id: text(args, 2),
                option_ids: args.get(3).and_then(Vec::<String>::from_value).unwrap_or_default(),
            };
            now_flow(bot, move |app, bot, at| app.chat().sessions.of(bot).answer(pick, at))
        }
        "chatHandover" => flow(Handover::new(&bot, &text(args, 1))),
        "chatEvidenceAnswer" => {
            let pick = Pick {
                surface_id: text(args, 1),
                option_id: text(args, 2),
                option_ids: args.get(3).and_then(Vec::<String>::from_value).unwrap_or_default(),
            };
            now_flow(bot, move |app, bot, at| app.chat().sessions.of(bot).answer_evidence(pick, at))
        }
        "chatCardEdit" => {
            let edits: Vec<_> = args
                .get(2)
                .and_then(Vec::<shapes::A2uiEdit>::from_value)
                .unwrap_or_default()
                .iter()
                .map(edit_of)
                .collect();
            let surface = text(args, 1);
            now_flow(bot, move |app, bot, _| app.chat().sessions.of(bot).edit(&surface, edits))
        }
        "chatFlush" => now_flow(bot, |app, bot, at| app.chat().sessions.of(bot).flush(at)),
        "chatQuickStartSend" => {
            let key = text(args, 1);
            let go_seq = number(args, 2) as u64;
            let ready_key = format!("{bot}/{key}/{go_seq}");
            now_flow(bot, move |app, bot, at| {
                if let Some(body) = app.chat().quick_ready.remove(&ready_key) {
                    app.chat().sessions.of(bot).send(body, at);
                }
            })
        }
        "chatStop" => flow(Stop::new(&bot)),
        "chatClear" => flow(Clear::new(&bot)),
        "chatGrant" => flow(Grant::new(&bot, &text(args, 1))),
        "chatOlder" => plain(PageBack::new(&bot, number(args, 2), &text(args, 3), Paged::Older)),
        "chatMarked" => plain(PageBack::new(
            &bot,
            number(args, 5),
            &text(args, 2),
            Paged::Marked {
                query: text(args, 1),
                ordinal: number(args, 3),
            },
        )),
        _ => None,
    }
}
