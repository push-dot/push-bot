use std::path::Path;

use exact_kernel::{Kernel, PropId};
use exact_runner::{Outcome, Response, Runner};

fn answered(url: &str) -> Outcome {
    let data = if url.contains("/me/consents") {
        r#"{"updatedAt":null,"terms":{"version":"1.3","age14At":"x","serviceTermsAt":"x","privacyAt":"x","marketing":false,"marketingAt":null}}"#
    } else if url.contains("/me/bot-access") {
        r#"{"status":"ADMITTED","phoneVerified":true}"#
    } else {
        "{}"
    };
    Outcome::Response(Response {
        status: 200,
        headers: vec![],
        body: format!(r#"{{"data":{data}}}"#).into_bytes(),
    })
}

fn modal_detents(path: &str) -> Vec<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&file).expect("app.contract compiles");
    let session = r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":9999999999999,"userId":"u1"}"#;
    let store = [("session".to_string(), session.as_bytes().to_vec())].into_iter().collect();
    let mut r = Runner::boot_stored(
        plan,
        push_bot_data::PushBot::default(),
        Kernel::with_monospace(),
        store,
        Default::default(),
        path,
    )
    .expect("the app boots");
    r.data_ready().expect("the data module is ready");
    for _ in 0..20 {
        for request in r.take_requests() {
            r.fulfill(request.ticket, answered(&request.request.url)).expect("the answer commits");
        }
    }
    let arena = r.kernel().arena();
    arena
        .iter_live()
        .map(|slot| arena.props(slot))
        .filter(|props| props.str(PropId::NavigationPresentation) == Some("modal"))
        .map(|props| props.str(PropId::NavigationDetent).unwrap_or_default().to_string())
        .collect()
}

#[test]
fn the_consent_sheet_over_the_new_bot_sheet_is_never_sized_to_its_content() {
    assert_eq!(modal_detents("/bots/b1/color"), ["fit-content"]);
    let consent = modal_detents("/new-bot/p1/teal/consent");
    assert!(!consent.is_empty());
    assert!(!consent.iter().any(|detent| detent == "fit-content"), "{consent:?}");
}
