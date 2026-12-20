use exact_runner::DataSource;

use crate::shared::infra::constants::{ENV_FILES, ORIGIN_SETTING, TRUST_SETTING};
use crate::shared::infra::http::API_ORIGIN;
use crate::shared::infra::origin::resolve_origin;
use crate::PushBot;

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
