use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::walk::files_under;

const SETTLE_MS: f64 = 300.0;

const OPENER_SUFFIXES: &[&str] = &[
    "bell",
    "chat-name",
    "settings",
    "more",
    "open",
    "submit",
    "logout",
    "delete",
    "remove",
    "clear",
    "export",
    "action",
    "alert-ok",
    "confirm",
    "save",
    "create",
    "agree",
    "start",
    "close",
    "go",
    "apply",
];
const OPENER_PREFIXES: &[&str] = &["menu-", "open-", "plan-", "add-", "bot-"];
const OPENER_NAMES: &[&str] = &["qs-doc", "schedule-add"];

#[derive(Debug, PartialEq)]
pub struct Finding {
    pub line: usize,
    pub opened: String,
    pub step: String,
}

fn target_of(rest: &[&str]) -> String {
    let t = rest.first().copied().unwrap_or("");
    let t = t.strip_prefix('"').unwrap_or(t);
    t.strip_suffix('"').unwrap_or(t).to_string()
}

fn is_opener(target: &str) -> bool {
    OPENER_SUFFIXES.iter().any(|s| target.ends_with(s))
        || OPENER_PREFIXES.iter().any(|p| target.starts_with(p))
        || OPENER_NAMES.contains(&target)
}

fn js_number(text: &str) -> f64 {
    let t = text.trim();
    let radix = [
        ("0x", 16),
        ("0X", 16),
        ("0b", 2),
        ("0B", 2),
        ("0o", 8),
        ("0O", 8),
    ]
    .iter()
    .find_map(|(prefix, radix)| t.strip_prefix(prefix).map(|digits| (digits, *radix)));
    match (t, radix) {
        ("", _) => 0.0,
        ("Infinity" | "+Infinity", _) => f64::INFINITY,
        ("-Infinity", _) => f64::NEG_INFINITY,
        (_, Some((digits, radix))) => {
            u64::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64)
        }
        _ if t.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E') || t.contains('_') => {
            f64::NAN
        }
        _ => t.parse().unwrap_or(f64::NAN),
    }
}

pub fn unsettled_taps(source: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut opened: Option<(usize, String)> = None;
    for (index, raw) in source.split('\n').enumerate() {
        let text = raw.trim();
        let mut words = text.split_whitespace();
        let verb = words.next().unwrap_or("");
        let rest: Vec<&str> = words.collect();
        if verb == "test" {
            opened = None;
        }
        if verb == "clock" {
            let arg = rest.first().copied().unwrap_or("");
            if arg == "settle" || (arg.starts_with('+') && js_number(&arg[1..]) >= SETTLE_MS) {
                opened = None;
            }
            continue;
        }
        if matches!(verb, "tap" | "type" | "pick") {
            if let Some((_, previous)) = &opened {
                findings.push(Finding {
                    line: index + 1,
                    opened: previous.clone(),
                    step: text.to_string(),
                });
            }
            let opens =
                verb == "tap" && (rest.contains(&"contextmenu") || is_opener(&target_of(&rest)));
            opened = opens.then(|| (index + 1, text.to_string()));
            continue;
        }
        if verb == "back" {
            opened = Some((index + 1, text.to_string()));
        }
    }
    findings
}

pub fn run(root: &Path) -> ExitCode {
    let skip = |path: &Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with('.') || name == "node_modules" || path == root.join("target")
    };
    let keep = |name: &str| name.ends_with(".test.contract");
    let mut bad = 0;
    for path in files_under(root, &skip, &keep) {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        for f in unsettled_taps(&fs::read_to_string(&path).unwrap_or_default()) {
            bad += 1;
            println!("{rel}:{}: {}  <- after {}", f.line, f.step, f.opened);
        }
    }
    println!("{bad} unsettled");
    if bad == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::js_number;

    #[test]
    fn numbers_read_the_way_javascript_number_reads_them() {
        for (text, want) in [
            ("inf", f64::NAN),
            ("infinity", f64::NAN),
            ("nan", f64::NAN),
            ("Infinity", f64::INFINITY),
            ("-Infinity", f64::NEG_INFINITY),
            ("0x12C", 300.0),
            ("0X10", 16.0),
            ("0b11", 3.0),
            ("0o7", 7.0),
            ("0x", f64::NAN),
            ("-0x10", f64::NAN),
            ("1e3", 1000.0),
            ("5.", 5.0),
            (".5", 0.5),
            ("+5", 5.0),
            (" 5 ", 5.0),
            ("", 0.0),
            ("1_0", f64::NAN),
        ] {
            let got = js_number(text);
            assert!(
                got == want || (got.is_nan() && want.is_nan()),
                "{text}: {got}"
            );
        }
    }
}
