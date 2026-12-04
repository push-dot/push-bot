use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::walk::files_under;

fn has(line: &str, attr: &str) -> bool {
    let needle = format!("{attr}=");
    line.match_indices(&needle).any(|(at, _)| {
        at == 0
            || line[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
    })
}

fn has_corner_radius(line: &str) -> bool {
    ["top", "bottom"].iter().any(|v| {
        ["left", "right"]
            .iter()
            .any(|h| has(line, &format!("border-{v}-{h}-radius")))
    })
}

pub fn own_fill(line: &str) -> Option<&'static str> {
    if has(line, "backgroundMaterial") {
        return None;
    }
    if has(line, "background-image") || line.contains("gradient(") {
        return Some("a gradient or image background");
    }
    if !has(line, "background-color") {
        return None;
    }
    if has(line, "border-radius") && has_corner_radius(line) {
        return Some("two corner radii");
    }
    if has(line, "box-shadow") && !has_shadow_none(line) && !has(line, "border") {
        return Some("a background under an outer shadow");
    }
    None
}

fn has_shadow_none(line: &str) -> bool {
    let needle = "box-shadow=\"none\"";
    line.match_indices(needle).any(|(at, _)| {
        at == 0
            || line[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
    })
}

fn indent(line: &str) -> usize {
    line.chars().count() - line.trim_start().chars().count()
}

fn is_code(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && !t.starts_with("//")
}

fn starts_with_word(line: &str, words: &[&str]) -> bool {
    let t = line.trim_start();
    words.iter().any(|w| {
        t.strip_prefix(w)
            .is_some_and(|rest| rest.chars().next().is_some_and(char::is_whitespace))
    })
}

pub fn late_children(source: &str, file: &str) -> Vec<String> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(why) = own_fill(line) else { continue };
        if starts_with_word(line, &["text"]) {
            continue;
        }
        let Some(first) = lines[i + 1..].iter().find(|l| is_code(l)) else {
            continue;
        };
        if indent(first) <= indent(line) {
            continue;
        }
        if starts_with_word(first, &["for", "if", "match"]) {
            let head = first.trim().split(' ').next().unwrap_or("");
            found.push(format!(
                "{file}:{}: a box with {why} gets its first child late ({head})",
                i + 1
            ));
        }
    }
    found
}

pub fn run(root: &Path) -> ExitCode {
    let skip = |path: &Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with('.')
            || name == "node_modules"
            || name == "docs"
            || path == root.join("target")
    };
    let keep = |name: &str| name.ends_with(".contract") && !name.ends_with(".test.contract");
    let found: Vec<String> = files_under(root, &skip, &keep)
        .iter()
        .flat_map(|path| {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned();
            late_children(&fs::read_to_string(path).unwrap_or_default(), &rel)
        })
        .collect();
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("Put these children in an unpainted column made with the box (docs/exact-issues/fill-covers-late-children.md).");
    ExitCode::FAILURE
}
