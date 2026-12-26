use super::answer;
use crate::app::flow::{Got, Next, Reply};
use crate::app::App;
use crate::features::chat::api::transcript;
use crate::features::chat::api::{envelope, transcript_need};
use crate::features::chat::constants::WANT_PAGES;
use crate::features::chat::sources::owned::ChatFlow;
use crate::features::chat::{mark_row, rows_of, CardContext};
use crate::shapes::{self};
use crate::shared::infra::language::app_language;
use exact_runner::Store;

pub enum Paged {
    Older,
    Marked { query: String, ordinal: f64 },
}

pub struct PageBack {
    bot: String,
    pages: usize,
    want: String,
    asked: Option<String>,
    paged: Paged,
}

impl PageBack {
    pub fn new(bot: &str, pages: f64, want: &str, paged: Paged) -> PageBack {
        PageBack {
            bot: bot.into(),
            pages: pages.max(0.0) as usize,
            want: want.into(),
            asked: None,
            paged,
        }
    }

    fn found(&self, app: &mut App) -> bool {
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
        let mut rows = s.older_rows();
        rows.extend(rows_of(&language, &s.state.items, &CardContext::default()));
        !s.focus_of(&rows, &self.want).is_empty()
    }

    fn next(&mut self, app: &mut App, now: f64) -> Next {
        let wants_more = {
            let s = app.chat().sessions.of(&self.bot);
            let (pages, older) = (self.pages, s.older_pages);
            s.cursor
                .clone()
                .filter(|_| older < pages || (!self.want.is_empty() && older < pages + WANT_PAGES))
        };
        let need_found = {
            let s = app.chat().sessions.of(&self.bot);
            s.older_pages >= self.pages
        };
        match wants_more {
            Some(cursor) if !(need_found && self.found(app)) => {
                let need = transcript_need(&self.bot, Some(&cursor));
                self.asked = Some(cursor);
                Next::Need(need)
            }
            _ => Next::Done(self.answer(app, now)),
        }
    }

    fn answer(&self, app: &mut App, now: f64) -> Reply {
        let language = app_language(app).to_string();
        let s = app.chat().sessions.of(&self.bot);
        let older = s.older_rows();
        match &self.paged {
            Paged::Older => {
                let mut all = older.clone();
                all.extend(rows_of(&language, &s.state.items, &CardContext::default()));
                let focus = s.focus_of(&all, &self.want);
                answer(shapes::OlderView {
                    rows: super::super::view::rows(&language, older),
                    has_more: s.cursor.is_some(),
                    focus_id: focus,
                })
            }
            Paged::Marked { query, ordinal } => {
                let newest = s.live_rows(s.thread(&language, now).rows);
                let mut all = older;
                all.extend(newest);
                let focus = s.focus_of(&all, &self.want);
                let mut rows: Vec<_> = all
                    .iter()
                    .map(|r| mark_row(r, query, if r.id == focus { *ordinal as i64 } else { -1 }))
                    .collect();
                rows.extend(s.queued_rows());
                let view = super::super::view::rows(&language, rows);
                answer(shapes::MarkedView { rows: view })
            }
        }
    }
}

impl ChatFlow for PageBack {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, app: &mut App, now: f64) -> Next {
        Next::Done(self.answer(app, now))
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if let (Some(asked), Got::Api(result)) = (self.asked.take(), got) {
            let page = match result
                .and_then(|r| envelope(&r))
                .and_then(|v| transcript(&v).ok_or_else(|| crate::shared::api::errors::malformed_failure(200)))
            {
                Ok(page) => page,
                Err(f) => return Next::Done(Reply::Answer(Err(f))),
            };
            let s = app.chat().sessions.of(&self.bot);
            if s.cursor.as_deref() == Some(asked.as_str()) {
                s.older.extend(page.turns);
                s.cursor = page.next_cursor;
                s.older_pages += 1;
            }
        }
        self.next(app, now)
    }
}
