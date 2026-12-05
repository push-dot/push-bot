use std::fs;
use std::path::Path;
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

struct Paths {
    imported: Vec<(Vec<String>, String, usize)>,
    used: Vec<(Vec<String>, usize)>,
}

impl Paths {
    fn of_use(&mut self, prefix: &[String], tree: &syn::UseTree, line: usize) {
        let with = |name: String| prefix.iter().cloned().chain([name]).collect::<Vec<_>>();
        match tree {
            syn::UseTree::Path(p) => self.of_use(&with(p.ident.to_string()), &p.tree, line),
            syn::UseTree::Name(n) => {
                self.imported
                    .push((with(n.ident.to_string()), n.ident.to_string(), line))
            }
            syn::UseTree::Rename(r) => {
                self.imported
                    .push((with(r.ident.to_string()), r.rename.to_string(), line))
            }
            syn::UseTree::Glob(_) => self.imported.push((with("*".into()), String::new(), line)),
            syn::UseTree::Group(g) => g.items.iter().for_each(|t| self.of_use(prefix, t, line)),
        }
    }
}

impl<'a> syn::visit::Visit<'a> for Paths {
    fn visit_item_use(&mut self, item: &'a syn::ItemUse) {
        self.of_use(&[], &item.tree, item.use_token.span.start().line);
    }

    fn visit_path(&mut self, path: &'a syn::Path) {
        let segs = path.segments.iter().map(|s| s.ident.to_string()).collect();
        let line = path
            .segments
            .first()
            .map_or(0, |s| s.ident.span().start().line);
        self.used.push((segs, line));
        syn::visit::visit_path(self, path);
    }
}

fn resolved(paths: &Paths) -> Vec<(Vec<String>, usize, bool)> {
    let named = |first: &str| {
        paths
            .imported
            .iter()
            .find(|(_, local, _)| local == first)
            .map(|(full, _, _)| full.clone())
    };
    let used = paths.used.iter().map(|(segs, line)| {
        let full = match segs.first().and_then(|f| named(f)) {
            Some(mut full) => {
                full.extend(segs.iter().skip(1).cloned());
                full
            }
            None => segs.clone(),
        };
        (full, *line, false)
    });
    paths
        .imported
        .iter()
        .map(|(full, _, line)| (full.clone(), *line, true))
        .chain(used)
        .collect()
}

fn has(segs: &[String], pair: [&str; 2]) -> bool {
    segs.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1])
}

pub fn rust_imports(file: &str, body: &str) -> Vec<String> {
    let parsed = match syn::parse_file(body) {
        Ok(parsed) => parsed,
        Err(error) => {
            return vec![format!(
                "{file}: does not parse as Rust, so its imports cannot be judged: {error}"
            )]
        }
    };
    let mine = feature_of(file);
    let pure = mine.is_some() && PURE.iter().any(|p| file.contains(p))
        || PURE_SHARED.iter().any(|p| file.starts_with(p));
    let api = file.contains("/api/") || file.ends_with("/tests.rs") || file.contains("/tests/");
    let mut out = Vec::new();
    if mine.is_some_and(|f| file == format!("src/features/{f}/mod.rs")) {
        for item in &parsed.items {
            if let syn::Item::Mod(m) = item {
                if !matches!(m.vis, syn::Visibility::Inherited) {
                    out.push(format!(
                        "{file}:{}: a feature exports names with `pub use`, its modules stay private",
                        m.ident.span().start().line
                    ));
                }
            }
        }
    }
    let mut paths = Paths {
        imported: vec![],
        used: vec![],
    };
    syn::visit::Visit::visit_file(&mut paths, &parsed);
    for (segs, at, imported) in resolved(&paths) {
        let text = segs.join("::");
        if let Some(f) = segs.iter().position(|s| s == "features") {
            let theirs = segs.get(f + 1).map_or("", String::as_str);
            if file.starts_with("src/shared/") {
                out.push(format!(
                    "{file}:{at}: shared code reaches into the feature `{theirs}`"
                ));
            }
            let deep =
                segs.len() > f + 3 && segs[f + 2].starts_with(|c: char| c.is_ascii_lowercase());
            if deep && Some(theirs) != mine {
                out.push(format!(
                    "{file}:{at}: use `{theirs}` through its mod.rs names, not `{text}`"
                ));
            }
        }
        if mine.is_some()
            && !api
            && (has(&segs, ["infra", "http"])
                || has(&segs, ["Need", "Api"])
                || segs.first().is_some_and(|s| s == "Method"))
        {
            out.push(format!(
                "{file}:{at}: a feature builds push-be requests only in api/ (`{text}`)"
            ));
        }
        let modules = if imported {
            &segs[..]
        } else {
            &segs[..segs.len().saturating_sub(1)]
        };
        let module = |name: &str| modules.iter().any(|s| s == name);
        let impure = module("infra")
            || module("sources")
            || segs.iter().any(|s| s == "Store")
            || segs.starts_with(&["crate".to_string(), "app".to_string()]);
        if pure && impure {
            out.push(format!(
                "{file}:{at}: pure code (utils, types, constants) must not use `{text}`"
            ));
        }
    }
    out.sort();
    out.dedup();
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
    fn a_feature_exports_names_and_keeps_its_modules_private() {
        assert_eq!(
            rust_imports(
                "src/features/bots/mod.rs",
                "pub mod utils;\nmod api;\npub use api::*;\n"
            )
            .len(),
            1
        );
        assert_eq!(
            rust_imports(
                "src/features/bots/mod.rs",
                "pub(in crate::features) mod utils;\n"
            )
            .len(),
            1
        );
        assert_eq!(
            rust_imports("src/features/bots/mod.rs", "pub(crate) mod utils;\n").len(),
            1
        );
        assert!(rust_imports(
            "src/features/bots/mod.rs",
            "mod utils;\npub use utils::*;\n"
        )
        .is_empty());
    }

    #[test]
    fn another_feature_is_reached_only_through_its_mod_names() {
        let chat = "src/features/chat/sources/mod.rs";
        assert!(
            rust_imports(chat, "use crate::features::bots::{palette_of, Bot as B};\n").is_empty()
        );
        for bad in [
            "use crate::features::bots::utils::palette_of;\n",
            "use crate::features::bots::{\n    // why\n    utils::palette_of,\n};\n",
            "pub(crate) use crate::features::bots::{utils::palette_of};\n",
            "use crate::features::bots::utils::*;\n",
            "use crate::features::canvas::assets::Asset;\n",
            "use crate::features::bots as b;\nfn f() { b::utils::palette_of(); }\n",
            "fn f() { crate::features::bots::utils::palette_of(); }\n",
        ] {
            assert_eq!(rust_imports(chat, bad).len(), 1, "{bad}");
        }
        assert!(rust_imports(
            "src/features/bots/sources/mod.rs",
            "use crate::features::bots::utils::palette_of;\n"
        )
        .is_empty());
    }

    #[test]
    fn shared_code_never_reaches_a_feature() {
        assert_eq!(
            rust_imports(
                "src/shared/infra/http.rs",
                "use crate::features::bots::Bot;\n"
            )
            .len(),
            1
        );
        assert!(!rust_imports(
            "src/shared/infra/http.rs",
            "use crate::features as f;\nfn g(_: f::bots::Bot) {}\n"
        )
        .is_empty());
    }

    #[test]
    fn requests_are_built_only_under_api() {
        let sources = "src/features/bots/sources/mod.rs";
        for bad in [
            "use crate::shared::infra::http::{Method, Options};\n",
            "use crate::shared::infra::{http::{Method, Options}, secret::kept};\n",
            "use crate::shared::infra::http as h;\nfn f() { h::Method::Get; }\n",
            "fn f() { Need::Api(Method::Get, p, o) }\n",
        ] {
            assert!(!rust_imports(sources, bad).is_empty(), "{bad}");
        }
        assert!(rust_imports(
            "src/features/bots/api/fetchers.rs",
            "use crate::shared::infra::http::{Method, Options};\n"
        )
        .is_empty());
        assert!(rust_imports(
            "src/features/bots/tests/sources.rs",
            "fn f() { Method::Get; }\n"
        )
        .is_empty());
    }

    #[test]
    fn pure_code_does_not_reach_infra_the_runtime_or_a_store() {
        let utils = "src/features/bots/utils/palette.rs";
        for bad in [
            "use crate::shared::infra::secret::read;\n",
            "use crate::shared::{\n    // why\n    infra::secret::read,\n    utils::text,\n};\n",
            "use crate::shared::infra::*;\n",
            "use crate::shared::infra as io;\n",
            "use crate::shared as s;\nfn f() { s::infra::secret::read(); }\n",
            "use crate::app::flow::Next;\n",
            "fn f(s: &exact_runner::Store) {}\n",
            "use crate::shared::infra;\n",
            "use super::super::sources::Feed;\n",
        ] {
            assert!(!rust_imports(utils, bad).is_empty(), "{bad}");
        }
        assert!(rust_imports(
            utils,
            "use crate::shared::utils::text::keep;\nfn f(_: StoreItem, _: OtherAppStore) {}\n"
        )
        .is_empty());
        assert!(
            rust_imports(utils, "fn f(sources: &[u8]) -> usize { sources.len() }\n").is_empty()
        );
        assert!(rust_imports(
            "src/shared/utils/time.rs",
            "use crate::shared::utils::number::js_number;\n"
        )
        .is_empty());
    }

    #[test]
    fn a_file_that_does_not_parse_is_reported() {
        assert_eq!(
            rust_imports("src/features/bots/utils/x.rs", "fn (").len(),
            1
        );
    }
}
