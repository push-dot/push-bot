use exact_runner::Value;
use serde_json::json;

use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{World, BASE};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;

fn run(world: &mut World, source: &str, args: &[Value]) -> Reply {
    let start = crate::features::my::start(&mut world.app, &mut world.store, source, args)
        .expect("a my source")
        .expect("a my flow");
    match start {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the flow finished")
        }
        Start::Now(_) => panic!("expected a flow"),
    }
}

#[test]
fn settings_fill_the_support_mail_with_diagnostics_but_no_account_identifier() {
    let mut world = World::new(&[], |request| {
        let path = request.url.replace(BASE, "");
        let body = if path.ends_with("/me/settings") || path.ends_with("/me/consents") {
            json!({ "data": {} })
        } else {
            json!({ "data": {} })
        };
        Some(reply(200, body))
    });
    world.app.user_id = "user-123".into();
    world.app.version = "1.2.3".into();
    world.app.build = "45".into();
    world.stored.insert(
        crate::app::diagnostics::FILE.into(),
        br#"{"runs":[{"startedAt":1,"appVersion":"1.2.3","build":"45","steps":[{"step":"access","ms":12,"code":"network"}]}]}"#.to_vec(),
    );
    let value = match run(&mut world, "meSettings", &[]) {
        Reply::Answer(Ok(value)) => value,
        other => panic!("expected settings, got {other:?}"),
    };
    let settings = shapes::MySettings::from_value(&value).expect("settings");
    assert!(settings.support_body.contains("앱 버전: 1.2.3"));
    assert!(settings.support_body.contains("빌드: 45"));
    assert!(settings.support_body.contains("화면: 마이"));
    assert!(settings.support_body.contains("access 12ms network"));
    assert!(settings.support_url.starts_with("mailto:support@push.devcyjoon.tech?body="));
    for secret in ["user-123", "accountId", "userId", "accessToken"] {
        assert!(!settings.support_body.contains(secret), "{secret} leaked");
        assert!(!settings.support_url.contains(secret), "{secret} leaked");
    }
}
