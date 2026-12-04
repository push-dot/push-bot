use std::fs;
use std::path::PathBuf;

use pb_xtask::lint::late_children::late_children;
use pb_xtask::lint::settle::unsettled_taps;

fn cases(kind: &str) -> Vec<(String, String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(kind);
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".in")
                .map(String::from)
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|n| {
            let input = fs::read_to_string(dir.join(format!("{n}.in"))).unwrap();
            let expected = fs::read_to_string(dir.join(format!("{n}.out"))).unwrap();
            (n, input, expected)
        })
        .collect()
}

#[test]
fn late_children_answers_what_the_typescript_check_answered() {
    let all = cases("late");
    assert!(all.len() >= 19);
    for (name, input, expected) in all {
        let got: String = late_children(&input, "f")
            .iter()
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(got, expected, "{name}");
    }
}

#[test]
fn settle_lint_answers_what_the_typescript_check_answered() {
    let all = cases("settle");
    assert!(all.len() >= 20);
    for (name, input, expected) in all {
        let got: String = unsettled_taps(&input)
            .iter()
            .map(|f| format!("{}|{}|{}\n", f.line, f.opened, f.step))
            .collect();
        assert_eq!(got, expected, "{name}");
    }
}
