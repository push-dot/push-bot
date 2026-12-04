use exact_runner::DataSource;

use crate::infra::constants::{ENV_FILES, ORIGIN_SETTING, TRUST_SETTING};
use crate::infra::http::API_ORIGIN;
use crate::infra::origin::resolve_origin;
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
    let app = include_str!("../../app.ts").replace("${API_ORIGIN}", API_ORIGIN);
    let declared: Vec<&str> = app
        .split("export const grants = `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .expect("app.ts declares its grants")
        .lines()
        .collect();
    assert_eq!(grants.lines().collect::<Vec<_>>(), declared);
}

#[test]
fn the_legal_version_the_terms_are_signed_under_is_the_one_every_shipped_document_names() {
    let named: std::collections::BTreeSet<String> = crate::terms::documents()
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
    assert_eq!(named.into_iter().collect::<Vec<_>>(), [crate::domain::constants::LEGAL_VERSION]);
}
