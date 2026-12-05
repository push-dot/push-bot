use std::fs;
use std::path::{Path, PathBuf};

pub fn files_under(
    dir: &Path,
    skip: &dyn Fn(&Path) -> bool,
    keep: &dyn Fn(&str) -> bool,
) -> Vec<PathBuf> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .into_iter()
        .flat_map(|name| {
            let path = dir.join(&name);
            if path.is_dir() {
                if skip(&path) {
                    vec![]
                } else {
                    files_under(&path, skip, keep)
                }
            } else if keep(&name) {
                vec![path]
            } else {
                vec![]
            }
        })
        .collect()
}
