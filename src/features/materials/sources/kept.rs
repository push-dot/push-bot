use exact_runner::Store;

use super::feed::{answer, key_of, view, Feed};
use crate::app::cache::{self, CacheRead};
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::materials::api::page as page_of;
use crate::features::materials::MaterialTab;
use crate::shared::infra::secret::Sessions;

pub struct Kept {
    tab: MaterialTab,
    q: String,
    name: String,
    cache: CacheRead,
}

impl Kept {
    pub fn new(tab: MaterialTab, name: &str, q: &str) -> Kept {
        Kept {
            tab,
            q: q.into(),
            name: name.into(),
            cache: CacheRead::default(),
        }
    }

    fn none() -> Next {
        Next::Done(Reply::Answer(Ok(Feed::none())))
    }
}

impl Flow for Kept {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            if let Some(page) = app.library().materials.held(&key_of(&self.name, &self.q, 0.0)) {
                return answer(view(app, store, now, self.tab, &self.q, Some(&page), ""));
            }
            if app.user_id.is_empty() && Sessions::load(store).is_none() {
                return Kept::none();
            }
            return Next::Need(self.cache.start(app));
        }
        if let Some(need) = self.cache.advance(app, now, &got) {
            return Next::Need(need);
        }
        let entry = self.cache.kept_entry(app, cache::MATERIALS, &format!("{}|{}", self.name, self.q.trim()));
        match entry.and_then(|entry| page_of(&entry.view)) {
            Some(page) => answer(view(app, store, now, self.tab, &self.q, Some(&page), "")),
            None => Kept::none(),
        }
    }
}
