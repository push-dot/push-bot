use std::path::{Path, PathBuf};

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn own_button(line: &str) -> bool {
    let line = line.trim_start();
    let height = line.split("min-height=").nth(1).and_then(|rest| {
        rest.split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse::<u32>().ok())
    });
    let pill = ["14", "22", "24", "26", "28"]
        .iter()
        .any(|r| line.split_whitespace().any(|word| word == format!("border-radius={r}")));
    line.starts_with("button ") && (line.contains("background-color=\"push.ac\"") || height.is_some_and(|h| h >= 44) && pill)
}

fn own_buttons(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    for (at, call) in lines.iter().enumerate() {
        if !call.trim_start().starts_with("SheetBody(") {
            continue;
        }
        let mut open = 0;
        let mut head = String::new();
        for line in &lines[at..] {
            head.push_str(line);
            open += line.matches('(').count() as i32 - line.matches(')').count() as i32;
            if open <= 0 {
                break;
            }
        }
        if !head.contains("page=false") {
            continue;
        }
        let body = lines[at + 1..]
            .iter()
            .take_while(|line| line.trim().is_empty() || indent(line) > indent(call));
        found.extend(body.enumerate().filter(|(_, line)| own_button(line)).map(|(below, _)| at + below + 2));
    }
    found
}

fn check(dir: &Path, wrong: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("a source folder") {
        let path: PathBuf = entry.expect("an entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.is_dir() {
            check(&path, wrong);
        } else if name.ends_with(".contract") && !name.ends_with(".test.contract") && name != "sheet_body.contract" {
            let source = std::fs::read_to_string(&path).expect("a contract file");
            wrong.extend(own_buttons(&source).into_iter().map(|line| format!("{}:{line}", path.display())));
        }
    }
}

#[test]
fn a_normal_modal_draws_no_button_of_its_own() {
    let mut wrong = Vec::new();
    check(Path::new(env!("CARGO_MANIFEST_DIR")), &mut wrong);
    assert_eq!(wrong, Vec::<String>::new());
    let broken = "    SheetBody(title=\"\", gap=12,\n      page=false)\n      column\n        button press=go min-height=48 border-radius=14\n    button press=out min-height=56 border-radius=28\n";
    assert_eq!(own_buttons(broken), [4]);
}
