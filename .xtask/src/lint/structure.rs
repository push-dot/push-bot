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
const API_FILES: &[&str] = &["fetchers.rs", "schemas.rs", "mod.rs"];
const API_PENDING: &[&str] = &[
    "src/features/auth/api/refresher.rs",
    "src/features/auth/api/refresher_tests.rs",
    "src/features/chat/api/stream.rs",
    "src/features/materials/api/once.rs",
    "src/features/materials/api/reads.rs",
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
    found.extend(api_files(&files));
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
    api_placement(file)
}

fn api_placement(file: &str) -> Vec<String> {
    let Some(rest) = file
        .strip_prefix("src/features/")
        .and_then(|r| r.split_once("/api/"))
        .map(|(_, rest)| rest)
    else {
        return vec![];
    };
    if rest.contains('/') {
        return vec![format!("{file}: api/ has no subfolders")];
    }
    if API_FILES.contains(&rest) || API_PENDING.contains(&file) {
        return vec![];
    }
    vec![format!("{file}: api/ holds only {}", API_FILES.join(", "))]
}

pub fn api_files(files: &[String]) -> Vec<String> {
    let mut features: Vec<&str> = files
        .iter()
        .filter(|f| f.contains("/api/"))
        .filter_map(|f| feature_of(f))
        .collect();
    features.sort_unstable();
    features.dedup();
    let mut out = Vec::new();
    for feature in features {
        for name in API_FILES {
            let path = format!("src/features/{feature}/api/{name}");
            if !files.contains(&path) {
                out.push(format!("{path}: every feature api/ has {name}"));
            }
        }
    }
    out
}

fn feature_of(file: &str) -> Option<&str> {
    file.strip_prefix("src/features/")
        .and_then(|r| r.split('/').next())
}

fn module_of(file: &str) -> Vec<String> {
    let rel = file.strip_prefix("src/").unwrap_or(file);
    let rel = rel.strip_suffix(".rs").unwrap_or(rel);
    let mut out = vec!["crate".to_string()];
    out.extend(
        rel.split('/')
            .filter(|p| !["lib", "mod"].contains(p))
            .map(str::to_string),
    );
    out
}

fn unraw(ident: &proc_macro2::Ident) -> String {
    use syn::ext::IdentExt;
    ident.unraw().to_string()
}

#[derive(Default)]
struct Names {
    alias: Vec<(String, Vec<String>)>,
    globs: Vec<Vec<String>>,
    imported: Vec<(Vec<String>, usize)>,
}

impl Names {
    fn of_use(&mut self, prefix: &[String], tree: &syn::UseTree, line: usize) {
        let with = |name: String| prefix.iter().cloned().chain([name]).collect::<Vec<_>>();
        match tree {
            syn::UseTree::Path(p) => self.of_use(&with(unraw(&p.ident)), &p.tree, line),
            syn::UseTree::Name(n) if n.ident == "self" => {
                if let Some(last) = prefix.last() {
                    self.alias.push((last.clone(), prefix.to_vec()));
                }
                self.imported.push((prefix.to_vec(), line));
            }
            syn::UseTree::Name(n) => {
                let full = with(unraw(&n.ident));
                self.alias.push((unraw(&n.ident), full.clone()));
                self.imported.push((full, line));
            }
            syn::UseTree::Rename(r) => {
                let full = if r.ident == "self" {
                    prefix.to_vec()
                } else {
                    with(unraw(&r.ident))
                };
                self.alias.push((unraw(&r.rename), full.clone()));
                self.imported.push((full, line));
            }
            syn::UseTree::Glob(_) => {
                self.globs.push(prefix.to_vec());
                self.imported.push((with("*".into()), line));
            }
            syn::UseTree::Group(g) => g.items.iter().for_each(|t| self.of_use(prefix, t, line)),
        }
    }
}

impl<'a> syn::visit::Visit<'a> for Names {
    fn visit_item_use(&mut self, item: &'a syn::ItemUse) {
        self.of_use(&[], &item.tree, item.use_token.span.start().line);
    }

    fn visit_item_type(&mut self, item: &'a syn::ItemType) {
        if let syn::Type::Path(t) = &*item.ty {
            let path = t.path.segments.iter().map(|s| unraw(&s.ident)).collect();
            self.alias.push((unraw(&item.ident), path));
        }
        syn::visit::visit_item_type(self, item);
    }

    fn visit_item_extern_crate(&mut self, item: &'a syn::ItemExternCrate) {
        let name = item.rename.as_ref().map_or(&item.ident, |(_, r)| r);
        let target = if item.ident == "self" {
            "crate".to_string()
        } else {
            unraw(&item.ident)
        };
        self.alias.push((unraw(name), vec![target]));
    }
}

fn token_paths(stream: proc_macro2::TokenStream, out: &mut Vec<(Vec<String>, usize)>) {
    use proc_macro2::{Spacing, TokenTree};
    let mut current: Vec<String> = vec![];
    let mut line = 0;
    let mut colons = 0;
    let flush = |current: &mut Vec<String>, line: usize, out: &mut Vec<(Vec<String>, usize)>| {
        if !current.is_empty() {
            out.push((std::mem::take(current), line));
        }
    };
    for token in stream {
        match token {
            TokenTree::Ident(ident) => {
                if colons != 2 {
                    flush(&mut current, line, out);
                    line = ident.span().start().line;
                }
                current.push(unraw(&ident));
                colons = 0;
            }
            TokenTree::Punct(p)
                if p.as_char() == ':'
                    && (colons == 0 && p.spacing() == Spacing::Joint || colons == 1) =>
            {
                colons += 1;
            }
            TokenTree::Group(g) => {
                flush(&mut current, line, out);
                colons = 0;
                token_paths(g.stream(), out);
            }
            _ => {
                flush(&mut current, line, out);
                colons = 0;
            }
        }
    }
    flush(&mut current, line, out);
}

const OUTSIDE: &[&str] = &[
    "std",
    "core",
    "alloc",
    "exact_runner",
    "serde_json",
    "url",
    "unicode_normalization",
    "indexmap",
];

fn resolve(path: &[String], module: &[String], names: &Names) -> Vec<Vec<String>> {
    let mut path = path.to_vec();
    for _ in 0..32 {
        let Some(first) = path.first().cloned() else {
            return vec![];
        };
        if first == "crate" || first == "$crate" {
            return vec![path];
        }
        if first == "self" {
            path = module
                .iter()
                .cloned()
                .chain(path[1..].iter().cloned())
                .collect();
            continue;
        }
        if first == "super" {
            let ups = path.iter().take_while(|s| *s == "super").count();
            let base = &module[..module.len().saturating_sub(ups).max(1)];
            path = base
                .iter()
                .cloned()
                .chain(path[ups..].iter().cloned())
                .collect();
            continue;
        }
        if let Some((_, to)) = names.alias.iter().rev().find(|(name, to)| {
            *name == first && to.first() != Some(&first) || *name == first && to.len() > 1
        }) {
            path = to
                .iter()
                .cloned()
                .chain(path[1..].iter().cloned())
                .collect();
            continue;
        }
        if OUTSIDE.contains(&first.as_str()) {
            return vec![path];
        }
        let mut out = vec![path.clone()];
        for glob in &names.globs {
            out.extend(resolve(
                &glob
                    .iter()
                    .cloned()
                    .chain(path.iter().cloned())
                    .collect::<Vec<_>>(),
                module,
                &Names {
                    globs: vec![],
                    ..names.clone_aliases()
                },
            ));
        }
        return out;
    }
    vec![path]
}

impl Names {
    fn clone_aliases(&self) -> Names {
        Names {
            alias: self.alias.clone(),
            globs: vec![],
            imported: vec![],
        }
    }
}

fn has(segs: &[String], pair: [&str; 2]) -> bool {
    segs.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1])
}

fn module_in(segs: &[String], name: &str) -> bool {
    segs.iter()
        .take(segs.len().saturating_sub(1))
        .any(|s| s == name)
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
                    out.push(format!("{file}:{}: a feature exports names with `pub use`, its modules stay private", m.ident.span().start().line));
                }
            }
        }
    }
    let mut names = Names::default();
    syn::visit::Visit::visit_file(&mut names, &parsed);
    let module = module_of(file);
    let mut raw = names.imported.clone();
    if let Ok(stream) = body.parse::<proc_macro2::TokenStream>() {
        token_paths(stream, &mut raw);
    }
    for (path, at) in raw {
        let text = path.join("::");
        let candidates = resolve(&path, &module, &names);
        let any = |rule: &dyn Fn(&[String]) -> bool| candidates.iter().any(|c| rule(c));
        let into_feature = |c: &[String]| c.len() > 2 && c[0] == "crate" && c[1] == "features";
        if file.starts_with("src/shared/") && any(&|c| into_feature(c)) {
            out.push(format!(
                "{file}:{at}: shared code reaches into a feature (`{text}`)"
            ));
        }
        let deep = |c: &[String]| {
            into_feature(c)
                && Some(c[2].as_str()) != mine
                && c.len() > 4
                && c[3].starts_with(|ch: char| ch.is_ascii_lowercase())
        };
        if any(&deep) {
            out.push(format!(
                "{file}:{at}: use another feature through its mod.rs names, not `{text}`"
            ));
        }
        let request = |c: &[String]| {
            has(c, ["infra", "http"])
                || has(c, ["Need", "Api"])
                || has(c, ["Need", "*"])
                || c.first().is_some_and(|f| f == "Method") && c.len() > 1
        };
        if mine.is_some() && !api && any(&request) {
            out.push(format!(
                "{file}:{at}: a feature builds push-be requests only in api/ (`{text}`)"
            ));
        }
        let impure = |c: &[String]| {
            has(c, ["shared", "infra"]) && c.first().is_some_and(|f| f == "crate")
                || c.starts_with(&["crate".to_string(), "app".to_string()]) && c.len() > 2
                || module_in(c, "sources") && c.first().is_some_and(|f| f == "crate")
                || c.iter().any(|s| s == "Store")
        };
        if pure && any(&impure) {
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
    fn api_holds_only_its_three_files() {
        assert!(placement("src/features/bots/api/schemas.rs").is_empty());
        assert!(placement("src/features/chat/api/stream.rs").is_empty());
        assert_eq!(placement("src/features/bots/api/stream.rs").len(), 1);
        assert_eq!(
            placement("src/features/auth/api/refresher/tests.rs").len(),
            1
        );
        assert!(placement("src/features/auth/api/refresher_tests.rs").is_empty());
    }

    #[test]
    fn every_feature_api_has_its_three_files() {
        let has = |names: &[&str]| -> Vec<String> {
            names
                .iter()
                .map(|n| format!("src/features/bots/api/{n}"))
                .collect()
        };
        assert!(api_files(&has(&["fetchers.rs", "schemas.rs", "mod.rs"])).is_empty());
        assert_eq!(api_files(&has(&["fetchers.rs", "mod.rs"])).len(), 1);
        assert!(api_files(&["src/features/a2ui/mod.rs".to_string()]).is_empty());
    }

    const CHAT: &str = "src/features/chat/sources/mod.rs";
    const SOURCES: &str = "src/features/bots/sources/mod.rs";
    const UTILS: &str = "src/features/bots/utils/bot.rs";
    const SHARED: &str = "src/shared/utils/constants.rs";
    const MOD: &str = "src/features/bots/mod.rs";

    const CAUGHT: &[(&str, &str)] = &[
        (MOD, "pub mod utils;"),
        (MOD, "pub(crate) mod utils;"),
        (MOD, "pub(in crate::features) mod utils;"),
        (MOD, "pub(super) mod utils;"),
        (CHAT, "use crate::features::bots::utils::palette_of;"),
        (
            CHAT,
            "use crate::features::bots::{\n    // why\n    utils::palette_of,\n};",
        ),
        (
            CHAT,
            "pub(crate) use crate::features::bots::{utils::palette_of};",
        ),
        (CHAT, "use crate::features::bots::utils::*;"),
        (CHAT, "use crate::features::canvas::assets::Asset;"),
        (
            CHAT,
            "use crate::features::bots as b;\nfn f() { b::utils::palette_of(); }",
        ),
        (
            CHAT,
            "use crate::features::bots as b;\nuse b::utils as u;\nfn f() { u::palette_of(); }",
        ),
        (
            CHAT,
            "use crate::features::bots::{self};\nfn f() { bots::utils::palette_of(); }",
        ),
        (
            CHAT,
            "use crate::features::*;\nfn f() { bots::utils::palette_of(); }",
        ),
        (CHAT, "use super::super::bots::utils::palette_of;"),
        (
            CHAT,
            "fn f() { crate::features::bots::utils::palette_of(); }",
        ),
        (
            CHAT,
            "fn f() { let _ = vec![crate::features::bots::utils::palette_of()]; }",
        ),
        (
            CHAT,
            "#[derive(crate::features::bots::utils::D)]\nstruct S;",
        ),
        (
            CHAT,
            "macro_rules! m { () => { crate::features::bots::utils::palette_of() }; }",
        ),
        (CHAT, "use crate::r#features::bots::utils::palette_of;"),
        (
            CHAT,
            "extern crate self as me;\nfn f() { me::features::bots::utils::palette_of(); }",
        ),
        (
            CHAT,
            "fn f() { use crate::features::bots::utils::palette_of; }",
        ),
        (
            CHAT,
            "mod inner { use crate::features::bots::utils::palette_of; }",
        ),
        (CHAT, "fn f(_: crate::features::bots::utils::Palette) {}"),
        (
            CHAT,
            "fn f() { <crate::features::bots::utils::P as T>::g(); }",
        ),
        (SHARED, "use crate::features::bots::Bot;"),
        (
            SHARED,
            "use crate::features as f;\nfn g(_: f::bots::Bot) {}",
        ),
        (
            SHARED,
            "fn f() { println!(\"{:?}\", crate::features::bots::Bot::default()); }",
        ),
        (SHARED, "use crate::r#features::bots::Bot;"),
        (
            SOURCES,
            "use crate::shared::infra::http::{Method, Options};",
        ),
        (
            SOURCES,
            "use crate::shared::infra::{http::{Method, Options}, secret::kept};",
        ),
        (
            SOURCES,
            "use crate::shared::infra::http as h;\nfn f() { h::Method::Get; }",
        ),
        (SOURCES, "fn f() { Need::Api(Method::Get, p, o) }"),
        (
            SOURCES,
            "fn f() { let _ = vec![Need::Api(Method::Get, p, o)]; }",
        ),
        (
            SOURCES,
            "fn f() { let _ = Steps::new(vec![Fetch::new(Method::Get, \"a\")], g); }",
        ),
        (
            SOURCES,
            "fn f(n: &Next) -> bool { matches!(n, Next::Need(Need::Api(..))) }",
        ),
        (
            SOURCES,
            "use crate::shared::infra::*;\nfn f() { http::Options::default(); }",
        ),
        (
            SOURCES,
            "use crate::app::flow::Need::*;\nfn f() { Api(m, p, o); }",
        ),
        (
            SOURCES,
            "use crate::app::flow::Need;\ntype N = Need;\nfn f() { N::Api(m, p, o); }",
        ),
        (UTILS, "use crate::shared::infra::secret::read;"),
        (
            UTILS,
            "use crate::shared::{\n    // why\n    infra::secret::read,\n    utils::text,\n};",
        ),
        (UTILS, "use crate::shared::infra::*;"),
        (UTILS, "use crate::shared::infra as io;"),
        (UTILS, "use crate::shared::infra;"),
        (
            UTILS,
            "use crate::shared as s;\nfn f() { s::infra::secret::read(); }",
        ),
        (UTILS, "use crate::shared::r#infra::secret::read;"),
        (
            UTILS,
            "fn f() { println!(\"{:?}\", crate::shared::infra::secret::read()); }",
        ),
        (UTILS, "use crate::app::flow::Next;"),
        (UTILS, "extern crate self as me;\nuse me::app::flow::Next;"),
        (UTILS, "use super::super::super::super::app::flow::Next;"),
        (UTILS, "use super::super::sources::Feed;"),
        (UTILS, "fn f(s: &exact_runner::Store) {}"),
        (UTILS, "fn f(s: &exact_runner::r#Store) {}"),
        (
            UTILS,
            "fn f() { let _ = vec![exact_runner::Store::new()]; }",
        ),
    ];

    const ALLOWED: &[(&str, &str)] = &[
        (MOD, "mod utils;\npub use utils::*;"),
        (CHAT, "use crate::features::bots::{palette_of, Bot as B};"),
        (CHAT, "fn f() { crate::features::bots::palette_of(); }"),
        (
            "src/features/bots/sources/mod.rs",
            "use crate::features::bots::utils::palette_of;",
        ),
        (
            SHARED,
            "fn f(features: Vec<u8>) -> usize { features.len() }",
        ),
        (SHARED, "const S: &str = \"crate::features::bots::Bot\";"),
        (
            "src/features/bots/api/fetchers.rs",
            "use crate::shared::infra::http::{Method, Options};",
        ),
        (
            "src/features/bots/tests/sources.rs",
            "fn f() { Method::Get; }",
        ),
        (
            SOURCES,
            "fn f(got: Got) { match got { Got::Api(Ok(r)) => (), _ => () } }",
        ),
        (
            UTILS,
            "use crate::shared::utils::text::keep;\nfn f(_: StoreItem, _: OtherAppStore) {}",
        ),
        (UTILS, "fn f(sources: &[u8]) -> usize { sources.len() }"),
        (UTILS, "use crate::features::bots::constants::BOT_SUFFIX;"),
        (
            "src/shared/utils/time.rs",
            "use crate::shared::utils::number::js_number;",
        ),
    ];

    #[test]
    fn every_probe_breaking_a_rule_is_caught() {
        let missed: Vec<_> = CAUGHT
            .iter()
            .filter(|(file, src)| rust_imports(file, src).is_empty())
            .collect();
        assert!(
            missed.is_empty(),
            "missed {} of {}: {missed:#?}",
            missed.len(),
            CAUGHT.len()
        );
    }

    #[test]
    fn code_that_only_looks_like_a_break_is_left_alone() {
        let flagged: Vec<_> = ALLOWED
            .iter()
            .map(|(file, src)| (file, src, rust_imports(file, src)))
            .filter(|(_, _, found)| !found.is_empty())
            .collect();
        assert!(flagged.is_empty(), "{flagged:#?}");
    }

    #[test]
    fn a_file_that_does_not_parse_is_reported() {
        assert_eq!(rust_imports(UTILS, "fn (").len(), 1);
    }
}
