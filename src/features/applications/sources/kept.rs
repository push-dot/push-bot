use exact_runner::Store;

use super::{answer, cached_view, Feed};
use crate::app::cache::{self, CacheRead};
use crate::app::flow::{Flow, Got, Next};
use crate::app::App;
use crate::shared::infra::secret::Sessions;

#[derive(Default)]
pub struct Kept {
    cache: CacheRead,
}

impl Flow for Kept {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let zone = app.time_zone(store);
        if got == Got::Start {
            let language = app.language.clone();
            let feed = &app.library().applications;
            if !feed.is_empty() {
                return answer(feed.view(&language, zone, 1.0));
            }
            if app.user_id.is_empty() && Sessions::load(store).is_none() {
                return answer(Feed::default().view(&language, zone, 0.0));
            }
            return Next::Need(self.cache.start(app));
        }
        if let Some(need) = self.cache.advance(app, now, &got) {
            return Next::Need(need);
        }
        answer(match self.cache.kept_entry(app, cache::APPLICATIONS, "") {
            Some(entry) => cached_view(&entry.view, &app.language, zone, 1.0),
            None => Feed::default().view(&app.language, zone, 0.0),
        })
    }
}
