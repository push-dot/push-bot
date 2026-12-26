use exact_runner::Store;
use serde_json::Value;

use crate::app::cache::{self, CacheRead};
use crate::app::flow::{Flow, Got, Next};
use crate::app::App;
use crate::shared::api::errors::ErrorKind;

const RESAVE_MS: f64 = 60_000.0;

pub struct Keeping<F> {
    inner: F,
    name: &'static str,
    part: fn(&Value) -> Option<Value>,
    cache: CacheRead,
    held: Option<Got>,
    reading: bool,
}

impl<F> Keeping<F> {
    pub fn new(name: &'static str, part: fn(&Value) -> Option<Value>, inner: F) -> Keeping<F> {
        Keeping {
            inner,
            name,
            part,
            cache: CacheRead::default(),
            held: None,
            reading: false,
        }
    }

    fn worth_keeping(&self, app: &mut App, now: f64, got: &Got) -> bool {
        match got {
            Got::Api(Ok(response)) => {
                let Some(part) = serde_json::from_slice(&response.body).ok().as_ref().and_then(self.part) else {
                    return false;
                };
                let stamp = (app.auth.sessions.sign_in(), app.library().refusals.seen);
                let same = app
                    .library
                    .kept_home
                    .get(self.name)
                    .is_some_and(|(sign_in, seen, at, body)| (*sign_in, *seen) == stamp && now - at < RESAVE_MS && *body == part);
                if !same {
                    app.library.kept_home.insert(self.name, (stamp.0, stamp.1, now, part));
                }
                !same
            }
            Got::Api(Err(failure)) if failure.refused() => {
                app.library().refusals.mark(cache::HOME, failure);
                if failure.kind == ErrorKind::Unauthorized {
                    app.library.kept_home.clear();
                }
                true
            }
            _ => false,
        }
    }

    fn write(&mut self, app: &App, now: f64) -> Option<crate::app::flow::Need> {
        match self.held.as_ref()? {
            Got::Api(Ok(_)) => {
                let stamp = (app.auth.sessions.sign_in(), app.library.refusals.seen);
                let current = app.library.kept_home.iter().filter(|(_, (sign_in, seen, ..))| (*sign_in, *seen) == stamp);
                let mut own = None;
                for (name, (.., at, part)) in current {
                    if *name == self.name {
                        own = Some(part.clone());
                    } else {
                        self.cache.seed(cache::HOME, name, part.clone(), *at);
                    }
                }
                self.cache.save(cache::HOME, self.name, own?, now, app)
            }
            Got::Api(Err(failure)) => self.cache.refused(cache::HOME, failure, app),
            _ => None,
        }
    }
}

impl<F: Flow> Flow for Keeping<F> {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if self.held.is_some() {
            let need = if self.reading {
                self.cache.advance(app, now, &got).or_else(|| {
                    self.reading = false;
                    self.write(app, now)
                })
            } else {
                self.cache.next_write(app)
            };
            if let Some(need) = need {
                return Next::Need(need);
            }
            let held = self.held.take().unwrap_or(Got::Silent);
            return self.inner.step(app, store, now, held);
        }
        if self.worth_keeping(app, now, &got) {
            self.held = Some(got);
            self.reading = true;
            return Next::Need(self.cache.start(app));
        }
        self.inner.step(app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        self.inner.cancel(app);
    }
}
