use std::fs;
use std::path::PathBuf;

use pb_xtask::api_origin::{origin_env, NAME};
use pb_xtask::rustup::Env;

fn unescape(text: &str) -> String {
    text.replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\r", "\r")
}

#[test]
fn origin_env_answers_what_the_typescript_wrapper_answered() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/api_origin.cases");
    let text = fs::read_to_string(path).unwrap();
    let mut count = 0;
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 4, "{line:?}");
        let (args, env_text, files, expected) = (fields[0], fields[1], fields[2], fields[3]);
        let args: Vec<&str> = args.split(' ').filter(|a| !a.is_empty()).collect();
        let env: Env = env_text
            .split(',')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap();
                (k.to_string(), v.to_string())
            })
            .collect();
        let files: Vec<String> = files
            .split('\x1f')
            .filter(|f| !f.is_empty())
            .map(unescape)
            .collect();
        let got = match origin_env(&args, &env, &files) {
            Ok(out) => format!("ok:{}", out.get(NAME).map(String::as_str).unwrap_or("-")),
            Err(_) => "err".to_string(),
        };
        assert_eq!(got, expected, "{line:?}");
        count += 1;
    }
    assert!(count >= 1350, "{count}");
}
