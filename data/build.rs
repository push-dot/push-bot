#[allow(dead_code)]
#[path = "src/infra/constants.rs"]
mod constants;
#[path = "src/infra/origin.rs"]
mod origin;

use std::path::Path;

use constants::{ENV_FILES, ORIGIN_SETTING, PASSED_SETTINGS, PREVIEW_SETTING, TRUST_SETTING};

fn main() {
    contract::build_rust(Path::new("../app.contract")).expect("contract rust");
    contract::build_module_rust(Path::new("../app.contract")).expect("module bindings");
    println!("cargo:rerun-if-env-changed={ORIGIN_SETTING}");
    println!("cargo:rerun-if-env-changed={TRUST_SETTING}");
    println!("cargo:rerun-if-env-changed={PREVIEW_SETTING}");
    println!("cargo:rustc-check-cfg=cfg(push_bot_preview)");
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
    let preview = std::env::var(PREVIEW_SETTING).ok();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").ok();
    if let Some(refusal) = origin::preview_refusal(preview.as_deref(), trust.as_deref(), arch.as_deref()) {
        panic!("{refusal}");
    }
    if preview.as_deref() == Some("1") {
        println!("cargo:rustc-cfg=push_bot_preview");
    }
    for name in PASSED_SETTINGS {
        println!("cargo:rerun-if-env-changed={name}");
        let value = std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| files.iter().find_map(|f| origin::setting_in(f, name)).map(str::to_string));
        println!("cargo:rustc-env={name}={}", value.unwrap_or_default());
    }
    match origin::resolve_origin(set.as_deref(), &files, trust.as_deref()) {
        Ok(origin) => println!("cargo:rustc-env={ORIGIN_SETTING}={origin}"),
        Err(error) => panic!("{error}"),
    }
}
