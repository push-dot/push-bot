use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

const ROOT_CODE: &[&str] = &["app.contract", "app.test.contract"];
const TOOLING: &[&str] = &[".xtask/", ".contract-comments/", ".exact/", "docs/"];
const OLD_DIRS: &[&str] = &["data/", "screens/", "components/", "domain/", "theme/"];
const SRC_TOP: &[&str] = &[
    "app",
    "screens",
    "features",
    "shared",
    "theme",
    "tests",
    "Cargo.toml",
    "build.rs",
    "rustfmt.toml",
    "lib.rs",
];
const FEATURE_ROOT: &[&str] = &[
    "index.contract",
    "mod.rs",
    "constants.rs",
    "types.rs",
    "sources.rs",
    "sources",
    "tests.rs",
    "README.md",
    "api",
    "components",
    "utils",
    "fixtures",
    "tests",
];
const PURE: &[&str] = &["/utils/", "/types.rs", "/constants.rs"];
const PURE_SHARED: &[&str] = &["src/shared/utils/", "src/shared/api/"];
const IMPURE: &[&str] = &["shared::infra", "crate::app::", "Store", "sources::"];

pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

pub fn run(root: &Path) -> ExitCode {
    let files = tracked(root);
    let mut found = Vec::new();
    for file in &files {
        let body = if file.ends_with(".contract") || file.ends_with(".rs") {
            fs::read_to_string(root.join(file)).unwrap_or_default()
        } else {
            String::new()
        };
        found.extend(check(file, &body));
    }
    for finding in &found {
        println!("{finding}");
    }
    if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        println!(
            "lint structure: {} findings (docs/structure.md)",
            found.len()
        );
        ExitCode::FAILURE
    }
}

pub fn check(file: &str, body: &str) -> Vec<String> {
    let mut out = Vec::new();
    out.extend(names(file));
    out.extend(placement(file));
    if file.ends_with(".contract") {
        out.extend(contract_imports(file, body));
    }
    if file.ends_with(".rs") && file.starts_with("src/") {
        out.extend(rust_imports(file, body));
    }
    out
}

fn is_code(file: &str) -> bool {
    file.ends_with(".contract") || file.ends_with(".rs")
}

fn snake(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn stem(name: &str) -> &str {
    [".test.contract", ".contract", ".rs"]
        .iter()
        .find_map(|s| name.strip_suffix(s))
        .unwrap_or(name)
}

pub fn names(file: &str) -> Vec<String> {
    if !file.starts_with("src/") || !is_code(file) || file.split('/').any(|p| p == "fixtures") {
        return vec![];
    }
    let parts: Vec<&str> = file.split('/').collect();
    let (name, dirs) = parts.split_last().unwrap_or((&"", &[]));
    let mut out: Vec<String> = dirs
        .iter()
        .filter(|d| !snake(d))
        .map(|d| format!("{file}: folder `{d}` is not snake_case"))
        .collect();
    if !snake(stem(name)) {
        out.push(format!("{file}: file name is not snake_case"));
    }
    out
}

pub fn placement(file: &str) -> Vec<String> {
    if let Some(dir) = OLD_DIRS.iter().find(|d| file.starts_with(*d)) {
        return vec![format!(
            "{file}: `{dir}` is gone; feature code lives under src/ (docs/structure.md)"
        )];
    }
    if !file.starts_with("src/") {
        let tooling = TOOLING.iter().any(|dir| file.starts_with(dir));
        return if is_code(file) && !ROOT_CODE.contains(&file) && !tooling {
            vec![format!("{file}: code outside src/")]
        } else {
            vec![]
        };
    }
    let parts: Vec<&str> = file.split('/').collect();
    if !SRC_TOP.contains(&parts[1]) {
        return vec![format!("{file}: src/ holds only {}", SRC_TOP.join(", "))];
    }
    if parts[1] == "features"
        && parts.len() > 3
        && !FEATURE_ROOT.contains(&parts[3])
        && !(parts.len() == 4 && parts[3].ends_with(".json"))
    {
        return vec![format!(
            "{file}: a feature root holds only {}",
            FEATURE_ROOT.join(", ")
        )];
    }
    if parts[1] == "features"
        && parts.len() > 4
        && parts[3] == "components"
        && !file.ends_with(".contract")
    {
        return vec![format!("{file}: components/ holds only .contract files")];
    }
    if parts[1] == "features"
        && parts.len() > 4
        && ["api", "utils"].contains(&parts[3])
        && file.ends_with(".contract")
    {
        return vec![format!(
            "{file}: {}/ holds Rust, views go in components/",
            parts[3]
        )];
    }
    vec![]
}

fn feature_of(file: &str) -> Option<&str> {
    file.strip_prefix("src/features/")
        .and_then(|r| r.split('/').next())
}

pub fn contract_imports(file: &str, body: &str) -> Vec<String> {
    let dir = Path::new(file).parent().unwrap_or(Path::new(""));
    let mine = feature_of(file);
    body.lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let path = line
                .strip_prefix("use ")?
                .split(" from \"")
                .nth(1)?
                .strip_suffix('"')?;
            if !path.starts_with('.') {
                return None;
            }
            let target: PathBuf = normalize(&dir.join(path));
            let target = target.to_string_lossy();
            let theirs = feature_of(&target)?;
            if file.starts_with("src/shared/") {
                return Some(format!(
                    "{file}:{}: shared code uses the feature `{theirs}`",
                    i + 1
                ));
            }
            let index = format!("src/features/{theirs}/index.contract");
            (mine != Some(theirs) && target != index).then(|| {
                format!(
                    "{file}:{}: use `{theirs}` through {index}, not {target}",
                    i + 1
                )
            })
        })
        .collect()
}

pub fn rust_imports(file: &str, body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mine = feature_of(file);
    let is_feature_mod = mine.is_some_and(|f| file == format!("src/features/{f}/mod.rs"));
    let pure = mine.is_some() && PURE.iter().any(|p| file.contains(p))
        || PURE_SHARED.iter().any(|p| file.starts_with(p));
    for (i, line) in body.lines().enumerate() {
        let at = i + 1;
        let code = line.trim_start();
        if is_feature_mod
            && (code.starts_with("pub mod ")
                || code.starts_with("pub(crate) mod ")
                || code.starts_with("pub(super) mod "))
        {
            out.push(format!(
                "{file}:{at}: a feature exports names with `pub use`, its modules stay private"
            ));
        }
        if file.starts_with("src/shared/") && line.contains("features::") {
            out.push(format!("{file}:{at}: shared code reaches into a feature"));
        }
        for (start, _) in line.match_indices("features::") {
            let ident = |text: &str| -> String {
                text.chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect()
            };
            let rest = &line[start + "features::".len()..];
            let theirs = ident(rest);
            let Some(after) = rest[theirs.len()..].strip_prefix("::") else {
                continue;
            };
            let next = ident(after);
            let deep = next.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && after[next.len()..].starts_with("::");
            if !theirs.is_empty() && Some(theirs.as_str()) != mine && deep {
                out.push(format!("{file}:{at}: use `{theirs}` through its mod.rs names, not `features::{theirs}::{next}::…`"));
            }
        }
        let fetchers =
            file.contains("/api/") || file.ends_with("/tests.rs") || file.contains("/tests/");
        if mine.is_some()
            && !fetchers
            && (line.contains("infra::http")
                || line.contains("Need::Api(")
                || line.contains("Method::"))
        {
            out.push(format!(
                "{file}:{at}: a feature builds push-be requests only in api/"
            ));
        }
        if pure {
            let word_at = |w: &str| {
                line.match_indices(w).any(|(i, _)| {
                    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
                    let before = line[..i].chars().last();
                    let after = line[i + w.len()..].chars().next();
                    !after.is_some_and(word)
                        && !(w.chars().next().is_some_and(char::is_uppercase)
                            && before.is_some_and(word))
                })
            };
            if let Some(word) = IMPURE.iter().find(|w| word_at(w)) {
                out.push(format!(
                    "{file}:{at}: pure code (utils, types, constants) must not use `{word}`"
                ));
            }
        }
    }
    out
}

fn tracked(root: &Path) -> Vec<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output();
    out.map(|o| {
        String::from_utf8_lossy(&o.stdout)
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_and_folder_names_are_snake_case_outside_fixtures() {
        assert!(names("src/features/bots/components/new_bot.contract").is_empty());
        assert!(names("src/screens/bots/new_bot.test.contract").is_empty());
        assert_eq!(
            names("src/features/bots/components/new-bot.contract").len(),
            1
        );
        assert_eq!(names("src/features/quickStart/mod.rs").len(), 1);
        assert!(names("src/features/a2ui/fixtures/v1.0/choice-single.json").is_empty());
        assert!(names("src/features/a2ui/fixtures/kebab-name.rs").is_empty());
    }

    #[test]
    fn code_lives_only_in_its_places() {
        assert!(placement("app.contract").is_empty());
        assert!(placement(".xtask/src/main.rs").is_empty());
        assert!(placement(".contract-comments/tests/contract_comments.rs").is_empty());
        assert!(placement("src/features/bots/api/fetchers.rs").is_empty());
        assert_eq!(placement("screens/bots/home.contract").len(), 1);
        assert_eq!(placement("data/src/lib.rs").len(), 1);
        assert_eq!(placement("domain/a2ui/fixtures/x.json").len(), 1);
        assert_eq!(placement("helpers/x.rs").len(), 1);
        assert_eq!(placement("src/domain/bots/mod.rs").len(), 1);
        assert_eq!(placement("src/features/bots/home.contract").len(), 1);
        assert!(placement("src/features/terms/documents.json").is_empty());
        assert_eq!(placement("src/features/bots/components/x.rs").len(), 1);
        assert_eq!(placement("src/features/bots/utils/x.contract").len(), 1);
    }

    #[test]
    fn a_feature_is_used_from_outside_only_through_its_index() {
        let screen = "use BotsHome from \"../../features/bots/index.contract\"\nuse Row from \"../../features/bots/components/row.contract\"\n";
        let found = contract_imports("src/screens/bots/stack.contract", screen);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains(":2:"));
        let inside =
            "use Row from \"./row.contract\"\nuse h1 from \"../../../theme/tokens.contract\"\n";
        assert!(contract_imports("src/features/bots/components/home.contract", inside).is_empty());
        let other = "use Surface from \"../../a2ui/components/surface.contract\"\n";
        assert_eq!(
            contract_imports("src/features/chat/components/bubbles.contract", other).len(),
            1
        );
        let shared = "use X from \"../../features/bots/index.contract\"\n";
        assert_eq!(
            contract_imports("src/shared/components/x.contract", shared).len(),
            1
        );
    }

    #[test]
    fn rust_features_export_names_and_keep_modules_private() {
        assert_eq!(
            rust_imports(
                "src/features/bots/mod.rs",
                "pub mod utils;\nmod api;\npub use utils::Bot;\n"
            )
            .len(),
            1
        );
        assert!(rust_imports(
            "src/features/chat/sources.rs",
            "use crate::features::bots::Bot;\n"
        )
        .is_empty());
        assert_eq!(
            rust_imports(
                "src/features/chat/sources.rs",
                "use crate::features::bots::utils::palette;\n"
            )
            .len(),
            1
        );
        assert!(rust_imports(
            "src/features/bots/sources.rs",
            "use crate::features::bots::utils::palette;\n"
        )
        .is_empty());
        assert_eq!(
            rust_imports(
                "src/shared/infra/http.rs",
                "use crate::features::bots::Bot;\n"
            )
            .len(),
            1
        );
    }

    #[test]
    fn requests_are_built_only_in_fetchers() {
        assert!(rust_imports(
            "src/features/files/api/fetchers.rs",
            "use crate::shared::infra::http::{Method, Options};\n"
        )
        .is_empty());
        assert_eq!(
            rust_imports(
                "src/features/files/sources.rs",
                "    api(Method::Get, path, None)\n"
            )
            .len(),
            1
        );
        assert!(rust_imports(
            "src/features/files/tests.rs",
            "    api(Method::Get, path, None)\n"
        )
        .is_empty());
    }

    #[test]
    fn pure_code_does_not_reach_infra() {
        assert_eq!(
            rust_imports(
                "src/features/bots/utils/palette.rs",
                "use crate::shared::infra::secret::read;\n"
            )
            .len(),
            1
        );
        assert_eq!(
            rust_imports("src/shared/utils/time.rs", "fn f(s: &Store) {}\n").len(),
            1
        );
        assert!(rust_imports(
            "src/features/billing/utils/plans.rs",
            "fn f(s: &StoreItem) {}\n"
        )
        .is_empty());
        assert!(rust_imports(
            "src/features/bots/sources.rs",
            "use crate::shared::infra::secret::read;\n"
        )
        .is_empty());
    }
}
