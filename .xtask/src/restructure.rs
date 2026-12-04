use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

const TEXT_FILES: &[&str] = &[
    "package.json",
    "README.md",
    "AGENTS.md",
    "biome.json",
    "app.json",
];
const PATH_MACROS: &[&str] = &["include!(", "include_str!(", "include_bytes!(", "#[path"];
const TEXT_DIRS: &[&str] = &[".github", ".xtask/src"];

pub fn run(root: &Path, plan: &str) -> ExitCode {
    match apply(root, plan) {
        Ok(moved) => {
            println!("restructure: moved {moved} files");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("restructure: {message}");
            ExitCode::FAILURE
        }
    }
}

pub fn apply(root: &Path, plan: &str) -> Result<usize, String> {
    let text = fs::read_to_string(root.join(plan)).map_err(|e| format!("{plan}: {e}"))?;
    let (moves, modules) = parse(&text)?;
    let files = expand(root, &moves)?;
    let renames = shape_renames(root, &files);
    for (old, new) in &files {
        if let Some(parent) = root.join(new).parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        git(root, &["mv", old, new])?;
    }
    let named: Pairs = files.iter().chain(moves.iter()).cloned().collect();
    let back: BTreeMap<&str, &str> = files
        .iter()
        .map(|(o, n)| (n.as_str(), o.as_str()))
        .collect();
    for file in tracked(root)? {
        let was = back
            .get(file.as_str())
            .copied()
            .unwrap_or(&file)
            .to_string();
        let path = root.join(&file);
        let Ok(body) = fs::read_to_string(&path) else {
            continue;
        };
        let mut next = body.clone();
        if file.ends_with(".contract") {
            next = relink(&next, &was, &file, &files);
        }
        let in_crate = file.starts_with("src/");
        if file.ends_with(".rs") && in_crate {
            next = next
                .split_inclusive('\n')
                .map(|line| {
                    if PATH_MACROS.iter().any(|m| line.contains(m)) {
                        relink_bare(line, &was, &file, &files)
                    } else {
                        line.to_string()
                    }
                })
                .collect();
        }
        if file.ends_with(".rs") && in_crate {
            next = rename_words(&next, &renames);
            next = rename_words(&next, &modules);
        }
        if is_text(&file) || (file.ends_with("README.md") && !file.starts_with("docs/")) {
            next = repath(&next, &named);
        }
        if next != body {
            fs::write(&path, next).map_err(|e| e.to_string())?;
        }
    }
    index_features(root)?;
    apply_edits(root, &edits(&text)?)?;
    Ok(files.len())
}

type Pairs = Vec<(String, String)>;

pub struct Edit {
    pub file: String,
    pub old: String,
    pub new: String,
}

pub fn edits(text: &str) -> Result<Vec<Edit>, String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("edit\t"))
        .map(|l| {
            let parts: Vec<&str> = l.split('\t').collect();
            match parts.as_slice() {
                [file, old, new] => Ok(Edit {
                    file: file.to_string(),
                    old: old.replace("\\n", "\n"),
                    new: new.replace("\\n", "\n"),
                }),
                _ => Err(format!("edit needs file, old, new split by tabs: {l}")),
            }
        })
        .collect()
}

fn apply_edits(root: &Path, edits: &[Edit]) -> Result<(), String> {
    for edit in edits {
        let path = root.join(&edit.file);
        let body = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", edit.file))?;
        if !body.contains(&edit.old) {
            return Err(format!("{}: no `{}`", edit.file, edit.old));
        }
        fs::write(&path, body.replacen(&edit.old, &edit.new, 1)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn parse(text: &str) -> Result<(Pairs, Pairs), String> {
    let mut moves = Vec::new();
    let mut modules = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with("edit\t") && !l.starts_with('#'))
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["mod", old, new] => modules.push((old.to_string(), new.to_string())),
            [old, new] => moves.push((
                old.trim_end_matches('/').to_string(),
                new.trim_end_matches('/').to_string(),
            )),
            _ => return Err(format!("not `old new` or `mod old new`: {line}")),
        }
    }
    Ok((moves, modules))
}

fn expand(root: &Path, moves: &Pairs) -> Result<Pairs, String> {
    let all = tracked(root)?;
    let mut files = Vec::new();
    for (old, new) in moves {
        let under: Vec<&String> = all
            .iter()
            .filter(|f| *f == old || f.starts_with(&format!("{old}/")))
            .collect();
        if under.is_empty() {
            return Err(format!("{old}: no tracked file"));
        }
        for file in under {
            if files.iter().any(|(claimed, _)| claimed == file) {
                continue;
            }
            let target = format!("{new}{}", &file[old.len()..]);
            files.push((file.clone(), snake_file(&target)));
        }
    }
    files.retain(|(o, n)| o != n);
    Ok(files)
}

pub fn snake_file(path: &str) -> String {
    let code = path.ends_with(".contract") || path.ends_with(".rs");
    let in_fixtures = path.split('/').any(|p| p == "fixtures");
    if !code || in_fixtures {
        return path.to_string();
    }
    match path.rsplit_once('/') {
        Some((dir, name)) => format!("{dir}/{}", name.replace('-', "_")),
        None => path.replace('-', "_"),
    }
}

fn camel(stem: &str) -> String {
    stem.split(['-', '_', '.'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".contract").unwrap_or(name)
}

fn shape_renames(root: &Path, files: &Pairs) -> Pairs {
    let mut out = Vec::new();
    for (old, new) in files.iter().filter(|(o, _)| o.ends_with(".contract")) {
        let (from, to) = (camel(stem(old)), camel(stem(new)));
        if from == to {
            continue;
        }
        let body = fs::read_to_string(root.join(old)).unwrap_or_default();
        for line in body.lines() {
            if let Some(name) = line.strip_prefix("shape ").map(str::trim) {
                out.push((format!("{name}{from}"), format!("{name}{to}")));
            }
        }
    }
    out
}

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

pub fn relative(from_dir: &Path, to: &Path) -> String {
    let a: Vec<_> = from_dir.components().collect();
    let b: Vec<_> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".into(); a.len() - common];
    parts.extend(
        b[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    let joined = parts.join("/");
    if joined.starts_with("..") {
        joined
    } else {
        format!("./{joined}")
    }
}

pub fn relink(body: &str, was: &str, now: &str, files: &Pairs) -> String {
    relink_with(body, was, now, files, rewrite_literal)
}

pub fn relink_bare(body: &str, was: &str, now: &str, files: &Pairs) -> String {
    relink_with(body, was, now, files, rewrite_bare)
}

type Rewrite = fn(&str, &Path, &Path, &Pairs) -> String;

fn relink_with(body: &str, was: &str, now: &str, files: &Pairs, rewrite: Rewrite) -> String {
    let old_dir = Path::new(was).parent().unwrap_or(Path::new(""));
    let new_dir = Path::new(now).parent().unwrap_or(Path::new(""));
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find('"') {
        out.push_str(&rest[..=start]);
        rest = &rest[start + 1..];
        let Some(end) = rest.find('"') else { break };
        let literal = &rest[..end];
        out.push_str(&rewrite(literal, old_dir, new_dir, files));
        out.push('"');
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn rewrite_literal(literal: &str, old_dir: &Path, new_dir: &Path, files: &Pairs) -> String {
    if !(literal.starts_with("./") || literal.starts_with("../")) {
        return literal.to_string();
    }
    rewrite_relative(literal, old_dir, new_dir, files)
}

pub fn rewrite_bare(literal: &str, old_dir: &Path, new_dir: &Path, files: &Pairs) -> String {
    let path_like = literal.contains('/') || literal.contains('.');
    if !path_like || literal.starts_with('/') || literal.starts_with('.') || literal.contains(' ') {
        return rewrite_literal(literal, old_dir, new_dir, files);
    }
    let next = rewrite_relative(&format!("./{literal}"), old_dir, new_dir, files);
    next.strip_prefix("./").map(str::to_string).unwrap_or(next)
}

fn rewrite_relative(literal: &str, old_dir: &Path, new_dir: &Path, files: &Pairs) -> String {
    let target = normalize(&old_dir.join(literal));
    let key = target.to_string_lossy();
    let moved = files
        .iter()
        .find(|(o, _)| *o == key)
        .map(|(_, n)| PathBuf::from(n))
        .or_else(|| {
            files.iter().find_map(|(o, n)| {
                let prefix = format!("{key}/");
                o.strip_prefix(&prefix)
                    .and_then(|tail| n.strip_suffix(tail))
                    .map(|d| PathBuf::from(d.trim_end_matches('/')))
            })
        })
        .unwrap_or_else(|| target.clone());
    if old_dir == new_dir && moved == target {
        return literal.to_string();
    }
    let next = relative(new_dir, &moved);
    let trailing = if literal.ends_with('/') { "/" } else { "" };
    format!("{next}{trailing}")
}

fn feature_of(file: &str) -> Option<&str> {
    file.strip_prefix("src/features/")
        .and_then(|r| r.split('/').next())
}

fn parse_use(line: &str) -> Option<(Vec<String>, &str)> {
    let (names, path) = line.strip_prefix("use ")?.split_once(" from \"")?;
    let names = names
        .split(',')
        .map(|n| n.split(" as ").next().unwrap_or(n).trim().to_string())
        .collect();
    Some((names, path.strip_suffix('"')?))
}

pub fn through_index(
    file: &str,
    body: &str,
    exports: &mut BTreeMap<String, BTreeMap<String, Vec<String>>>,
) -> String {
    let dir = Path::new(file).parent().unwrap_or(Path::new(""));
    let mut lines: Vec<String> = Vec::new();
    for line in body.lines() {
        let mut next = line.to_string();
        if let Some((names, path)) = parse_use(line) {
            let target = normalize(&dir.join(path)).to_string_lossy().into_owned();
            if let Some(feature) = feature_of(&target).filter(|f| feature_of(file) != Some(*f)) {
                let index = format!("src/features/{feature}/index.contract");
                if target != index {
                    let inner =
                        format!("./{}", &target[format!("src/features/{feature}/").len()..]);
                    exports
                        .entry(feature.to_string())
                        .or_default()
                        .entry(inner)
                        .or_default()
                        .extend(names);
                    let link = relative(dir, Path::new(&index));
                    next = line.replacen(&format!("\"{path}\""), &format!("\"{link}\""), 1);
                }
            }
        }
        match parse_use(&next).and_then(|(_, p)| {
            lines
                .iter()
                .position(|l| parse_use(l).is_some_and(|(_, q)| q == p))
                .map(|i| (i, p.to_string()))
        }) {
            Some((i, p)) => {
                let head = lines[i]
                    .split_once(" from \"")
                    .map(|(h, _)| h.to_string())
                    .unwrap_or_default();
                let more = next
                    .strip_prefix("use ")
                    .and_then(|r| r.split_once(" from \""))
                    .map(|(n, _)| n.to_string())
                    .unwrap_or_default();
                lines[i] = format!("{head}, {more} from \"{p}\"");
            }
            None => lines.push(next),
        }
    }
    let mut out = lines.join("\n");
    if body.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn index_body(existing: &str, add: &BTreeMap<String, Vec<String>>) -> String {
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in existing.lines() {
        if let Some((names, path)) = parse_use(line) {
            all.entry(path.to_string()).or_default().extend(names);
        }
    }
    for (path, names) in add {
        all.entry(path.clone())
            .or_default()
            .extend(names.iter().cloned());
    }
    all.iter_mut()
        .map(|(path, names)| {
            names.sort();
            names.dedup();
            format!("use {} from \"{path}\"\n", names.join(", "))
        })
        .collect()
}

fn index_features(root: &Path) -> Result<(), String> {
    let mut exports = BTreeMap::new();
    for file in tracked(root)?
        .into_iter()
        .filter(|f| f.ends_with(".contract"))
    {
        let path = root.join(&file);
        let body = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let next = through_index(&file, &body, &mut exports);
        if next != body {
            fs::write(&path, next).map_err(|e| e.to_string())?;
        }
    }
    for (feature, add) in exports {
        let index = root.join(format!("src/features/{feature}/index.contract"));
        let existing = fs::read_to_string(&index).unwrap_or_default();
        fs::write(&index, index_body(&existing, &add)).map_err(|e| e.to_string())?;
        git(
            root,
            &["add", &format!("src/features/{feature}/index.contract")],
        )?;
    }
    Ok(())
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

pub fn rename_words(body: &str, pairs: &[(String, String)]) -> String {
    let mut out = body.to_string();
    for (from, to) in pairs {
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(from.as_str()) {
            let before = rest[..at].chars().last();
            let after = rest[at + from.len()..].chars().next();
            next.push_str(&rest[..at]);
            if before.is_some_and(is_word) || after.is_some_and(is_word) {
                next.push_str(from);
            } else {
                next.push_str(to);
            }
            rest = &rest[at + from.len()..];
        }
        next.push_str(rest);
        out = next;
    }
    out
}

pub fn repath(body: &str, files: &Pairs) -> String {
    let mut pairs: Vec<&(String, String)> = files.iter().collect();
    pairs.sort_by_key(|(o, _)| std::cmp::Reverse(o.len()));
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    while at < body.len() {
        let boundary = body[..at]
            .chars()
            .last()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || "_.-/".contains(c)));
        let hit = boundary
            .then(|| {
                pairs
                    .iter()
                    .find(|(o, _)| body[at..].starts_with(o.as_str()))
            })
            .flatten();
        match hit {
            Some((old, new)) => {
                out.push_str(new);
                at += old.len();
            }
            None => {
                let c = body[at..].chars().next().unwrap_or_default();
                out.push(c);
                at += c.len_utf8();
            }
        }
    }
    out
}

fn is_text(file: &str) -> bool {
    TEXT_FILES.contains(&file)
        || TEXT_DIRS.iter().any(|d| file.starts_with(&format!("{d}/")))
            && !file.ends_with("restructure.rs")
}

fn tracked(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

fn git(root: &Path, args: &[&str]) -> Result<(), String> {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .status()
        .map_err(|e| e.to_string())?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("git {}", args.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &str)]) -> Pairs {
        list.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn a_use_path_follows_both_the_file_and_its_target() {
        let files = pairs(&[
            (
                "screens/bots/home.contract",
                "src/features/bots/components/home.contract",
            ),
            (
                "components/empty-area.contract",
                "src/shared/components/empty_area.contract",
            ),
        ]);
        let body = "use EmptyArea from \"../../components/empty-area.contract\"\nuse h1 from \"../../theme/tokens.contract\"\n";
        let next = relink(
            body,
            "screens/bots/home.contract",
            "src/features/bots/components/home.contract",
            &files,
        );
        assert_eq!(
            next,
            "use EmptyArea from \"../../../shared/components/empty_area.contract\"\nuse h1 from \"../../../../theme/tokens.contract\"\n"
        );
    }

    #[test]
    fn a_file_that_stays_still_follows_a_moved_target() {
        let files = pairs(&[(
            "screens/applications/stack.contract",
            "src/screens/applications/stack.contract",
        )]);
        let next = relink(
            "use A from \"./screens/applications/stack.contract\"",
            "app.contract",
            "app.contract",
            &files,
        );
        assert_eq!(
            next,
            "use A from \"./src/screens/applications/stack.contract\""
        );
    }

    #[test]
    fn a_path_to_a_moved_folder_follows_the_folder() {
        let files = pairs(&[(
            "screens/chat/fixtures/photo.png",
            "src/screens/chat/fixtures/photo.png",
        )]);
        let next = relink(
            "pick \"x\" \"../chat/fixtures/photo.png\"",
            "screens/materials/upload.test.contract",
            "src/screens/materials/upload.test.contract",
            &files,
        );
        assert_eq!(next, "pick \"x\" \"../chat/fixtures/photo.png\"");
        let dir = relink(
            "\"../../../domain/a2ui/fixtures/\"",
            "data/src/chat/x.rs",
            "src/chat/x.rs",
            &pairs(&[(
                "domain/a2ui/fixtures/a.json",
                "src/features/a2ui/fixtures/a.json",
            )]),
        );
        assert_eq!(dir, "\"../features/a2ui/fixtures/\"");
    }

    #[test]
    fn a_bare_include_path_follows_its_file() {
        let files = pairs(&[
            ("src/me/parity.rs", "src/features/me/tests/parity.rs"),
            (
                "src/me/fixtures/parity.json",
                "src/features/me/fixtures/parity.json",
            ),
        ]);
        let line = "const FIXTURE: &str = include_str!(\"fixtures/parity.json\");";
        assert_eq!(
            relink_bare(
                line,
                "src/me/parity.rs",
                "src/features/me/tests/parity.rs",
                &files
            ),
            "const FIXTURE: &str = include_str!(\"../fixtures/parity.json\");"
        );
        let env = "include!(concat!(env!(\"OUT_DIR\"), \"/shapes.rs\"));";
        assert_eq!(
            relink_bare(env, "data/src/lib.rs", "src/lib.rs", &files),
            env
        );
        let same = "include_str!(\"fixtures/x.json\")";
        assert_eq!(relink_bare(same, "src/a/b.rs", "src/a/b.rs", &files), same);
    }

    #[test]
    fn untouched_literals_and_plain_strings_stay() {
        let files = pairs(&[("a/b.contract", "c/b.contract")]);
        let body = "text \"hello\" \"assets/fonts/x.ttf\" \"./same.contract\"";
        assert_eq!(relink(body, "x/y.contract", "x/y.contract", &files), body);
    }

    #[test]
    fn code_file_names_become_snake_case_and_fixtures_keep_theirs() {
        assert_eq!(
            snake_file("src/features/bots/components/new-bot.contract"),
            "src/features/bots/components/new_bot.contract"
        );
        assert_eq!(
            snake_file("src/screens/bots/new-bot.test.contract"),
            "src/screens/bots/new_bot.test.contract"
        );
        assert_eq!(
            snake_file("src/features/a2ui/fixtures/choice-single.json"),
            "src/features/a2ui/fixtures/choice-single.json"
        );
        assert_eq!(
            snake_file("src/assets/icon-1024.png"),
            "src/assets/icon-1024.png"
        );
    }

    #[test]
    fn a_renamed_shape_changes_only_whole_words() {
        let next = rename_words(
            "shapes::DoneHome { ok } DoneHomeX",
            &pairs(&[("DoneHome", "DoneApplicationsHome")]),
        );
        assert_eq!(next, "shapes::DoneApplicationsHome { ok } DoneHomeX");
    }

    #[test]
    fn module_paths_move_as_whole_words() {
        let next = rename_words(
            "use crate::domain::bots::Bot; crate::domain::botsx",
            &pairs(&[("crate::domain::bots", "crate::features::bots")]),
        );
        assert_eq!(next, "use crate::features::bots::Bot; crate::domain::botsx");
    }

    #[test]
    fn text_paths_change_only_where_a_path_starts() {
        let files = pairs(&[
            ("app.forma", "src/theme/app.forma"),
            ("data/src", "src"),
            ("theme/tokens.contract", "src/theme/tokens.contract"),
        ]);
        let body = "`app.forma` and data/src/lib.rs, not src/app.forma or mydata/src, \"theme/tokens.contract\"";
        assert_eq!(
            repath(body, &files),
            "`src/theme/app.forma` and src/lib.rs, not src/app.forma or mydata/src, \"src/theme/tokens.contract\""
        );
    }

    #[test]
    fn a_use_from_outside_a_feature_goes_through_its_index() {
        let mut exports = BTreeMap::new();
        let body = "use TermsDocument from \"../../features/terms/components/terms.contract\"\nuse Mascot from \"../../shared/components/mascot.contract\"\nuse TermsBody as Body from \"../../features/terms/components/terms.contract\"\n";
        let next = through_index("src/screens/me/stack.contract", body, &mut exports);
        assert_eq!(
            next,
            "use TermsDocument, TermsBody as Body from \"../../features/terms/index.contract\"\nuse Mascot from \"../../shared/components/mascot.contract\"\n"
        );
        let inside = "use Row from \"./row.contract\"\n";
        assert_eq!(
            through_index(
                "src/features/terms/components/terms.contract",
                inside,
                &mut exports
            ),
            inside
        );
        assert_eq!(
            index_body(
                "use TermsBody from \"./components/terms.contract\"\n",
                &exports["terms"]
            ),
            "use TermsBody, TermsDocument from \"./components/terms.contract\"\n"
        );
    }

    #[test]
    fn a_plan_reads_moves_and_module_renames() {
        let (moves, modules) =
            parse("# note\ndata/src src\nmod crate::a crate::b\nedit\tx.rs\ta b\tc\n").unwrap();
        let found =
            edits("edit\tsrc/Cargo.toml\tname = \"x\"\\n\tname = \"x\"\\npath = \"lib.rs\"\\n\n")
                .unwrap();
        assert_eq!(
            (found[0].file.as_str(), found[0].new.as_str()),
            ("src/Cargo.toml", "name = \"x\"\npath = \"lib.rs\"\n")
        );
        assert_eq!(moves, pairs(&[("data/src", "src")]));
        assert_eq!(modules, pairs(&[("crate::a", "crate::b")]));
        assert!(parse("one\n").is_err());
    }
}
