use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{json, Value};

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_or_empty(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn crate_name(entry: &Value) -> String {
    let krate = entry.get("crate").unwrap_or(entry);
    let name = krate
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let version = krate
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if name.is_empty() {
        String::new()
    } else {
        format!("{name} {version}").trim().to_string()
    }
}

fn license_file(dir: &Path) -> Option<PathBuf> {
    [
        "LICENSE",
        "LICENSE.md",
        "LICENSE.txt",
        "license",
        "license.md",
    ]
    .iter()
    .map(|name| dir.join(name))
    .find(|path| path.exists())
}

pub fn run(root: &Path, args: &[&str]) -> Result<ExitCode, String> {
    let Some(rust_path) = args.first().copied() else {
        return Err("usage: xtask licenses <cargo-about.json>".into());
    };
    let rust: Value = serde_json::from_str(&read(Path::new(rust_path))?)
        .map_err(|e| format!("{rust_path}: {e}"))?;
    let licenses = rust["licenses"].as_array().cloned().unwrap_or_default();
    if licenses.is_empty() {
        return Err("cargo about output has no licenses".into());
    }

    let mut blocks = vec![
        "Push Bot은 아래 오픈소스 소프트웨어를 사용해요. 각 소프트웨어의 저작권자와 라이선스 전문을 함께 적어요.".to_string(),
        "jpeg-encoder 0.7.1: This software is based in part on the work of the Independent JPEG Group.".to_string(),
        "cssparser 0.38.0, dtoa-short 0.3.5 (MPL-2.0): https://github.com/servo/rust-cssparser https://github.com/servo/rust-cssparser/tree/main/dtoa-short".to_string(),
    ];
    for license in &licenses {
        let id = license["id"].as_str().unwrap_or("UNKNOWN");
        let name = license["name"].as_str().unwrap_or(id);
        let mut used: Vec<String> = license["used_by"]
            .as_array()
            .into_iter()
            .flatten()
            .map(crate_name)
            .filter(|name| !name.is_empty())
            .collect();
        used.sort();
        used.dedup();
        blocks.push(format!("## {name} ({id})"));
        blocks.push(format!("Used by: {}", used.join(", ")));
        blocks.push(
            license["text"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_string(),
        );
    }

    let exact_license = read_or_empty(&root.join(".exact/checkout/LICENSE"));
    let pkg: Value = serde_json::from_str(&read(&root.join("package.json"))?)
        .map_err(|e| format!("package.json: {e}"))?;
    let mut deps: Vec<String> = pkg["dependencies"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, _)| name.clone())
        .collect();
    deps.sort();
    blocks.push("## JavaScript 런타임 패키지".to_string());
    for name in deps {
        let dir = root.join("node_modules").join(&name);
        if !dir.exists() {
            return Err(format!("missing runtime dependency: {name}"));
        }
        let real = fs::canonicalize(&dir).unwrap_or(dir);
        let manifest: Value = serde_json::from_str(&read(&real.join("package.json"))?)
            .map_err(|e| format!("{name}/package.json: {e}"))?;
        let license = manifest["license"]
            .as_str()
            .or_else(|| manifest["licenses"][0]["type"].as_str())
            .unwrap_or("MIT");
        let text = license_file(&real)
            .map(|path| read_or_empty(&path))
            .or_else(|| name.starts_with("@exact/").then(|| exact_license.clone()))
            .unwrap_or_default();
        let version = manifest["version"].as_str().unwrap_or_default();
        blocks.push(format!("{name} {version} — {license}"));
        if !text.trim().is_empty() {
            blocks.push(text.trim().to_string());
        }
    }

    let exact_notice = read_or_empty(&root.join(".exact/checkout/NOTICE"));
    if !exact_license.is_empty() {
        blocks.push("## Exact 프레임워크 (MIT)".to_string());
        blocks.push(exact_license.trim().to_string());
        if !exact_notice.is_empty() {
            blocks.push(exact_notice.trim().to_string());
        }
    }
    let font_license = read_or_empty(&root.join("assets/fonts/NotoSansKR-OFL.txt"));
    if !font_license.is_empty() {
        blocks.push("## Noto Sans KR (SIL Open Font License 1.1)".to_string());
        blocks.push(font_license.trim().to_string());
    }

    let out = json!({
        "source": "scripts/generate-licenses.sh (cargo about --target aarch64-apple-ios + package.json runtime dependencies)",
        "documents": {
            "openSourceLicenses": {
                "title": "오픈소스 라이선스",
                "effective": "버전 1.3 · 이 앱에 포함된 오픈소스 소프트웨어의 저작권 고지와 라이선스 전문이에요.",
                "blocks": blocks,
            }
        }
    });
    let target = root.join("src/features/terms/licenses.json");
    let mut text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    text.push('\n');
    fs::write(&target, text).map_err(|e| format!("{}: {e}", target.display()))?;
    println!("wrote {}", target.display());
    Ok(ExitCode::SUCCESS)
}
