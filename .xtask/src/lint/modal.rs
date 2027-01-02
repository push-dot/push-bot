use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::lint::glass::tokens;
use crate::walk::files_under;

const RULE: &str = "src/shared/components/modal_rule.contract";
const MODAL: &str = "src/shared/components/modal.contract";
const ROOT: &str = "app.contract";
const FILLS: [&str; 5] = [
    "\"push.ac\"",
    "\"push.t1\"",
    "\"push.fill\"",
    "\"push.fill2\"",
    "\"push.iosSheetButtonFill\"",
];

const ROUTES: &[(&str, &str)] = &[
    ("newBot", "NewBot"),
    ("newBotConsent", "NewBotConsent"),
    ("quickAll", "QuickStartSheet"),
    ("chatReview", "ReviewSheet"),
    ("chatFile", "FileSheet"),
    ("chatPick", "MaterialPickSheet"),
    ("chatChange", "ChangeSheet"),
    ("secureInput", "SecureInputSheet"),
    ("codePlugins", "CodePlugins"),
    ("codePublish", "CodePublishDiff"),
    ("linkAdd", "LinkAddSheet"),
    ("docRename", "DocRenameSheet"),
    ("evidenceEdit", "EvidenceEditSheet"),
    ("codeKeys", "MyCodeKeysScreen"),
    ("connections", "MyConnectionsScreen"),
    ("consentText", "ConsentTextScreen"),
    ("material", "MaterialSheet"),
    ("importMenu", "ImportSheet"),
    ("aiTransferNotice", "AiTransferNoticeScreen"),
    ("botColor", "BotColorSheet"),
    ("botAllowed", "BotAllowedSheet"),
    ("chatConsent", "ConsentSheet"),
    ("chatNotify", "NotifySheet"),
    ("quickStart", "QuickStartSheet"),
    ("codeModel", "CodeModelPicker"),
    ("codeAttach", "CodeAttachPicker"),
    ("docToProfile", "DocToProfileSheet"),
    ("botPick", "SendBotSheet"),
    ("botCreate", "CreateBotSheet"),
    ("docRestore", "DocRestoreSheet"),
    ("inviteLink", "MyInviteSheet"),
    ("connectionConsent", "ConnectionConsentScreen"),
    ("codeKey", "MyCodeKeyScreen"),
    ("crashReportBots", "CrashReportSheet"),
    ("crashReportCode", "CrashReportSheet"),
    ("crashReportMaterials", "CrashReportSheet"),
    ("crashReportMy", "CrashReportSheet"),
    ("codeConsent", "CodeConsentSheet"),
    ("aiTransferAgree", "AiTransferAgreeSheet"),
];

struct Component {
    name: String,
    file: String,
    lines: Vec<(usize, String)>,
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn components(file: &str, source: &str) -> Vec<Component> {
    let mut found: Vec<Component> = Vec::new();
    let mut open = false;
    for (i, line) in source.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if indent_of(line) == 0 {
            let name = line.strip_prefix("component ");
            open = name.is_some();
            if let Some(name) = name {
                found.push(Component {
                    name: name.trim().to_string(),
                    file: file.to_string(),
                    lines: Vec::new(),
                });
            }
        } else if let Some(component) = found.last_mut().filter(|_| open) {
            component.lines.push((i + 1, line.to_string()));
        }
    }
    found
}

fn callee(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let name = line.split('(').next()?;
    let named = name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric());
    (named && line.len() > name.len()).then_some(name)
}

fn ancestors(lines: &[(usize, String)], at: usize) -> Vec<&(usize, String)> {
    let mut floor = indent_of(&lines[at].1);
    let mut found = Vec::new();
    for line in lines[..at].iter().rev() {
        if indent_of(&line.1) < floor {
            floor = indent_of(&line.1);
            found.push(line);
        }
    }
    found
}

fn under(lines: &[(usize, String)], at: usize) -> impl Iterator<Item = &(usize, String)> {
    let base = indent_of(&lines[at].1);
    lines[at + 1..]
        .iter()
        .take_while(move |line| indent_of(&line.1) > base)
}

fn is_host(file: &str) -> bool {
    file == ROOT || file.ends_with("/stack.contract")
}

fn is_dialog(line: &str) -> bool {
    line.trim_start().starts_with("dialog ")
}

fn drawn_by(all: &[Component], base: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::from([base.to_string()]);
    loop {
        let before = set.len();
        for component in all.iter().filter(|c| !is_host(&c.file)) {
            let calls = (0..component.lines.len()).any(|at| {
                callee(&component.lines[at].1).is_some_and(|name| set.contains(name))
                    && !ancestors(&component.lines, at)
                        .iter()
                        .any(|line| is_dialog(&line.1))
            });
            if calls {
                set.insert(component.name.clone());
            }
        }
        if set.len() == before {
            return set;
        }
    }
}

fn frames(token: &str) -> bool {
    let name = token.split_once('=').map_or("", |(name, _)| name);
    name == "background-color" || name == "border-radius" || name.starts_with("padding")
}

fn is_painted_action(line: &str) -> bool {
    let all = tokens(line);
    if all.first() != Some(&"button") {
        return false;
    }
    let painted = all.iter().any(|t| {
        t.strip_prefix("background-color=")
            .is_some_and(|value| FILLS.iter().any(|fill| value.contains(fill)))
    });
    let row_or_choice = all.iter().any(|t| {
        let (name, value) = t.split_once('=').unwrap_or((t, ""));
        matches!(name, "role" | "aria-pressed" | "aria-checked")
            || *t == "text-align=\"left\""
            || *t == "flex-direction=\"row\""
            || name == "width" && value.parse::<f64>().is_ok()
    });
    painted && !row_or_choice
}

fn view_findings(
    component: &Component,
    modal: &BTreeSet<String>,
    normal: &BTreeSet<String>,
    page: &BTreeSet<String>,
) -> BTreeSet<(usize, &'static str)> {
    let lines = &component.lines;
    let mut found = BTreeSet::new();
    for (at, (number, line)) in lines.iter().enumerate() {
        if is_dialog(line)
            && !line.contains("role=\"alertdialog\"")
            && !under(lines, at).any(|l| callee(&l.1).is_some_and(|name| normal.contains(name)))
        {
            found.insert((
                *number,
                "a dialog that is not an alert is drawn by NormalModal",
            ));
        }
        if is_dialog(line)
            && !line.contains("role=\"alertdialog\"")
            && !line.contains("navigationGrabber=\"visible\"")
        {
            found.insert((
                *number,
                "a dialog that is not an alert has navigationGrabber=\"visible\"",
            ));
        }
        if callee(line).is_some_and(|name| modal.contains(name)) {
            for above in ancestors(lines, at)
                .into_iter()
                .take_while(|line| !is_dialog(&line.1))
            {
                if tokens(&above.1).iter().any(|t| frames(t)) {
                    found.insert((above.0, "nothing paints, pads or rounds around a modal"));
                }
            }
            for inner in under(lines, at).filter(|l| is_painted_action(&l.1)) {
                found.insert((inner.0, "an action inside a modal is a ModalButton"));
            }
        }
        if page.contains(&component.name) && is_painted_action(line) {
            found.insert((*number, "an action inside a modal is a ModalButton"));
        }
        if callee(line) == Some("ModalActions") {
            found.insert((*number, "only modal.contract calls ModalActions"));
        }
        if callee(line) == Some("ModalButton")
            && (line.contains("color=") || line.contains("radius="))
        {
            found.insert((*number, "ModalButton takes no colour or radius"));
        }
    }
    found
}

fn routes_of(rule: &str, list: &str) -> Vec<(usize, String)> {
    let head = format!("fn {list}(): string[] = [");
    rule.split('\n')
        .enumerate()
        .filter_map(|(i, line)| line.strip_prefix(&head).map(|rest| (i + 1, rest)))
        .flat_map(|(line, rest)| {
            rest.split('"')
                .skip(1)
                .step_by(2)
                .map(move |route| (line, route.to_string()))
        })
        .collect()
}

pub fn check(sources: &[(String, String)], table: &[(&str, &str)]) -> Vec<String> {
    let all: Vec<Component> = sources
        .iter()
        .filter(|(file, _)| file != MODAL)
        .flat_map(|(file, source)| components(file, source))
        .collect();
    let normal = drawn_by(&all, "NormalModal");
    let page = drawn_by(&all, "PageModal");
    let modal: BTreeSet<String> = normal.union(&page).cloned().collect();
    let mut found = Vec::new();
    for component in all.iter().filter(|c| !is_host(&c.file)) {
        for (line, reason) in view_findings(component, &modal, &normal, &page) {
            found.push(format!("{}:{line}: {reason}", component.file));
        }
    }
    let rule = sources
        .iter()
        .find(|(file, _)| file == RULE)
        .map_or("", |(_, source)| source.as_str());
    for (list, set) in [("pageModals", &page), ("normalModals", &normal)] {
        for (line, route) in routes_of(rule, list) {
            match table.iter().find(|(r, _)| *r == route) {
                None => found.push(format!(
                    "{RULE}:{line}: route {route} has no component in the lint's table"
                )),
                Some((_, name)) if !set.contains(*name) => found.push(format!(
                    "{RULE}:{line}: route {route} is in {list} and {name} is not drawn as one"
                )),
                Some(_) => {}
            }
        }
    }
    found
}

pub fn run(root: &Path) -> ExitCode {
    let skip = |path: &Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with('.') || name == "node_modules" || path == root.join("target")
    };
    let keep = |name: &str| name.ends_with(".contract") && !name.ends_with(".test.contract");
    let sources: Vec<(String, String)> = files_under(root, &skip, &keep)
        .iter()
        .map(|path| {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned();
            (rel, fs::read_to_string(path).unwrap_or_default())
        })
        .collect();
    let found = check(&sources, ROUTES);
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::{check, RULE};

    fn lint(files: &[(&str, &str)], table: &[(&str, &str)]) -> Vec<String> {
        let sources: Vec<(String, String)> = files
            .iter()
            .map(|(name, body)| (name.to_string(), body.to_string()))
            .collect();
        check(&sources, table)
    }

    fn one(view: &str) -> Vec<String> {
        let source = format!("component A\n  view\n{view}\n");
        lint(&[("a.contract", &source)], &[])
    }

    #[test]
    fn a_dialog_needs_a_normal_modal_unless_it_is_an_alert() {
        assert_eq!(
            one("    dialog id=\"d\" navigationGrabber=\"visible\"\n      text \"x\"").len(),
            1
        );
        assert!(one("    dialog id=\"d\" role=\"alertdialog\"\n      text \"x\"").is_empty());
        assert!(one(
            "    dialog id=\"d\" navigationGrabber=\"visible\"\n      NormalModal(title=\"x\")"
        )
        .is_empty());
        let nested = "component B\n  view\n    NormalModal(title=\"x\")\ncomponent A\n  view\n    dialog id=\"d\" navigationGrabber=\"visible\"\n      B()\n";
        assert!(lint(&[("a.contract", nested)], &[]).is_empty());
    }

    #[test]
    fn a_dialog_that_is_not_an_alert_has_a_grabber() {
        let modal = "\n      NormalModal(title=\"x\")";
        assert_eq!(one(&format!("    dialog id=\"d\"{modal}")).len(), 1);
        assert!(one(&format!(
            "    dialog id=\"d\" navigationGrabber=\"visible\"{modal}"
        ))
        .is_empty());
        assert!(one("    dialog id=\"d\" role=\"alertdialog\"\n      text \"x\"").is_empty());
    }

    #[test]
    fn nothing_frames_a_modal_in_the_caller_or_its_callers() {
        assert_eq!(
            one("    column padding=\"8px\"\n      NormalModal(title=\"x\")").len(),
            1
        );
        let far = "component B\n  view\n    NormalModal(title=\"x\")\ncomponent A\n  view\n    column border-radius=8\n      B()\n";
        assert_eq!(
            lint(&[("a.contract", far)], &[]),
            ["a.contract:6: nothing paints, pads or rounds around a modal"]
        );
        for host in ["app.contract", "screens/a/stack.contract"] {
            assert_eq!(lint(&[(host, far)], &[]), Vec::<String>::new());
        }
        assert!(one(
            "    column padding=8\n      dialog id=\"d\" navigationGrabber=\"visible\"\n        NormalModal(title=\"x\")"
        )
        .is_empty());
    }

    #[test]
    fn a_painted_button_in_a_modal_is_only_a_row_or_a_choice() {
        let normal = "    NormalModal(title=\"x\")\n      button press=go background-color=";
        assert_eq!(one(&format!("{normal}\"push.fill\"")).len(), 1);
        assert_eq!(
            one(&format!("{normal}(a ? \"push.ac\" : \"transparent\")")).len(),
            1
        );
        for kept in [
            "text-align=\"left\"",
            "flex-direction=\"row\"",
            "role=\"radio\"",
            "aria-pressed=on",
            "width=44",
        ] {
            assert!(
                one(&format!("{normal}\"push.fill\" {kept}")).is_empty(),
                "{kept}"
            );
        }
        assert_eq!(
            one(&format!("{normal}\"push.fill\" width=\"100%\"")).len(),
            1
        );
        assert_eq!(
            one("    PageModal(title=\"x\")\n    button background-color=\"push.t1\"").len(),
            1
        );
        assert!(one("    button background-color=\"push.t1\"").is_empty());
    }

    #[test]
    fn modal_parts_stay_in_the_modal_file() {
        assert_eq!(one("    ModalActions(large=false)").len(), 1);
        assert_eq!(one("    ModalButton(label=\"x\", color=\"red\")").len(), 1);
        assert!(one("    ModalButton(label=\"x\", tone=\"red\")").is_empty());
    }

    #[test]
    fn every_listed_route_is_drawn_as_its_kind() {
        let rule = "fn pageModals(): string[] = [\"p\"]\nfn normalModals(): string[] = [\"n\"]\n";
        let views =
            "component N\n  view\n    NormalModal(title=\"x\")\ncomponent P\n  view\n    column\n";
        let files = [(RULE, rule), ("a.contract", views)];
        let table = [("p", "P"), ("n", "N")];
        assert_eq!(lint(&files, &[]).len(), 2);
        assert_eq!(
            lint(&files, &table),
            [format!(
                "{RULE}:1: route p is in pageModals and P is not drawn as one"
            )]
        );
        let drawn = views.replace("    column\n", "    PageModal(title=\"x\")\n");
        assert!(lint(&[(RULE, rule), ("a.contract", &drawn)], &table).is_empty());
    }
}
