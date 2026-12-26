use exact_runner::{Outcome, Response, Value, BODY_WRITTEN};
use serde_json::json;

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::World;
use crate::shapes::ContractValue;
use crate::shared::testing::reply;

const NOW: f64 = 1_796_266_800_000.0;

fn run(world: &mut World, source: &str, args: &[Value]) -> Reply {
    let start = crate::features::my::start(&mut world.app, &mut world.store, source, args)
        .expect("a usage source")
        .expect("a usage flow");
    match start {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the usage flow finished")
        }
        Start::Now(_) => panic!("expected a flow"),
    }
}

fn answer(reply: Reply) -> Value {
    match reply {
        Reply::Answer(Ok(value)) => value,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[test]
fn the_summary_request_carries_bucket_from_to_and_device_zone() {
    let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": { "buckets": [] } }))));
    world.now = NOW;
    let value = answer(run(&mut world, "meUsage", &[Value::str("day"), Value::str("Asia/Seoul")]));
    assert_eq!(world.calls.len(), 1);
    assert_eq!(world.calls[0].method, "GET");
    assert_eq!(
        world.calls[0].path,
        "/ai/usage/summary?bucket=day&from=2026-11-26T15%3A00%3A00.000Z&to=2026-12-03T03%3A00%3A00.000Z&tz=Asia%2FSeoul"
    );
    let summary = crate::shapes::MyUsageSummary::from_value(&value).expect("a usage summary");
    assert!(!summary.has_usage);
}

#[test]
fn week_and_month_periods_change_the_bucket_and_range() {
    for (period, from) in [("week", "2026-11-05T15%3A00%3A00.000Z"), ("month", "2026-07-01")] {
        let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": { "buckets": [] } }))));
        world.now = NOW;
        let _ = answer(run(&mut world, "meUsage", &[Value::str(period), Value::str("Asia/Seoul")]));
        assert_eq!(
            world.calls[0].path,
            format!("/ai/usage/summary?bucket={period}&from={from}&to=2026-12-03T03%3A00%3A00.000Z&tz=Asia%2FSeoul")
        );
    }
}

#[test]
fn a_wrong_top_level_shape_fails_the_whole_read() {
    let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": { "buckets": {} } }))));
    world.now = NOW;
    let reply = run(&mut world, "meUsage", &[Value::str("month"), Value::str("Asia/Seoul")]);
    assert!(matches!(reply, Reply::Answer(Err(_))));
}

#[test]
fn the_csv_export_asks_for_csv_and_shares_the_written_file() {
    let mut world = World::new(&[], move |_request| {
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![(BODY_WRITTEN.into(), "42".into())],
            body: vec![],
        }))
    });
    world.now = NOW;
    let value = answer(run(&mut world, "meUsageCsv", &[Value::str("week"), Value::str("Asia/Seoul")]));
    let saved = crate::shapes::SavedFile::from_value(&value).expect("a saved file");
    assert!(saved.ok);
    assert_eq!(saved.path, "app:/cache/share/0/usage.csv");
    assert_eq!(saved.name, "usage.csv");
    assert_eq!(world.calls.len(), 1);
    assert!(world.calls[0].path.contains("bucket=week"));
    assert!(world.calls[0].path.contains("from=2026-11-05T15%3A00%3A00.000Z"), "{}", world.calls[0].path);
    assert!(world.calls[0].path.contains("to=2026-12-03T03%3A00%3A00.000Z"), "{}", world.calls[0].path);
    assert!(world.calls[0].path.contains("tz=Asia%2FSeoul"));
    assert!(world.calls[0].path.ends_with("format=csv"));
}

#[test]
fn a_period_amount_below_one_credit_still_has_usage() {
    let bucket = |total: f64, models: serde_json::Value| {
        json!({"data": {"buckets": [{
            "start": "2026-12-01T00:00:00Z",
            "models": models,
            "settledMicroCredits": total,
            "writeOffMicroCredits": 0,
            "totalMicroCredits": total
        }]}})
    };
    let mut world = World::new(&[], move |_request| {
        Some(reply(
            200,
            bucket(
                2_400.0,
                json!([{"model": "gpt-5", "inputTokens": 1, "outputTokens": 2, "settledMicroCredits": 2_400}]),
            ),
        ))
    });
    world.now = NOW;
    let value = answer(run(&mut world, "meUsage", &[Value::str("month"), Value::str("Asia/Seoul")]));
    let summary = crate::shapes::MyUsageSummary::from_value(&value).expect("a usage summary");
    assert!(summary.has_usage);
    assert_eq!(summary.buckets[0].total_text, "1크레딧 미만");
    assert_eq!(summary.models[0].credits_text, "1크레딧 미만");

    let mut world = World::new(&[], move |_request| Some(reply(200, bucket(0.0, json!([])))));
    world.now = NOW;
    let value = answer(run(&mut world, "meUsage", &[Value::str("month"), Value::str("Asia/Seoul")]));
    let summary = crate::shapes::MyUsageSummary::from_value(&value).expect("a usage summary");
    assert!(!summary.has_usage);
    assert_eq!(summary.buckets[0].total_text, "0 크레딧");

    let mut world = World::new(&[], move |_request| Some(reply(200, json!({"data": {"buckets": []}}))));
    world.now = NOW;
    let value = answer(run(&mut world, "meUsage", &[Value::str("month"), Value::str("Asia/Seoul")]));
    let summary = crate::shapes::MyUsageSummary::from_value(&value).expect("a usage summary");
    assert!(!summary.has_usage);
    assert!(summary.buckets.is_empty());
}

#[test]
fn the_browser_row_has_its_own_name_and_no_token_counts() {
    for (language, name) in [("ko", "브라우저"), ("en", "Browser")] {
        let mut world = World::new(&[], |_request| {
            let model = json!({"model": "browser", "inputTokens": 0, "outputTokens": 0, "settledMicroCredits": 6_000});
            let bucket = json!({"start": "2026-12-01T00:00:00Z", "models": [model], "settledMicroCredits": 6_000, "writeOffMicroCredits": 0, "totalMicroCredits": 6_000});
            Some(reply(200, json!({ "data": { "buckets": [bucket] } })))
        });
        world.now = NOW;
        world.app.language = language.into();
        let value = answer(run(&mut world, "meUsage", &[Value::str("month"), Value::str("Asia/Seoul")]));
        let summary = crate::shapes::MyUsageSummary::from_value(&value).expect("a usage summary");
        assert_eq!(summary.models[0].model, name);
        assert!(summary.models[0].input_tokens.is_empty() && summary.models[0].output_tokens.is_empty());
    }
}
