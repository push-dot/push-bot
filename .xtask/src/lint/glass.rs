use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::walk::files_under;

const GLASS: &str = "backgroundMaterial=\"glass\"";

fn tokens(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let (mut start, mut depth, mut quote) = (None, 0usize, None::<char>);
    for (at, c) in line.char_indices() {
        if start.is_none() && !c.is_whitespace() {
            start = Some(at);
        }
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '`' => quote = Some(c),
            None if c == '(' => depth += 1,
            None if c == ')' => depth = depth.saturating_sub(1),
            None if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    found.push(&line[s..at]);
                }
            }
            None => {}
        }
    }
    if let Some(s) = start {
        found.push(&line[s..]);
    }
    found
}

fn paint_of(token: &str, interactive: bool) -> Option<&str> {
    let (name, value) = token.split_once('=').unwrap_or((token, ""));
    let painted = name.starts_with("background") && name != "backgroundMaterial"
        || name == "border"
        || name.starts_with("border-") && !name.ends_with("-radius")
        || name.starts_with("outline")
        || interactive && name == "box-shadow" && value != "\"none\"";
    painted.then_some(name)
}

pub fn painted_glass(source: &str, file: &str) -> Vec<String> {
    source
        .split('\n')
        .enumerate()
        .filter_map(|(i, line)| {
            let all = tokens(line);
            if !all.contains(&GLASS) {
                return None;
            }
            let interactive = matches!(all.first().copied(), Some("button" | "link"));
            let names: Vec<&str> = all.iter().filter_map(|t| paint_of(t, interactive)).collect();
            (!names.is_empty()).then(|| {
                format!(
                    "{file}:{}: glass with {} (owner rule: glass has no background, border or outline, and a glass button or link has no shadow)",
                    i + 1,
                    names.join(", ")
                )
            })
        })
        .collect()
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
            painted_glass(&fs::read_to_string(path).unwrap_or_default(), &rel)
        })
        .collect();
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("Remove the paint: the glass material is the whole look.");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::painted_glass;

    fn names(line: &str) -> usize {
        painted_glass(line, "f").len()
    }

    #[test]
    fn clean_glass_passes() {
        assert_eq!(names("button width=44 border-radius=22 border-top-left-radius=4 backgroundMaterial=\"glass\" box-shadow=\"none\""), 0);
    }

    #[test]
    fn background_color_on_glass_fails() {
        assert_eq!(
            names("button backgroundMaterial=\"glass\" background-color=\"push.fill\""),
            1
        );
    }

    #[test]
    fn border_forms_on_glass_fail() {
        for attr in [
            "border=\"1px solid push.line\"",
            "border-color=\"push.line\"",
            "border-width=1",
            "border-bottom=\"1px solid red\"",
        ] {
            assert_eq!(
                names(&format!("row {attr} backgroundMaterial=\"glass\"")),
                1,
                "{attr}"
            );
        }
    }

    #[test]
    fn outline_and_shadow_ring_on_glass_fail() {
        assert_eq!(
            names("row backgroundMaterial=\"glass\" outline=\"1px solid red\""),
            1
        );
        assert_eq!(
            names("button backgroundMaterial=\"glass\" box-shadow=\"push.shadow.glass\""),
            1
        );
    }

    #[test]
    fn a_glass_field_keeps_the_shadow_the_way_fo_mobile_draws_it() {
        assert_eq!(
            names("row backgroundMaterial=\"glass\" box-shadow=\"push.shadow.glass\""),
            0
        );
        assert_eq!(
            names("row backgroundMaterial=\"glass\" box-shadow=\"push.shadow.glass\" border=1"),
            1
        );
    }

    #[test]
    fn conditional_paint_with_spaces_fails() {
        assert_eq!(
            names("button backgroundMaterial=\"glass\" background-color=(on ? \"a\" : \"b\")"),
            1
        );
    }

    #[test]
    fn paint_without_glass_is_not_this_lints_business() {
        assert_eq!(names("row background-color=\"push.bg\" border=\"1px solid red\" backgroundMaterial=\"thin\""), 0);
        assert_eq!(
            names("row title=\"backgroundMaterial=\\\"glass\\\"\" background-color=\"x\""),
            0
        );
    }

    #[test]
    fn message_names_file_line_and_attrs() {
        let got = painted_glass(
            "a\nrow backgroundMaterial=\"glass\" border=1 outline=\"x\"",
            "p.contract",
        );
        assert_eq!(got.len(), 1);
        assert!(got[0].starts_with("p.contract:2: glass with border, outline"));
    }
}
