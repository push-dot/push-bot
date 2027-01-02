use std::path::Path;
use std::sync::Arc;

use exact_kernel::{Kernel, PropId};
use exact_runner::{Answer, Changed, DataError, DataSource, Event, Runner, Store, Value};
use push_bot_data::app::App;
use push_bot_data::shared::utils::time::month_day_in;

const INSTANT: f64 = 1_795_623_000_000.0;

struct Probe {
    app: App,
    changes: Changed,
    reads: usize,
}

impl DataSource for Probe {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }

    fn changes(&mut self, changed: Changed) {
        self.changes = changed;
    }

    fn answer(&mut self, store: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        match source {
            "dated" => {
                self.reads += 1;
                let at = self.app.time_zone(store).at(INSTANT);
                Ok(Answer::Now(Value::record(vec![Value::str(&format!(
                    "{} {}시 {}",
                    month_day_in(&self.app.language, &at),
                    at.hour,
                    self.reads
                ))])))
            }
            "setTimeOffset" => {
                let ok = self
                    .app
                    .set_time_offset(args.first().and_then(Value::as_number).unwrap_or(f64::NAN), &self.changes);
                Ok(Answer::Now(Value::record(vec![Value::Bool(ok)])))
            }
            _ => Err(DataError::UnknownSource(source.into())),
        }
    }
}

fn text(r: &Runner<Probe>, id: &str) -> String {
    let key = r.kernel().find_by_test_id(id)[0];
    r.kernel().node_by_key(key).unwrap().props.str(PropId::Text).unwrap().into()
}

fn press(r: &mut Runner<Probe>, id: &str) {
    let key = r.kernel().find_by_test_id(id)[0];
    let view = r.kernel().node_by_key(key).unwrap().id;
    r.dispatch(view, Event::Press).unwrap();
    assert!(r.apply_announced().1.is_none());
}

fn boot() -> Runner<Probe> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/time/app.contract");
    let plan = contract::compile_path(&file).expect("the fixture compiles");
    let mut app = App::new("https://api.test/api/v1", |_| String::new(), Default::default());
    app.set_language("ko");
    let probe = Probe {
        app,
        changes: Changed::noop(),
        reads: 0,
    };
    let mut r = Runner::boot(plan, probe, Kernel::with_monospace(), Default::default(), "/").expect("the fixture boots");
    r.listen(Arc::new(|| {}));
    r
}

#[test]
fn a_dated_answer_reads_korea_time_first_and_is_asked_again_when_the_device_offset_arrives() {
    let mut r = boot();
    assert_eq!(text(&r, "stamp"), "11월 26일 1시 1");
    press(&mut r, "shift");
    assert_eq!(text(&r, "stamp"), "11월 25일 11시 2");
}

#[test]
fn the_same_offset_or_one_no_zone_has_asks_nothing_again() {
    let mut r = boot();
    press(&mut r, "shift");
    press(&mut r, "same");
    assert_eq!(text(&r, "stamp"), "11월 25일 11시 2");
    press(&mut r, "wild");
    assert_eq!(text(&r, "stamp"), "11월 25일 11시 2");
}
