use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::lint::glass::tokens;
use crate::walk::files_under;

const GROUNDS: [&str; 2] = ["push.bg", "push.bg2"];

fn is_hard(token: &str) -> bool {
    token.starts_with("-exact-scroll-edge-effect-style=") && token.contains("hard")
}

fn is_ground(token: &str) -> bool {
    token
        .strip_prefix("background-color=")
        .is_some_and(|value| {
            let words: Vec<&str> = value.split('"').skip(1).step_by(2).collect();
            !words.is_empty() && words.iter().all(|word| GROUNDS.contains(word))
        })
}

pub fn bare_hard_edges(source: &str, file: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut style = "";
    for (i, line) in source.split('\n').enumerate() {
        let all = tokens(line);
        let Some(first) = all.first().copied() else {
            continue;
        };
        if !line.starts_with(' ') {
            style = if first == "style" {
                all.get(1).copied().unwrap_or("")
            } else {
                ""
            };
        }
        let mut fault = |what: &str| found.push(format!("{file}:{}: {what}", i + 1));
        if first.starts_with('-') {
            if all.iter().any(|t| is_hard(t)) && style != "headerEdge" {
                fault("a hard edge belongs on the element or in style headerEdge");
            }
            continue;
        }
        if first == "use" || first == "style" {
            continue;
        }
        let hard = all.iter().any(|t| *t == "class=headerEdge" || is_hard(t));
        if hard && !all.iter().any(|t| is_ground(t)) {
            fault("hard edge without background-color=\"push.bg\" or \"push.bg2\"");
        }
    }
    found
}

pub fn run(root: &Path) -> ExitCode {
    let keep = |name: &str| name.ends_with(".contract") && !name.ends_with(".test.contract");
    let found: Vec<String> = files_under(&root.join("src"), &|_| false, &keep)
        .iter()
        .chain([root.join("app.contract")].iter())
        .flat_map(|path| {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned();
            bare_hard_edges(&fs::read_to_string(path).unwrap_or_default(), &rel)
        })
        .collect();
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("A scroller with a hard edge needs its own background-color, or iOS 26 keeps the bar in the old look after a light or dark change.");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::bare_hard_edges;

    fn count(source: &str) -> usize {
        bare_hard_edges(source, "f").len()
    }

    #[test]
    fn a_hard_edge_needs_its_own_ground() {
        assert_eq!(count("  scroll flex=1 class=headerEdge"), 1);
        assert_eq!(
            count("  list -exact-scroll-edge-effect-style=\"top hard, bottom soft\""),
            1
        );
        assert_eq!(
            count("  scroll class=headerEdge background-color=\"push.bg\""),
            0
        );
        assert_eq!(
            count("  list -exact-scroll-edge-effect-style=\"top soft\""),
            0
        );
    }

    #[test]
    fn only_the_shared_style_may_hold_a_hard_edge() {
        let attr = "  -exact-scroll-edge-effect-style=\"top hard\"";
        assert_eq!(count(&format!("style headerEdge\n{attr}")), 0);
        assert_eq!(count(&format!("style other\n{attr}")), 1);
    }

    #[test]
    fn an_unknown_ground_fails() {
        let scroll = "  scroll class=headerEdge background-color=";
        assert_eq!(
            count(&format!("{scroll}(file ? \"push.bg2\" : \"push.bg\")")),
            0
        );
        assert_eq!(count(&format!("{scroll}\"transparent\"")), 1);
    }
}
