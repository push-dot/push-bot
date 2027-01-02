use super::super::owned::ChatFlow;
use super::super::sweep::next_delete;
use super::{answer, change_state, staged_key};
use crate::app::flow::{Got, Next, Reply};
use crate::app::App;
use crate::features::chat::api::{post_undo, read_change};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ErrorKind;
use crate::shared::infra::language::app_text;
use exact_runner::Store;

pub(super) struct Unstage {
    pub(super) bot: String,
    pub(super) key: String,
}

impl ChatFlow for Unstage {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            app.library().stage.unstage(&self.bot, |a| staged_key(a) == self.key);
        }
        next_delete(app).unwrap_or_else(|| Next::Done(Reply::Answer(Ok(shapes::DoneShapes { ok: true }.to_value()))))
    }
}

pub struct CopiedLink {
    pub(super) bot: String,
}

impl ChatFlow for CopiedLink {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::{Need, Next};
        let url = match app.chat().copied.get(&self.bot) {
            Some(super::Copied::Reading(id)) => return Next::Need(Need::Read(*id)),
            Some(super::Copied::Read(url)) => url.clone(),
            None => String::new(),
        };
        let label = crate::features::chat::without_scheme(&url).to_string();
        Next::Done(Reply::Answer(answer(shapes::CopiedLink { url, label })))
    }
}

pub struct Undo {
    id: String,
    reading: bool,
}

impl Undo {
    pub(super) fn new(id: &str) -> Undo {
        Undo { id: id.into(), reading: false }
    }
}

impl ChatFlow for Undo {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::{data_of, Got, Next};
        let view = |state: &str, error: &str| {
            Next::Done(Reply::Answer(answer(shapes::ChangeView {
                id: self.id.clone(),
                state: state.into(),
                error: error.into(),
            })))
        };
        if got == Got::Start {
            return post_undo(&self.id);
        }
        let result = data_of(got);
        if self.reading {
            return match change_state(&result) {
                Ok(state) => view(state, ""),
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            };
        }
        match result {
            Ok(_) => view("done", ""),
            Err(f) if f.kind == ErrorKind::Conflict => {
                self.reading = true;
                read_change(&self.id)
            }
            Err(_) => view("open", &app_text(_app, "chat.error.tryLater", &[])),
        }
    }
}
