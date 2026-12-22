use exact_runner::{Answer, DataSource, Target, Value};

use crate::app::App;
use crate::shared::infra::constants::{ENV_FILES, ORIGIN_SETTING, TRUST_SETTING};
use crate::shared::infra::http::{Exchange, Method, Options, API_ORIGIN};
use crate::shared::infra::origin::resolve_origin;
use crate::shared::testing::header;
use crate::{shapes, PushBot};

#[test]
fn the_build_names_one_origin_and_the_grants_fetch_only_from_it() {
    let set = std::env::var(ORIGIN_SETTING).ok();
    let files: Vec<String> = ENV_FILES
        .iter()
        .map(|f| std::fs::read_to_string(format!("../{f}")).unwrap_or_default())
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let trust = std::env::var(TRUST_SETTING).ok();
    assert_eq!(resolve_origin(set.as_deref(), &files, trust.as_deref()).unwrap(), API_ORIGIN);
    let grants = PushBot::default().grants().to_string();
    assert_eq!(grants.lines().next(), Some(format!("net.fetch {API_ORIGIN}").as_str()));
    let net = format!("net.fetch {API_ORIGIN}");
    assert_eq!(
        grants.lines().collect::<Vec<_>>(),
        [
            net.as_str(),
            "net.fetch https://exp.host",
            "net.fetch https://itunes.apple.com",
            "auth.session https://accounts.google.com",
            "auth.session https://github.com",
            "auth.callback push://auth/callback",
            "auth.callback push://integrations/github/callback",
            "auth.callback push://integrations/google/callback",
            "auth.apple app.push.bot",
            "device.notifications purpose.notifications",
            "device.push",
            "device.local-auth purpose.vault",
            "secret.keep session",
            "secret.keep invite",
            "secret.keep push-token",
            "secret.keep notice",
            "fs.read app:/data/list-cache",
            "fs.write app:/data/list-cache",
            "fs.read app:/data/diagnostics",
            "fs.write app:/data/diagnostics",
            "fs.read app:/data/crash",
            "fs.write app:/data/crash",
            "fs.read app:/data/drafts",
            "fs.write app:/data/drafts",
            "fs.read app:/tmp/picked",
            "fs.read app:/cache/share",
            "fs.write app:/cache/share",
            "fs.read app:/cache/preview",
            "fs.write app:/cache/preview",
            "clipboard.read",
        ]
    );
}

#[test]
fn face_id_purpose_names_the_saved_login_it_unlocks() {
    let ko: serde_json::Value = serde_json::from_str(include_str!("../../strings/ko.json")).unwrap();
    let en: serde_json::Value = serde_json::from_str(include_str!("../../strings/en.json")).unwrap();
    assert_eq!(ko["purpose.vault"], "Bot이 저장한 로그인 정보를 쓰기 전에 Face ID로 본인인지 확인해요.");
    assert_eq!(en["purpose.vault"], "Face ID confirms it is you before Bot uses a login you saved.");
}

#[test]
fn the_english_table_has_every_korean_key_except_the_fallback_proof() {
    let ko: serde_json::Value = serde_json::from_str(include_str!("../../strings/ko.json")).unwrap();
    let en: serde_json::Value = serde_json::from_str(include_str!("../../strings/en.json")).unwrap();
    let fallback_proof_keys = ["tab.code"];
    let missing: Vec<&str> = ko
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .filter(|key| !fallback_proof_keys.contains(key) && en.get(*key).is_none())
        .collect();
    assert!(missing.is_empty(), "English is missing: {missing:?}");
}

#[test]
fn every_api_request_carries_the_client_version() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    app.set_client_version("1.10.0");
    let chat = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"));
    assert_eq!(header(&chat, "X-Client-Version"), Some("1.10.0"));
    assert_eq!(header(&chat, "X-Client-App"), Some("push-bot"));
}

#[test]
fn api_requests_carry_the_app_language_after_it_is_set() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    app.set_language("en");
    let chat = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"));
    assert_eq!(header(&chat, "Accept-Language"), Some("en"));
    let mut get = Exchange::new(Method::Get, "me", Options::default(), || "key".into());
    let request = get.send_with_context(&app.auth.base, Some("t"), &app.version, &app.language);
    assert_eq!(header(&request, "Accept-Language"), Some("en"));
}

#[test]
fn api_requests_default_to_korean_before_a_language_is_set() {
    let app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    assert_eq!(app.language, "ko");
    let chat = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"));
    assert_eq!(header(&chat, "Accept-Language"), Some("ko"));
    let mut get = Exchange::new(Method::Get, "me", Options::default(), || "key".into());
    let request = get.send_with_context(&app.auth.base, Some("t"), &app.version, &app.language);
    assert_eq!(header(&request, "Accept-Language"), Some("ko"));
}

#[test]
fn the_update_gate_uses_the_stored_minimum_until_the_server_answers() {
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[]);
    let mut answer = |bot: &mut PushBot, args: &[Value]| match bot.answer_for(Target::Resource(0), &mut store, "updateGate", args) {
        Ok(Answer::Now(value)) => value,
        other => panic!("expected a synchronous gate, got {other:?}"),
    };
    let args = [Value::str("2.0.0"), Value::str("1.0.0")];
    assert_eq!(
        answer(&mut bot, &args),
        shapes::ContractValue::to_value(&shapes::UpdateGate {
            min_version: "2.0.0".into(),
            known: false,
            required: true,
        })
    );
    assert_eq!(
        answer(&mut bot, &[Value::str("1.0.0"), Value::str("1.0.0")]),
        shapes::ContractValue::to_value(&shapes::UpdateGate {
            min_version: "1.0.0".into(),
            known: false,
            required: false,
        })
    );
}

#[test]
fn a_403_required_from_an_api_call_updates_the_legal_gate_source() {
    use exact_runner::{Outcome, Response};
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[(
        "session",
        &serde_json::json!({"accessToken":"a","refreshToken":"r","accessExpiresAt": 9_000_000.0}).to_string(),
    )]);
    store.set_epoch_at_zero(1_000_000.0);
    let request = match bot.answer_for(Target::Resource(0), &mut store, "meProfile", &[]) {
        Ok(Answer::Later(request)) => request,
        other => panic!("expected the bots request, got {other:?}"),
    };
    let response = Response {
        status: 403,
        headers: vec![],
        body: serde_json::json!({"error":{"code":"CONSENT_REQUIRED","message":"consent"}})
            .to_string()
            .into_bytes(),
    };
    let _ = bot.parse_fetch_for(Target::Resource(0), request.fetch, &mut store, "bots", &[], Outcome::Response(response));
    let gate = match bot.answer_for(Target::Resource(1), &mut store, "legalGate", &[]) {
        Ok(Answer::Now(value)) => value,
        other => panic!("expected the gate, got {other:?}"),
    };
    assert_eq!(
        gate,
        shapes::ContractValue::to_value(&shapes::LegalGate {
            consent_required: true,
            terms_required: false,
            revision: 1.0,
        })
    );
}

#[test]
fn the_legal_version_the_terms_are_signed_under_is_the_one_every_shipped_document_names() {
    let named: std::collections::BTreeSet<String> = crate::features::terms::documents()
        .iter()
        .map(|d| {
            d.effective
                .split("버전")
                .nth(1)
                .and_then(|v| v.split_whitespace().next())
                .unwrap_or("none")
                .to_string()
        })
        .collect();
    assert_eq!(named.into_iter().collect::<Vec<_>>(), [crate::shared::utils::constants::LEGAL_VERSION]);
}

#[test]
fn a_426_from_an_api_call_updates_the_gate_source() {
    use exact_runner::{Outcome, Response};
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[(
        "session",
        &serde_json::json!({"accessToken":"a","refreshToken":"r","accessExpiresAt": 9_000_000.0}).to_string(),
    )]);
    store.set_epoch_at_zero(1_000_000.0);
    let request = match bot.answer_for(Target::Resource(0), &mut store, "bots", &[]) {
        Ok(Answer::Later(request)) => request,
        other => panic!("expected the bots request, got {other:?}"),
    };
    let response = Response {
        status: 426,
        headers: vec![],
        body: serde_json::json!({"error":{"code":"UPGRADE_REQUIRED","details":{"minVersion":"2.0.0"}}})
            .to_string()
            .into_bytes(),
    };
    let _ = bot.parse_fetch_for(Target::Resource(0), request.fetch, &mut store, "bots", &[], Outcome::Response(response));
    let gate = match bot.answer_for(Target::Resource(1), &mut store, "updateGate", &[Value::str(""), Value::str("1.0.0")]) {
        Ok(Answer::Now(value)) => value,
        other => panic!("expected the gate, got {other:?}"),
    };
    assert_eq!(
        gate,
        shapes::ContractValue::to_value(&shapes::UpdateGate {
            min_version: "2.0.0".into(),
            known: true,
            required: true,
        })
    );
}
