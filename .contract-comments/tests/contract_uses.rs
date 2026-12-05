use std::fs;
use std::path::{Component, Path, PathBuf};

use contract_syntax::parse;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn contract_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" || name == "target" {
            continue;
        }
        if path.is_dir() {
            contract_files(&path, out);
        } else if name.ends_with(".contract") {
            out.push(path);
        }
    }
}

fn normalize(path: &Path) -> String {
    let mut parts: Vec<String> = vec![];
    for part in path.components() {
        match part {
            Component::ParentDir => {
                parts.pop();
            }
            Component::CurDir => {}
            other => parts.push(other.as_os_str().to_string_lossy().into_owned()),
        }
    }
    parts.join("/")
}

fn feature_of(rel: &str) -> Option<&str> {
    rel.strip_prefix("src/features/")
        .and_then(|r| r.split('/').next())
}

fn offences(rel: &str, src: &str) -> Vec<String> {
    let Ok(file) = parse(src) else {
        return vec![format!(
            "{rel}: does not parse, so its uses cannot be judged"
        )];
    };
    let dir = Path::new(rel).parent().unwrap_or(Path::new(""));
    let mine = feature_of(rel);
    file.uses
        .iter()
        .filter(|u| u.path.starts_with('.'))
        .filter_map(|u| {
            let target = normalize(&dir.join(&u.path));
            let theirs = feature_of(&target)?;
            let at = u.span.line;
            if rel.starts_with("src/shared/") {
                return Some(format!(
                    "{rel}:{at}: shared code uses the feature `{theirs}`"
                ));
            }
            let index = format!("src/features/{theirs}/index.contract");
            (mine != Some(theirs) && target != index)
                .then(|| format!("{rel}:{at}: use `{theirs}` through {index}, not {target}"))
        })
        .collect()
}

#[test]
fn every_contract_uses_another_feature_only_through_its_index() {
    let root = root();
    let mut files = vec![];
    contract_files(&root.join("src"), &mut files);
    for top in ["app.contract", "app.test.contract"] {
        files.push(root.join(top));
    }
    assert!(
        files.len() > 50,
        "found only {} .contract files",
        files.len()
    );
    let found: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let rel = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            offences(&rel, &fs::read_to_string(path).unwrap())
        })
        .collect();
    assert!(
        found.is_empty(),
        "use another feature through its index.contract (docs/structure.md):\n{}",
        found.join("\n")
    );
}

const DEEP: &str = "../../features/bots/components/row.contract";

fn view(uses: &str) -> String {
    format!("{uses}\ncomponent A\n  view\n    text \"a\"\n")
}

#[test]
fn a_use_into_another_feature_is_caught_however_it_is_written() {
    for uses in [
        format!("use Row from \"{DEEP}\""),
        format!("use Row from \"{DEEP}\"   "),
        format!("use Row from   \"{DEEP}\""),
        format!("use Row from \"{DEEP}\" // why"),
        format!("use Row, Cell as C from \"{DEEP}\""),
    ] {
        assert_eq!(
            offences("src/screens/bots/stack.contract", &view(&uses)).len(),
            1,
            "{uses}"
        );
    }
}

#[test]
fn the_index_and_the_own_feature_are_fine_and_shared_may_not_use_features() {
    let index = view("use Row from \"../../features/bots/index.contract\"");
    assert!(offences("src/screens/bots/stack.contract", &index).is_empty());
    let own = view("use Row from \"./row.contract\"");
    assert!(offences("src/features/bots/components/home.contract", &own).is_empty());
    let shared = view("use Row from \"../../features/bots/index.contract\"");
    assert_eq!(
        offences("src/shared/components/x.contract", &shared).len(),
        1
    );
}
