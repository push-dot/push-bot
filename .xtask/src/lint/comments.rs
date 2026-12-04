use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::walk::files_under;

const EXACT_ACCEPT: &str = "// exact-accept ";

const GENERATED_HEADERS: &[(&str, &str)] = &[
    ("theme/tokens.contract", "// Generated from push-fe "),
    ("theme/tokens.contract", "// Do not edit. Run `bun run xtask sync tokens"),
];

fn is_exact_directive(text: &str) -> bool {
    text.trim()
        .strip_prefix(EXACT_ACCEPT)
        .is_some_and(|rule| !rule.is_empty() && rule.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
}

fn is_generated_header(rel: &str, text: &str) -> bool {
    GENERATED_HEADERS
        .iter()
        .any(|(file, head)| *file == rel && text.trim().starts_with(head))
}

pub fn contract_comments(src: &str) -> Vec<(usize, String)> {
    src.lines()
        .enumerate()
        .filter_map(|(at, line)| {
            let mut quoted = false;
            let mut escaped = false;
            let mut prev = ' ';
            for (i, c) in line.char_indices() {
                if quoted {
                    match (escaped, c) {
                        (true, _) => escaped = false,
                        (false, '\\') => escaped = true,
                        (false, '"') => quoted = false,
                        _ => {}
                    }
                } else if c == '"' {
                    quoted = true;
                } else if c == '/' && prev == '/' && line[..i - 1].chars().next_back().is_none_or(char::is_whitespace) {
                    return Some((at + 1, line[i - 1..].to_string()));
                }
                prev = if quoted { ' ' } else { c };
            }
            None
        })
        .collect()
}

fn raw_string_end(chars: &[char], at: usize) -> Option<usize> {
    let mut i = at;
    if chars.get(i) == Some(&'b') {
        i += 1;
    }
    if chars.get(i) != Some(&'r') {
        return None;
    }
    i += 1;
    let hashes = chars[i..].iter().take_while(|c| **c == '#').count();
    i += hashes;
    if chars.get(i) != Some(&'"') {
        return None;
    }
    i += 1;
    while i < chars.len() {
        if chars[i] == '"' && chars[i + 1..].iter().take_while(|c| **c == '#').count() >= hashes {
            return Some(i + 1 + hashes);
        }
        i += 1;
    }
    Some(chars.len())
}

pub fn rust_comments(src: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = src.chars().collect();
    let mut found = vec![];
    let mut line = 1;
    let mut i = 0;
    let text = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && next == Some('/') {
            let end = chars[i..].iter().position(|c| *c == '\n').map_or(chars.len(), |p| i + p);
            found.push((line, text(i, end)));
            i = end;
        } else if c == '/' && next == Some('*') {
            let start = i;
            let first = line;
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            found.push((first, text(start, i)));
        } else if let Some(end) = raw_string_end(&chars, i).filter(|_| c == 'r' || (c == 'b' && next == Some('r'))) {
            line += chars[i..end].iter().filter(|c| **c == '\n').count();
            i = end;
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    i += 1;
                }
                if chars.get(i) == Some(&'\n') {
                    line += 1;
                }
                i += 1;
            }
            i += 1;
        } else if c == '\'' {
            let escaped = next == Some('\\');
            let plain = chars.get(i + 2) == Some(&'\'');
            if escaped {
                i += 2;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if plain {
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    found
}

pub fn offences(rel: &str, src: &str) -> Vec<String> {
    let comments = if rel.ends_with(".contract") {
        contract_comments(src)
    } else if rel.ends_with(".rs") {
        rust_comments(src)
    } else {
        vec![]
    };
    comments
        .into_iter()
        .filter(|(_, text)| !is_exact_directive(text) && !is_generated_header(rel, text))
        .map(|(line, text)| format!("{rel}:{line}: comment `{}`", text.trim()))
        .collect()
}

pub fn run(root: &Path) -> ExitCode {
    let skip = |path: &Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        (name.starts_with('.') && name != ".xtask") || name == "node_modules" || name == "target"
    };
    let keep = |name: &str| name.ends_with(".contract") || name.ends_with(".rs");
    let found: Vec<String> = files_under(root, &skip, &keep)
        .iter()
        .flat_map(|path| {
            let rel = path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned();
            offences(&rel, &fs::read_to_string(path).unwrap_or_default())
        })
        .collect();
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("No comments in .contract or .rs: put the meaning in a name (component, action, constant, function) or a test name (coding-hooks frontend). Only `// exact-accept <rule>` and the generated header of theme/tokens.contract are allowed.");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_line_comment_is_found_and_url_is_not() {
        assert_eq!(contract_comments("  // why\ntext \"a // b\" url=\"https://x\"\n  box // end\n").len(), 2);
        assert!(contract_comments("answer source a with {\"u\": \"https://x\"}\n").is_empty());
    }

    #[test]
    fn exact_accept_directive_is_allowed_but_prose_is_not() {
        assert!(offences("a.contract", "  // exact-accept lower-key-position\n").is_empty());
        assert_eq!(offences("a.contract", "  // exact-accept because I say so\n").len(), 1);
    }

    #[test]
    fn generated_header_is_allowed_only_in_its_file() {
        let head = "// Generated from push-fe x at y by xtask sync tokens.\n";
        assert!(offences("theme/tokens.contract", head).is_empty());
        assert_eq!(offences("screens/a.contract", head).len(), 1);
    }

    #[test]
    fn rust_comments_of_every_kind_are_found() {
        let src = "//! a\n/// b\nfn f() {} // c\n/* d /* e */ f */\nfn g() {}\n";
        assert_eq!(rust_comments(src).iter().map(|c| c.0).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
    }

    #[test]
    fn rust_strings_chars_and_lifetimes_hide_slashes() {
        let src = "const A: &str = \"// x\";\nconst B: &str = r#\"/* y \" */\"#;\nconst C: char = '/';\nfn f<'a>(x: &'a str, y: char) -> bool { y == '\\'' && x == \"\\\"//\" }\n";
        assert!(rust_comments(src).is_empty());
    }
}
