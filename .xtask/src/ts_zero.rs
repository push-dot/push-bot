use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

const EXTENSIONS: &[&str] = &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];
const EXACT_DATA_SHIM: &str = "app.ts";
const GROUPS: &[&str] = &[
    "app.ts",
    "src/",
    "domain/",
    "tests/",
    "screens/, components/",
    "scripts/",
    "other",
];

pub fn counted(file: &str) -> bool {
    EXTENSIONS.iter().any(|e| file.ends_with(e))
        && file != "exact.mjs"
        && file != "app.config.js"
        && file != EXACT_DATA_SHIM
        && !file.starts_with("docs/")
}

pub fn group_of(file: &str) -> &'static str {
    let index = if file == "app.ts" {
        0
    } else if file.starts_with("src/") {
        1
    } else if file.starts_with("domain/") {
        2
    } else if file.starts_with("tests/") {
        3
    } else if file.starts_with("screens/") || file.starts_with("components/") {
        4
    } else if file.starts_with("scripts/") {
        5
    } else {
        6
    };
    GROUPS[index]
}

pub fn listed_files(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut files: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .split('\n')
        .filter(|f| counted(f) && root.join(f).exists())
        .map(String::from)
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

fn line_count(path: &Path) -> usize {
    fs::read(path)
        .map(|bytes| bytes.iter().filter(|b| **b == b'\n').count())
        .unwrap_or(0)
}

pub fn run(root: &Path, args: &[&str]) -> ExitCode {
    let strict = args.contains(&"--strict");
    let listed = match listed_files(root) {
        Ok(listed) => listed,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let files: Vec<(String, usize)> = listed
        .into_iter()
        .map(|f| {
            let n = line_count(&root.join(&f));
            (f, n)
        })
        .collect();
    if args.contains(&"--list") {
        for (file, lines) in &files {
            println!("{lines:>6}  {file}");
        }
    }
    for group in GROUPS {
        let own: Vec<usize> = files
            .iter()
            .filter(|(f, _)| group_of(f) == *group)
            .map(|(_, n)| *n)
            .collect();
        println!(
            "{group:<24} {:>4} files {:>7} lines",
            own.len(),
            own.iter().sum::<usize>()
        );
    }
    let total: usize = files.iter().map(|(_, n)| n).sum();
    let note = if strict {
        ""
    } else {
        " (report only; --strict fails when not 0)"
    };
    println!(
        "TypeScript and JavaScript left: {} files, {total} lines{note}",
        files.len()
    );
    if strict && !files.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_and_markup_extension_is_counted_but_the_launcher_eas_config_exact_data_shim_and_docs_are_not(
    ) {
        for file in [
            "a.ts",
            "a.tsx",
            "a.mts",
            "a.cts",
            "a.js",
            "a.jsx",
            "a.mjs",
            "a.cjs",
            "screens/me/overlay.ts",
            "components/x/helper.ts",
        ] {
            assert!(counted(file), "{file}");
        }
        for file in [
            "exact.mjs",
            "app.config.js",
            "app.ts",
            "docs/exact-issues/x/app.ts",
            "a.rs",
            "a.json",
            "app.contract.d.ts.map",
        ] {
            assert!(!counted(file), "{file}");
        }
    }

    #[test]
    fn a_file_belongs_to_the_first_group_that_claims_it() {
        assert_eq!(group_of("app.ts"), "app.ts");
        assert_eq!(group_of("screens/me/overlay.ts"), "screens/, components/");
        assert_eq!(group_of("scripts/a.test.ts"), "scripts/");
        assert_eq!(group_of("tools/x.ts"), "other");
    }

    #[test]
    fn a_tree_git_cannot_list_is_an_error_not_zero_files() {
        let dir = std::env::temp_dir().join(format!("pbx-nogit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(listed_files(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
