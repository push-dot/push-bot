#[allow(dead_code, reason = "the app's constants file is included here for five of its names")]
#[path = "shared/infra/constants.rs"]
mod constants;
#[path = "shared/infra/origin.rs"]
mod origin;

use std::path::Path;

use constants::{ENV_FILES, MOCK_SETTING, ORIGIN_SETTING, PASSED_SETTINGS, TRUST_SETTING};

fn main() {
    contract::build_rust(Path::new("../app.contract")).expect("contract rust");
    contract::build_module_rust(Path::new("../app.contract")).expect("module bindings");
    println!("cargo:rerun-if-env-changed={ORIGIN_SETTING}");
    println!("cargo:rerun-if-env-changed={TRUST_SETTING}");
    println!("cargo:rerun-if-env-changed={MOCK_SETTING}");
    let mock = std::env::var(MOCK_SETTING).ok();
    println!("cargo:rustc-env={MOCK_SETTING}={}", mock.as_deref().unwrap_or(""));
    println!("cargo:rustc-check-cfg=cfg(push_bot_mock)");
    if mock.as_deref() == Some("1") {
        println!("cargo:rustc-cfg=push_bot_mock");
    }
    let trust = std::env::var(TRUST_SETTING).ok();
    if mock.as_deref() == Some("1") && trust.as_deref() == Some(constants::PRODUCTION_TRUST) {
        panic!("{MOCK_SETTING}=1 is development-only: unset it for a production build");
    }
    println!("cargo:rerun-if-changed=..");
    let files: Vec<String> = ENV_FILES
        .iter()
        .map(|name| Path::new("..").join(name))
        .filter_map(|path| {
            std::fs::read_to_string(&path)
                .ok()
                .inspect(|_| println!("cargo:rerun-if-changed={}", path.display()))
        })
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let set = std::env::var(ORIGIN_SETTING).ok();
    let trust = std::env::var(TRUST_SETTING).ok();
    let origin = match origin::resolve_origin(set.as_deref(), &files, trust.as_deref()) {
        Ok(origin) => origin,
        Err(error) => panic!("{error}"),
    };
    for name in PASSED_SETTINGS {
        println!("cargo:rerun-if-env-changed={name}");
        let value = std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| files.iter().find_map(|f| origin::setting_in(f, name)).map(str::to_string));
        let value = match name {
            constants::LEGAL_DRAFT_HOST_SETTING => origin::draft_host(value.as_deref(), trust.as_deref(), &origin),
            constants::SHORT_ORIGIN_SETTING => {
                let short = origin::short_origin(value.as_deref(), trust.as_deref()).unwrap_or_else(|error| panic!("{error}"));
                let granted = if short.is_empty() { &origin } else { &short };
                println!("cargo:rustc-env=PUSH_BOT_SHORT_GRANT=net.fetch {granted}");
                short
            }
            _ => value.unwrap_or_default(),
        };
        println!("cargo:rustc-env={name}={value}");
    }
    println!("cargo:rustc-env={ORIGIN_SETTING}={origin}");
}
