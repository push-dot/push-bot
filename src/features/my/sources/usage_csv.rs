use exact_runner::Store;
use serde_json::json;

use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::SHARE_DIR;
use crate::features::my::usage_range;
use crate::shapes::{self, ContractValue};

use super::super::api::{usage_csv_next, usage_csv_written};

const USAGE_CSV_NAME: &str = "usage.csv";

pub(super) struct UsageCsvFlow {
    period: String,
    tz: String,
    step: u8,
    sign_in: u64,
}

impl UsageCsvFlow {
    pub(super) fn new(period: String, tz: String) -> UsageCsvFlow {
        UsageCsvFlow {
            period,
            tz,
            step: 0,
            sign_in: 0,
        }
    }

    fn folder(&self) -> String {
        format!("{SHARE_DIR}/{}", self.sign_in)
    }

    fn path(&self) -> String {
        format!("{}/{USAGE_CSV_NAME}", self.folder())
    }

    fn answer(&self, ok: bool) -> Next {
        let saved = shapes::SavedFile {
            ok,
            path: if ok { self.path() } else { String::new() },
            name: USAGE_CSV_NAME.into(),
            error_title: String::new(),
            error_body: String::new(),
        };
        Next::Done(Reply::Answer(Ok(saved.to_value())))
    }
}

impl Flow for UsageCsvFlow {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let sign_in = app.auth.sessions.sign_in();
        if self.step == 0 {
            self.sign_in = sign_in;
        } else if self.sign_in != sign_in {
            if self.step != 3 {
                return self.answer(false);
            }
            self.step = 4;
            return Next::Need(Need::Storage("fs.rm", json!({ "path": self.path() })));
        }
        self.step += 1;
        match self.step {
            1 => Next::Need(Need::Storage("fs.mkdir", json!({ "path": SHARE_DIR }))),
            2 => Next::Need(Need::Storage("fs.mkdir", json!({ "path": self.folder() }))),
            3 => {
                let (from, to) = usage_range(&self.period, now, app.time_zone(store));
                usage_csv_next(&self.period, &from, &to, &self.tz, &self.path())
            }
            _ => self.answer(usage_csv_written(got)),
        }
    }
}
