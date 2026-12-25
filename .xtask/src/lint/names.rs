use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::lint::glass::tokens;
use crate::walk::files_under;

const HIDDEN: &str = "aria-hidden=";

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn has_attr(all: &[&str], names: &[&str]) -> bool {
    all.iter()
        .any(|t| names.iter().any(|name| t.starts_with(name)))
}

fn can_name(line: &str) -> bool {
    let all = tokens(line);
    let Some(first) = all.first() else {
        return false;
    };
    let component = first.starts_with(|c: char| c.is_ascii_uppercase());
    component
        || *first == "text"
        || *first == "children"
        || has_attr(&all, &["aria-label=", "aria-labelledby=", "alt="])
}

fn speaks(subtree: &[&str]) -> bool {
    let mut hidden_below = None;
    for line in subtree.iter().filter(|line| !line.trim().is_empty()) {
        let depth = indent(line);
        if hidden_below.is_some_and(|hidden| depth > hidden) {
            continue;
        }
        hidden_below = has_attr(&tokens(line), &[HIDDEN]).then_some(depth);
        if hidden_below.is_none() && can_name(line) {
            return true;
        }
    }
    false
}

pub fn unnamed_presses(source: &str, file: &str) -> Vec<String> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let all = tokens(line);
        if !matches!(all.first(), Some(&"button" | &"link"))
            || has_attr(&all, &["aria-label=", "aria-labelledby=", HIDDEN])
        {
            continue;
        }
        let end = lines[i + 1..]
            .iter()
            .position(|next| !next.trim().is_empty() && indent(next) <= indent(line))
            .map_or(lines.len(), |at| i + 1 + at);
        if !speaks(&lines[i + 1..end]) {
            found.push(format!("{file}:{}: a {} with no name", i + 1, all[0]));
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
            unnamed_presses(&fs::read_to_string(path).unwrap_or_default(), &rel)
        })
        .collect();
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("VoiceOver needs words: give it a text child or aria-label.");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::unnamed_presses;

    fn count(source: &str) -> usize {
        unnamed_presses(source, "f").len()
    }

    #[test]
    fn a_picture_alone_is_no_name() {
        assert_eq!(count("button press=go\n  image \"symbol:add\""), 1);
        assert_eq!(count("link href=\"/a\"\n  svg aria-hidden=\"true\""), 1);
        assert_eq!(count("button press=go\ntext \"sibling\""), 1);
    }

    #[test]
    fn hidden_words_are_no_name() {
        assert_eq!(
            count("button\n  column aria-hidden=true\n    text \"a\""),
            1
        );
        assert_eq!(count("button\n  text \"+\" aria-hidden=true"), 1);
    }

    #[test]
    fn words_a_label_or_a_component_name_it() {
        assert_eq!(count("button aria-label=t(\"close\")"), 0);
        assert_eq!(count("button\n  row\n\n    text \"a\""), 0);
        assert_eq!(count("button\n  image x alt=\"logo\""), 0);
        assert_eq!(count("link href=a\n  Row(item=item)"), 0);
        assert_eq!(count("button\n  column aria-hidden=true\n  text \"a\""), 0);
    }

    #[test]
    fn a_type_field_named_link_is_not_a_link() {
        assert_eq!(count("shape Row\n  link: string"), 0);
    }
}
