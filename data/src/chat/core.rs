use exact_runner::{DataError, Store, Value};

use super::card::edit_of;
use super::session::{refs_of, Outgoing, Pick};
use super::thread::{Clear, Grant, PageBack, Paged, Stop, Thread};
use crate::app::App;
use crate::infra::flow::Flow;
use crate::infra::runtime::Start;
use crate::materials::MAX_ATTACHMENTS;
use crate::shapes::{self, ContractValue};

type Started = Option<Result<Start, DataError>>;

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn number(args: &[Value], at: usize) -> f64 {
    args.get(at).and_then(Value::as_number).unwrap_or_default()
}

fn flow(f: impl Flow + 'static) -> Started {
    Some(Ok(Start::Flow(Box::new(f))))
}

struct Change {
    bot: String,
    change: Option<Box<dyn FnOnce(&mut App, &str, f64) + Send>>,
}

impl Flow for Change {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, _got: crate::infra::flow::Got) -> crate::infra::flow::Next {
        if let Some(change) = self.change.take() {
            change(app, &self.bot, now);
        }
        let view = app.chat().sessions.of(&self.bot).view(now, "");
        crate::infra::flow::Next::Done(crate::infra::flow::Reply::Answer(Ok(view.to_value())))
    }
}

fn now_flow(bot: String, change: impl FnOnce(&mut App, &str, f64) + Send + 'static) -> Started {
    flow(Change {
        bot,
        change: Some(Box::new(change)),
    })
}

pub fn outgoing(app: &mut App, bot: &str, text: &str, quick: Option<(String, String)>) -> Outgoing {
    let asked: Vec<(String, String)> = quick
        .as_ref()
        .filter(|(_, d)| !d.is_empty())
        .map(|(_, d)| vec![("document".to_string(), d.clone())])
        .unwrap_or_default();
    let mut staged = app.library().stage.take(bot);
    let keep = MAX_ATTACHMENTS.saturating_sub(asked.len());
    let drop = staged.len().saturating_sub(keep);
    staged.drain(..drop);
    let file = staged.iter().find_map(|a| a.file.clone());
    let mut attachments = refs_of(&staged);
    attachments.extend(asked);
    Outgoing {
        text: text.into(),
        attachments,
        intent: quick.map(|(intent, _)| intent),
        file,
        chips: (!staged.is_empty()).then(|| staged.iter().map(|a| a.title.clone()).collect()),
    }
}

pub fn start(_app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Started {
    let bot = text(args, 0);
    match source {
        "chatThread" => flow(Thread::new(&bot, number(args, 1))),
        "chatSend" => {
            let text = text(args, 1);
            now_flow(bot, move |app, bot, at| {
                let body = outgoing(app, bot, &text, None);
                app.chat().sessions.of(bot).send(body, at);
            })
        }
        "chatAnswer" => {
            let pick = Pick {
                surface_id: text(args, 1),
                option_id: text(args, 2),
                option_ids: args.get(3).and_then(Vec::<String>::from_value).unwrap_or_default(),
            };
            now_flow(bot, move |app, bot, at| app.chat().sessions.of(bot).answer(pick, at))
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
        "chatStop" => flow(Stop::new(&bot)),
        "chatClear" => flow(Clear::new(&bot)),
        "chatGrant" => flow(Grant::new(&bot)),
        "chatOlder" => flow(PageBack::new(&bot, number(args, 2), &text(args, 3), Paged::Older)),
        "chatMarked" => flow(PageBack::new(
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
