use exact_runner::Store;
use serde_json::{json, Value as Json};

use super::{answer, links_of};
use crate::app::cache::{self, CacheRead};
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::applications::api::{application_detail, detail, page, sent, Detail};
use crate::features::applications::{month_day_in, row_of_in, ApplicationStage};
use crate::shapes;
use crate::shared::api::errors::{malformed_failure, ApiFailure, ErrorKind};
use crate::shared::infra::secret::Sessions;
use crate::shared::utils::time::Zone;

fn page_of_one(language: &str, zone: Zone, d: Detail, copy: &str) -> shapes::ApplicationDetail {
    let a = &d.application;
    let (app_url, web_url) = links_of(a);
    let row = row_of_in(language, a, zone);
    let closed = matches!(a.stage, ApplicationStage::Accepted | ApplicationStage::Rejected | ApplicationStage::Withdrawn);
    shapes::ApplicationDetail {
        id: row.id,
        company: a.company.clone(),
        title: row.title,
        initial: row.initial,
        brand: row.brand,
        badge: row.badge,
        solid: row.solid,
        date: month_day_in(language, Some(a.applied_at.as_deref().unwrap_or(&a.created_at)), zone),
        stage: d.stage,
        revision: d.revision,
        source_url: row.source_url,
        app_url,
        web_url,
        sent: d.sent,
        withdrawable: d.sent && !closed,
        copy: copy.into(),
    }
}

pub(super) fn read_one(got: Got) -> Result<Detail, ApiFailure> {
    data_of(got)?.as_ref().and_then(application_detail).ok_or_else(|| malformed_failure(200))
}

fn without(view: &Json, id: &str) -> Option<Json> {
    let mut pages = view.as_array()?.clone();
    let mut held = false;
    for rows in pages.iter_mut().filter_map(|body| body.get_mut("data")?.as_array_mut()) {
        let before = rows.len();
        rows.retain(|row| row["id"] != json!(id));
        held |= rows.len() != before;
    }
    held.then_some(Json::Array(pages))
}

pub struct One {
    id: String,
    read: Option<Detail>,
    cache: CacheRead,
    gone: Option<ApiFailure>,
    writing: bool,
}

impl One {
    pub fn new(id: String) -> One {
        One {
            id,
            read: None,
            cache: CacheRead::default(),
            gone: None,
            writing: false,
        }
    }

    fn forget(&mut self, app: &mut App, now: f64, got: &Got, failure: ApiFailure) -> Next {
        if !self.writing {
            if let Some(need) = self.cache.advance(app, now, got) {
                self.gone = Some(failure);
                return Next::Need(need);
            }
            self.writing = true;
            let need = if failure.kind == ErrorKind::Unauthorized {
                self.cache.refused(cache::APPLICATIONS, &failure, app)
            } else {
                let entry = self.cache.entry_for(&app.user_id, cache::APPLICATIONS, "");
                match entry.and_then(|e| Some((without(&e.view, &self.id)?, e.saved_at))) {
                    Some((rows, saved_at)) => self.cache.save(cache::APPLICATIONS, "", rows, saved_at, app),
                    None => None,
                }
            };
            if let Some(need) = need {
                self.gone = Some(failure);
                return Next::Need(need);
            }
        } else if let Some(need) = self.cache.next_write(app) {
            self.gone = Some(failure);
            return Next::Need(need);
        }
        Next::Done(Reply::Answer(Err(failure)))
    }
}

impl Flow for One {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let zone = app.time_zone(store);
        if got == Got::Start {
            return detail(&self.id);
        }
        if let Some(failure) = self.gone.take() {
            return self.forget(app, now, &got, failure);
        }
        if let Some(d) = self.read.take() {
            let copy = match data_of(got) {
                Ok(Some(body)) if body["copy"] == "KEPT" => "kept",
                Ok(_) => "",
                Err(_) => "failed",
            };
            return answer(page_of_one(&app.language, zone, d, copy));
        }
        match read_one(got) {
            Ok(d) if d.sent => {
                self.read = Some(d);
                sent(&self.id)
            }
            Ok(d) => answer(page_of_one(&app.language, zone, d, "")),
            Err(failure) if failure.refused() || failure.status == 404 => {
                app.library().refusals.mark(cache::APPLICATIONS, &failure);
                app.library().applications.forget(&self.id);
                self.gone = Some(failure);
                Next::Need(self.cache.start(app))
            }
            Err(failure) => Next::Done(Reply::Answer(Err(failure))),
        }
    }
}

pub struct KeptOne {
    id: String,
    cache: CacheRead,
}

impl KeptOne {
    pub fn new(id: String) -> KeptOne {
        KeptOne {
            id,
            cache: CacheRead::default(),
        }
    }
}

impl Flow for KeptOne {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let none = || answer(shapes::KeptApplication::default());
        if got == Got::Start {
            if app.user_id.is_empty() && Sessions::load(store).is_none() {
                return none();
            }
            return Next::Need(self.cache.start(app));
        }
        if let Some(need) = self.cache.advance(app, now, &got) {
            return Next::Need(need);
        }
        let zone = app.time_zone(store);
        let Some(entry) = self.cache.kept_entry(app, cache::APPLICATIONS, "") else {
            return none();
        };
        let listed = entry.view.as_array().into_iter().flatten().filter_map(page).flat_map(|p| p.items);
        let Some(application) = listed.into_iter().find(|a| a.id == self.id) else {
            return none();
        };
        let facts = Detail {
            application,
            stage: String::new(),
            revision: 0.0,
            sent: false,
        };
        answer(shapes::KeptApplication {
            detail: page_of_one(&app.language, zone, facts, ""),
            updated_at: cache::updated_line_in(&app.language, entry.saved_at, zone),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use serde_json::json;

    use crate::app::cache::DIR;
    use crate::app::kit::{ask, error, fails, json as reply, n, offline, s, world};
    use crate::app::world::World;
    use crate::shapes;

    fn row(id: &str) -> serde_json::Value {
        json!({ "id": id, "revision": 1, "jobId": format!("job-{id}"), "company": "푸시", "title": format!("공고 {id}"),
            "stage": "APPLIED", "appliedAt": "2026-10-14T00:00:00Z", "createdAt": "2026-10-01T00:00:00Z",
            "contactEmail": "a@b.test" })
    }

    fn server(status: Rc<Cell<u16>>) -> World {
        let mut w = world(move |_, _, _| match status.get() {
            200 => reply(
                200,
                json!({ "data": [row("1"), row("2")], "page": { "nextCursor": null, "hasMore": false, "total": 2 } }),
            ),
            0 => offline("net"),
            code => error(code, "X"),
        });
        w.app.user_id = "u1".into();
        w
    }

    fn after_a_list_read() -> (World, Rc<Cell<u16>>) {
        let status = Rc::new(Cell::new(200));
        let mut w = server(status.clone());
        ask::<shapes::ApplicationsView>(&mut w, "applications", &[n(1.0)]);
        w.app.library().applications.clear();
        (w, status)
    }

    fn kept(w: &mut World, id: &str) -> shapes::KeptApplication {
        ask(w, "applicationKept", &[s(id)])
    }

    fn files(w: &World) -> Vec<String> {
        w.stored.keys().filter(|k| k.starts_with(DIR)).cloned().collect()
    }

    #[test]
    fn the_facts_come_from_the_kept_list_without_the_server_and_offer_no_action() {
        let (mut w, _) = after_a_list_read();
        w.app.user_id.clear();
        let (asked, stored) = (w.calls.len(), w.stored.clone());
        let shown = kept(&mut w, "2");
        let d = &shown.detail;
        assert_eq!(
            (d.id.as_str(), d.company.as_str(), d.title.as_str(), d.badge.as_str()),
            ("2", "푸시", "공고 2", "지원함")
        );
        assert_eq!((d.sent, d.withdrawable, d.copy.as_str(), d.revision), (false, false, "", 0.0));
        assert_ne!(shown.updated_at, "");
        assert_eq!(w.calls.len(), asked);
        assert_eq!(w.stored, stored);
    }

    #[test]
    fn nothing_kept_another_account_and_sign_out_answer_no_facts() {
        let mut empty = server(Rc::new(Cell::new(200)));
        assert_eq!(kept(&mut empty, "1").detail.id, "");
        let (mut unknown, _) = after_a_list_read();
        assert_eq!(kept(&mut unknown, "9").detail.id, "");

        let (mut other, _) = after_a_list_read();
        other.app.user_id = "u2".into();
        assert_eq!(kept(&mut other, "1").detail.id, "");
        assert_eq!(files(&other), Vec::<String>::new());

        let (mut out, _) = after_a_list_read();
        out.run(crate::features::auth::SignOut::default());
        out.app.user_id.clear();
        assert_eq!(kept(&mut out, "1").detail.id, "");
    }

    #[test]
    fn a_detail_that_cannot_be_read_leaves_the_kept_facts() {
        let (mut w, status) = after_a_list_read();
        status.set(0);
        fails(&mut w, "application", &[s("1")]);
        assert_eq!(kept(&mut w, "1").detail.id, "1");
    }

    #[test]
    fn a_gone_or_forbidden_application_is_taken_out_of_the_kept_list_and_the_rest_stays() {
        for code in [403, 404] {
            let (mut w, status) = after_a_list_read();
            let saved = kept(&mut w, "2").updated_at;
            w.now += 3_600_000.0;
            status.set(code);
            fails(&mut w, "application", &[s("1")]);
            assert_eq!(kept(&mut w, "1").detail.id, "", "{code}");
            let other = kept(&mut w, "2");
            assert_eq!((other.detail.id.as_str(), other.updated_at), ("2", saved), "{code}");
        }
    }

    #[test]
    fn a_refused_session_takes_every_kept_fact_away() {
        let (mut w, status) = after_a_list_read();
        status.set(401);
        fails(&mut w, "application", &[s("1")]);
        assert_eq!(kept(&mut w, "2").detail.id, "");
    }
}
