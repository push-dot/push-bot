use exact_runner::Store;
use serde_json::{json, Value as Json};

use super::session::list_view_counted;
use crate::app::cache::{self, CacheRead};
use crate::app::diagnostics::note_dropped;
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::code::api::{list_sessions, sessions_counted, SessionWire};
use crate::features::code::constants::SESSIONS_FAILED;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{failure_text, is_aborted, redact_secrets, ApiFailure};
use crate::shared::infra::secret::Sessions;

fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

fn status(session: SessionWire) -> String {
    session.outcome.unwrap_or(session.status)
}

fn kept_rows(body: &Json) -> Json {
    let rows = sessions_counted(body).0.into_iter();
    rows.map(|s| json!({ "id": s.id.clone(), "title": redact_secrets(&s.title), "status": status(s) }))
        .collect()
}

fn rows_of(view: &Json) -> Vec<shapes::CodeSessionRow> {
    let text = |row: &Json, key: &str| row.get(key).and_then(Json::as_str).unwrap_or_default().to_string();
    let rows = view.as_array().into_iter().flatten();
    rows.map(|row| shapes::CodeSessionRow {
        id: text(row, "id"),
        title: text(row, "title"),
        status: text(row, "status"),
    })
    .collect()
}

#[derive(Default)]
pub struct Load {
    cache: CacheRead,
    reading: bool,
    failure: Option<ApiFailure>,
    pending: Option<Result<Option<Json>, ApiFailure>>,
}

impl Load {
    fn listed(app: &mut App, got: Result<Option<Json>, ApiFailure>) -> Next {
        match list_view_counted(&app.language, got) {
            Ok((value, dropped)) => {
                if dropped > 0 {
                    note_dropped(app, "code", dropped);
                }
                Next::Done(Reply::Answer(Ok(value)))
            }
            Err(failure) => Next::Done(Reply::Answer(Err(failure))),
        }
    }

    fn failed(&mut self, app: &mut App, failure: ApiFailure) -> Next {
        if failure.refused() {
            return match self.cache.refused(cache::CODE_SESSIONS, &failure, app) {
                Some(need) => {
                    self.pending = Some(Err(failure));
                    Next::Need(need)
                }
                None => Load::listed(app, Err(failure)),
            };
        }
        match self.cache.entry_for(&app.user_id, cache::CODE_SESSIONS, "") {
            Some(entry) => answer(shapes::CodeSessions {
                loaded: true,
                items: rows_of(&entry.view),
                error: failure_text(&app.language, &failure, SESSIONS_FAILED),
            }),
            None => Load::listed(app, Err(failure)),
        }
    }
}

impl Flow for Load {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if got == Got::Start {
            if app.user_id.is_empty() {
                return list_sessions();
            }
            self.reading = true;
            return Next::Need(self.cache.start(app));
        }
        if let Some(pending) = self.pending.take() {
            if let Some(need) = self.cache.next_write(app) {
                self.pending = Some(pending);
                return Next::Need(need);
            }
            return Load::listed(app, pending);
        }
        if self.reading {
            if let Some(need) = self.cache.advance(app, now, &got) {
                return Next::Need(need);
            }
            self.reading = false;
            return match self.failure.take() {
                Some(failure) => self.failed(app, failure),
                None => list_sessions(),
            };
        }
        match data_of(got) {
            Ok(body) => {
                let rows = body.as_ref().filter(|b| b.is_array()).map(kept_rows);
                if let Some(need) = rows.and_then(|rows| self.cache.save(cache::CODE_SESSIONS, "", rows, now, app)) {
                    self.pending = Some(Ok(body));
                    return Next::Need(need);
                }
                Load::listed(app, Ok(body))
            }
            Err(failure) => {
                let signed_out = app.user_id.is_empty() && Sessions::load(store).is_none();
                if is_aborted(&failure) || (!failure.refused() && signed_out) {
                    return Load::listed(app, Err(failure));
                }
                app.library().refusals.mark(cache::CODE_SESSIONS, &failure);
                self.failure = Some(failure);
                self.reading = true;
                Next::Need(self.cache.start(app))
            }
        }
    }
}

#[derive(Default)]
pub struct Kept {
    cache: CacheRead,
}

impl Flow for Kept {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let none = || answer(shapes::CodeKeptSessions::default());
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
        let plan_seen = app.billing.paid_plan_in == Some(app.auth.sessions.sign_in());
        match self.cache.kept_entry(app, cache::CODE_SESSIONS, "") {
            Some(entry) => answer(shapes::CodeKeptSessions {
                items: rows_of(&entry.view),
                updated_at: cache::updated_line_in(&app.language, entry.saved_at, zone),
                plan_seen,
            }),
            None => none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use serde_json::json;

    use crate::app::cache::DIR;
    use crate::app::kit::{answer, error, json as reply, offline, world, Boxed};
    use crate::app::runtime::Start;
    use crate::app::world::World;
    use crate::features::billing;
    use crate::shapes;
    use crate::shared::api::session::Session;

    const TOKEN: &str = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789";

    fn ask<T: crate::shapes::ContractValue>(w: &mut World, source: &str) -> T {
        match super::super::start(&mut w.app, &mut w.store, source, &[]) {
            Some(Ok(Start::Flow(flow))) => answer(w.run(Boxed(flow))),
            _ => panic!("{source} is a flow"),
        }
    }

    fn read(w: &mut World) -> shapes::CodeSessions {
        ask(w, "codeSessions")
    }

    fn kept(w: &mut World) -> shapes::CodeKeptSessions {
        ask(w, "codeSessionsKept")
    }

    fn files(w: &World) -> Vec<String> {
        w.stored.keys().filter(|k| k.starts_with(DIR)).cloned().collect()
    }

    fn file_text(w: &World) -> String {
        w.stored.values().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect()
    }

    fn server(status: Rc<Cell<u16>>) -> World {
        let mut w = world(move |_, _, _| match status.get() {
            200 => reply(
                200,
                json!({ "data": [{ "id": "s1", "title": format!("배포 {TOKEN} 900101-1234567"), "status": "idle", "outcome": "completed", "conversationId": "c1" }] }),
            ),
            0 => offline("net"),
            code => error(code, "X"),
        });
        w.app.user_id = "u1".into();
        w.now = 1_790_000_000_000.0;
        w
    }

    fn after_a_read() -> (World, Rc<Cell<u16>>) {
        let status = Rc::new(Cell::new(200));
        let mut w = server(status.clone());
        read(&mut w);
        (w, status)
    }

    #[test]
    fn the_kept_rows_answer_without_the_server_and_hold_no_token_or_resident_number() {
        let (mut w, _) = after_a_read();
        w.app.user_id.clear();
        let asked = w.calls.len();
        let shown = kept(&mut w);
        assert_eq!(
            shown.items.iter().map(|r| (r.id.as_str(), r.status.as_str())).collect::<Vec<_>>(),
            [("s1", "completed")]
        );
        assert_ne!(shown.updated_at, "");
        assert_eq!(w.calls.len(), asked);
        let text = file_text(&w);
        for secret in [TOKEN, "900101-1234567", "conversationId"] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
    }

    #[test]
    fn the_kept_rows_say_whether_this_sign_in_has_read_a_paid_plan() {
        let (mut w, _) = after_a_read();
        assert!(!kept(&mut w).plan_seen);
        w.app.billing.paid_plan_in = Some(w.app.auth.sessions.sign_in());
        assert!(kept(&mut w).plan_seen);
        w.app.billing.paid_plan_in = Some(w.app.auth.sessions.sign_in() + 1);
        assert!(!kept(&mut w).plan_seen);
    }

    #[test]
    fn the_next_person_in_the_same_run_has_not_read_a_paid_plan() {
        let (mut w, _) = after_a_read();
        w.app.billing.paid_plan_in = Some(w.app.auth.sessions.sign_in());
        w.run(crate::features::auth::SignOut::default());
        let next = Session {
            access_token: "b".into(),
            refresh_token: "r".into(),
            access_expires_at: w.now + 600_000.0,
            user_id: "u2".into(),
        };
        w.app.auth.sessions.save(&mut w.store, &next).unwrap();
        w.app.user_id = "u2".into();
        read(&mut w);
        let shown = kept(&mut w);
        assert_eq!(shown.items.len(), 1);
        assert!(!shown.plan_seen);
    }

    #[test]
    fn a_billing_read_remembers_a_paid_plan_until_a_free_one() {
        let paid = Rc::new(Cell::new(true));
        let now = paid.clone();
        let mut w = world(move |_, _, _| {
            reply(200, json!({ "data": { "plan": if now.get() { "PRO" } else { "FREE" } } }))
        });
        let read_plan = |w: &mut World| {
            let Some(Ok(Start::Flow(flow))) = billing::start(&mut w.app, &mut w.store, "meBilling", &[]) else {
                panic!("meBilling is a flow");
            };
            let _: shapes::MyBilling = answer(w.run(Boxed(flow)));
            w.app.billing.paid_plan_in
        };
        assert_eq!(read_plan(&mut w), Some(w.app.auth.sessions.sign_in()));
        paid.set(false);
        assert_eq!(read_plan(&mut w), None);
    }

    #[test]
    fn a_reading_that_fails_keeps_the_rows_beside_the_failure() {
        let (mut w, status) = after_a_read();
        status.set(0);
        let failed = read(&mut w);
        assert_eq!(failed.items.len(), 1);
        assert_ne!(failed.error, "");
    }

    #[test]
    fn a_refused_reading_takes_the_kept_rows_away() {
        for code in [401, 403] {
            let (mut w, status) = after_a_read();
            status.set(code);
            assert!(read(&mut w).items.is_empty(), "{code}");
            status.set(0);
            assert!(kept(&mut w).items.is_empty(), "{code}");
            assert!(read(&mut w).items.is_empty(), "{code}");
        }
    }

    #[test]
    fn nothing_kept_another_account_and_sign_out_answer_no_rows() {
        let status = Rc::new(Cell::new(0));
        let mut empty = server(status);
        assert!(kept(&mut empty).items.is_empty());
        assert!(empty.calls.is_empty());

        let (mut other, _) = after_a_read();
        other.app.user_id = "u2".into();
        assert!(kept(&mut other).items.is_empty());
        assert_eq!(files(&other), Vec::<String>::new());

        let (mut out, _) = after_a_read();
        out.run(crate::features::auth::SignOut::default());
        out.app.user_id.clear();
        assert!(kept(&mut out).items.is_empty());
        assert_eq!(files(&out), Vec::<String>::new());
    }

    #[test]
    fn a_broken_file_answers_no_rows() {
        let (mut w, _) = after_a_read();
        for bytes in w.stored.values_mut() {
            *bytes = b"{".to_vec();
        }
        assert!(kept(&mut w).items.is_empty());
    }
}
