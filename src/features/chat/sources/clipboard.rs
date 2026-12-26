use exact_runner::Store;

use super::owned::ChatFlow;
use crate::app::flow::{Got, Need, Next, Reply};
use crate::app::App;
use crate::features::chat::copied_link;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::native::clipboard::{read_text, read_text_reply};

pub struct ClipboardText;

impl ChatFlow for ClipboardText {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let text = match got {
            Got::Start => return Next::Need(Need::Native(read_text())),
            Got::Native(outcome) => read_text_reply(&outcome).unwrap_or_default(),
            _ => String::new(),
        };
        Next::Done(Reply::Answer(Ok(text.to_value())))
    }
}

pub struct ReadClipboard {
    pub(super) bot: String,
    pub(super) link: bool,
    pub(super) id: u64,
    pub(super) pasted: Option<String>,
}

impl ChatFlow for ReadClipboard {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::{Got, Need, Next};
        let done = Next::Done(Reply::Answer(Ok(shapes::DoneShapes { ok: true }.to_value())));
        if got == Got::Start {
            let chat = app.chat();
            if !self.link {
                chat.copied.insert(self.bot.clone(), super::Copied::Read(String::new()));
                return done;
            }
            if let Some(text) = self.pasted.take() {
                chat.copied.insert(self.bot.clone(), super::Copied::Read(copied_link(&text)));
                return done;
            }
            chat.reads += 1;
            self.id = chat.reads;
            chat.copied.insert(self.bot.clone(), super::Copied::Reading(self.id));
            return Next::Need(Need::Native(crate::shared::infra::native::clipboard::read_text()));
        }
        let read = match got {
            Got::Native(outcome) => crate::shared::infra::native::clipboard::read_text_reply(&outcome)
                .map(|t| copied_link(&t))
                .unwrap_or_default(),
            _ => String::new(),
        };
        let ours = app.chat().copied.get(&self.bot) == Some(&super::Copied::Reading(self.id));
        if ours {
            app.chat().copied.insert(self.bot.clone(), super::Copied::Read(read));
        }
        done
    }

    fn cancel(&mut self, app: &mut App) {
        let chat = app.chat();
        if self.id != 0 && chat.copied.get(&self.bot) == Some(&super::Copied::Reading(self.id)) {
            chat.copied.remove(&self.bot);
        }
    }
}
