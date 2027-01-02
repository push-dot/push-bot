use std::path::{Path, PathBuf};

use exact_kernel::{Kernel, PropId};
use exact_runner::Runner;

const LISTS: [&str; 3] = ["pageModals", "normalModals", "plainScreens"];

const OPENERS: &[(&str, &str, &[&str])] = &[
    (
        "features/applications/components/detail.contract",
        "ApplicationDetailScreen",
        &["applicationDetail"],
    ),
    ("features/applications/components/home.contract", "ApplicationsHome", &["applications"]),
    ("features/bots/components/agenda.contract", "AgendaScreen", &["agenda"]),
    ("features/bots/components/home.contract", "ChatHome", &["bots"]),
    ("features/bots/components/new_bot.contract", "NewBot", &["newBot"]),
    ("features/bots/components/new_bot_consent.contract", "NewBotConsent", &["newBotConsent"]),
    ("features/bots/components/profile.contract", "BotProfile", &["botProfile"]),
    ("features/chat/components/bubbles.contract", "*", &["chat"]),
    ("features/chat/components/change.contract", "ChangeSheet", &["chatChange"]),
    ("features/chat/components/chat.contract", "ChatScreen", &["chat"]),
    ("features/chat/components/consent_sheet.contract", "ConsentSheet", &["chatConsent"]),
    ("features/chat/components/quick.contract", "QuickStartSheet", &["quickStart", "quickAll"]),
    ("features/code/components/consent_sheet.contract", "CodeConsentSheet", &["codeConsent"]),
    ("features/code/components/home.contract", "CodeHome", &["code"]),
    ("features/code/components/session.contract", "CodeSession", &["session"]),
    ("features/materials/components/bot_pick_sheet.contract", "SendBotSheet", &["botPick"]),
    ("features/materials/components/bot_pick_sheet.contract", "CreateBotSheet", &["botCreate"]),
    (
        "features/materials/components/doc_to_profile_sheet.contract",
        "DocToProfileSheet",
        &["docToProfile"],
    ),
    ("features/materials/components/doc_versions.contract", "DocVersions", &["docVersions"]),
    ("features/materials/components/doc_versions.contract", "DocVersionCompare", &["docVersionDiff"]),
    ("features/materials/components/doc_versions.contract", "DocRestoreSheet", &["docRestore"]),
    ("features/materials/components/doc_viewer.contract", "*", &["docView"]),
    ("features/materials/components/home.contract", "MaterialsHome", &["materials"]),
    ("features/materials/components/import_sheet.contract", "ImportSheet", &["importMenu"]),
    ("features/materials/components/material_sheet.contract", "MaterialSheet", &["material"]),
    ("features/materials/components/materials_list.contract", "*", &["materials"]),
    ("features/my/components/account.contract", "MyAccountScreen", &["account"]),
    ("features/my/components/ai_transfer.contract", "AiTransferNoticeScreen", &["aiTransferNotice"]),
    ("features/my/components/ai_transfer.contract", "AiTransferAgreeSheet", &["aiTransferAgree"]),
    ("features/my/components/code_key_sheet.contract", "MyCodeKeyScreen", &["codeKey"]),
    ("features/my/components/code_keys.contract", "MyCodeKeysScreen", &["codeKeys"]),
    ("features/my/components/connections.contract", "*", &["connections"]),
    ("features/my/components/consent.contract", "ConnectionConsentScreen", &["connectionConsent"]),
    ("features/my/components/consent_text.contract", "ConsentTextScreen", &["consentText"]),
    ("features/my/components/drive_files.contract", "DriveFilesScreen", &["driveFiles"]),
    ("features/my/components/notion_pages.contract", "NotionPagesScreen", &["notionPages"]),
    ("screens/code/stack.contract", "CodeScreens", &["session", "codePlugins"]),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).expect(path)
}

fn quoted(line: &str) -> Vec<String> {
    line.split('"').skip(1).step_by(2).map(String::from).collect()
}

fn list(rule: &str, name: &str) -> Vec<String> {
    let head = format!("fn {name}(): string[] = ");
    quoted(rule.lines().find(|line| line.starts_with(&head)).expect(name))
}

fn routes(app: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for line in app.lines().skip_while(|line| *line != "routes nav").skip(1) {
        if !line.starts_with(' ') {
            break;
        }
        let mut words = line.split_whitespace();
        let mut name = words.next().expect("a route line");
        if name == "tab" {
            name = words.next().expect("a tab name");
        }
        let pattern = words.next().map_or("", |word| word.trim_matches('"'));
        found.push((name.to_string(), pattern.to_string()));
    }
    found
}

fn unlisted(rule: &str, app: &str) -> Vec<String> {
    let lists: Vec<String> = LISTS.iter().flat_map(|name| list(rule, name)).collect();
    let names: Vec<String> = routes(app).into_iter().map(|(name, _)| name).collect();
    let mut wrong: Vec<String> = names
        .iter()
        .filter(|name| lists.iter().filter(|listed| listed == name).count() != 1)
        .map(|name| format!("{name} needs exactly one kind"))
        .collect();
    wrong.extend(
        lists
            .iter()
            .filter(|listed| !names.contains(listed))
            .map(|listed| format!("{listed} is no route")),
    );
    wrong
}

fn route_of(url: &str, app: &str) -> Option<String> {
    let path = url.split('?').next().unwrap_or_default();
    let parts: Vec<&str> = path.split('/').collect();
    let mut best: Option<(usize, String)> = None;
    for (name, pattern) in routes(app) {
        let wanted: Vec<&str> = pattern.split('/').collect();
        if pattern.is_empty() || wanted.len() != parts.len() {
            continue;
        }
        if wanted.iter().zip(&parts).all(|(w, p)| w.starts_with(':') || w == p) {
            let literal = wanted.iter().filter(|w| !w.starts_with(':')).count();
            if best.as_ref().is_none_or(|(score, _)| literal > *score) {
                best = Some((literal, name));
            }
        }
    }
    best.map(|(_, name)| name)
}

struct Opening {
    component: String,
    target: Option<(String, String)>,
}

fn openings(source: &str, app: &str) -> Vec<Opening> {
    let mut found = Vec::new();
    let mut component = String::new();
    for line in source.lines() {
        if let Some(name) = line.strip_prefix("component ") {
            component = name.trim().to_string();
        }
        for verb in ["open(", "follow(", "swap(", "openInTab("] {
            for (at, _) in line.match_indices(verb) {
                let before = line[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') || line.trim_start().starts_with("action ") {
                    continue;
                }
                let rest = &line[at + verb.len()..];
                let target = if let Some(args) = rest.strip_prefix("path(\"") {
                    let args = &args[..args.find(')').unwrap_or(args.len())];
                    let name = args.split('"').next().unwrap_or_default().to_string();
                    let part = quoted(&format!("\"{args}")).last().filter(|last| **last != name).cloned();
                    Some((name, part.unwrap_or_default()))
                } else if rest.starts_with("\"/") || rest.starts_with("`/") {
                    let url = &rest[1..];
                    let url = &url[..url.find(rest.chars().next().expect("a quote")).unwrap_or(url.len())];
                    Some((route_of(url, app).unwrap_or_else(|| panic!("no route for {url}")), String::new()))
                } else if verb == "openInTab(" {
                    None
                } else {
                    continue;
                };
                let target = if verb == "openInTab(" { None } else { target };
                found.push(Opening {
                    component: component.clone(),
                    target,
                });
            }
        }
    }
    found
}

fn kind(rule: &str, route: &str, part: &str) -> &'static str {
    let page_part = (route == "quickStart" && ["link", "exp", "post", "match"].contains(&part)) || (route == "terms" && part == "openSourceLicenses");
    if route == "codeKey" && part == "session" {
        "normal"
    } else if page_part || list(rule, "pageModals").iter().any(|name| name == route) {
        "page"
    } else if list(rule, "normalModals").iter().any(|name| name == route) {
        "normal"
    } else {
        ""
    }
}

fn normal_on_normal(file: &str, source: &str, rule: &str, app: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    for opening in openings(source, app) {
        let Some((_, _, from)) = OPENERS
            .iter()
            .find(|(path, component, _)| *path == file && (*component == "*" || *component == opening.component))
        else {
            wrong.push(format!("add this file to the table: {file} ({})", opening.component));
            continue;
        };
        let Some((to, part)) = opening.target else { continue };
        for from in from.iter().filter(|from| kind(rule, from, "") == "normal") {
            if kind(rule, &to, &part) == "normal" && *from != to {
                wrong.push(format!("{file}: {from} opens {to}, and a normal modal cannot open a normal modal"));
            }
        }
    }
    wrong
}

fn contracts(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.is_dir() {
            contracts(&path, found);
        } else if name.ends_with(".contract") && !name.ends_with(".test.contract") {
            found.push(path);
        }
    }
}

#[test]
fn every_route_has_exactly_one_kind() {
    let rule = read("shared/components/modal_rule.contract");
    let app = read("../app.contract");
    assert_eq!(unlisted(&rule, &app), Vec::<String>::new());
    let broken = app.replace("    agenda \"/agenda\"", "    agenda \"/agenda\"\n    lost \"/lost\"");
    assert_eq!(unlisted(&rule, &broken), ["lost needs exactly one kind"]);
}

#[test]
fn no_normal_modal_opens_a_normal_modal() {
    let rule = read("shared/components/modal_rule.contract");
    let app = read("../app.contract");
    let mut files = Vec::new();
    contracts(&root(), &mut files);
    let mut wrong = Vec::new();
    for path in files {
        let file = path.strip_prefix(root()).expect("inside src").to_string_lossy().replace('\\', "/");
        wrong.extend(normal_on_normal(&file, &read(&file), &rule, &app));
    }
    assert_eq!(wrong, Vec::<String>::new());
    let broken = "component ConsentSheet\n  action go\n    open(path(\"chatNotify\", botId))\n";
    let file = "features/chat/components/consent_sheet.contract";
    assert_eq!(normal_on_normal(file, broken, &rule, &app).len(), 1);
    assert!(normal_on_normal("features/new.contract", broken, &rule, &app)[0].starts_with("add this file to the table"));
}

#[test]
fn a_page_modal_stands_on_the_app_ground() {
    let app = read("../app.contract");
    let column = app
        .lines()
        .find(|line| line.contains("navigationKey=") && line.contains("navigationPresentation="))
        .expect("the column of a route");
    assert!(column.contains(r#"background-color=(kindOf(e, onWeb) == "normal" ? "transparent" : "push.bg")"#));
}

const ANSWERS: &[(&str, &str)] = &[
    (r#"shownAs(["page", "normal"])"#, "modal"),
    (r#"shownAs(["normal", "page"])"#, "modal"),
    (r#"shownAs(["page", "page"])"#, "push"),
    (r#"shownAs(["page", ""])"#, "push"),
    (r#"shownAs(["normal", ""])"#, "modal"),
    (r#"shownAs(["page", "normal", "page", "page"])"#, "push"),
    (r#"shownAs([""])"#, "push"),
    (r#"shownAs(["page"])"#, "modal"),
    (r#"shownAs(["normal"])"#, "modal"),
    (r#"shownAs(["", "page", "normal", ""])"#, "modal"),
    (r#"shownAs(["normal", "", ""])"#, "push"),
    (r#"modalKind("terms", "openSourceLicenses", false)"#, "page"),
    (r#"modalKind("terms", "privacyPolicy", false)"#, ""),
    (r#"modalKind("quickStart", "link", false)"#, "page"),
    (r#"modalKind("quickStart", "exp", false)"#, "page"),
    (r#"modalKind("quickStart", "post", false)"#, "page"),
    (r#"modalKind("quickStart", "interview", false)"#, "normal"),
    (r#"modalKind("quickStart", "match", false)"#, "page"),
    (r#"modalKind("codeKey", "", false)"#, "page"),
    (r#"modalKind("codeKey", "session", false)"#, "normal"),
    (r#"modalKind("connections", "", true)"#, ""),
    (r#"modalKind("connections", "", false)"#, "page"),
    (r#"modalKind("material", "", false)"#, "page"),
    (r#"modalKind("importMenu", "", false)"#, "page"),
    (r#"modalKind("aiTransferNotice", "", false)"#, "page"),
    (r#"modalKind("codeConsent", "", false)"#, "normal"),
    (r#"modalKind("aiTransferAgree", "", false)"#, "normal"),
    (r#"shownList(["", "page", "page"]).join(",")"#, "push,modal,push"),
    (r#"shownList(["", "page", "normal", "page", ""]).join(",")"#, "push,modal,modal,modal,push"),
    (
        r#"closeTarget(shownList(["", "page", "page"]), ["/my", "/code/plugins", "/my/connections/code-keys"], false)"#,
        "/my",
    ),
    (
        r#"closeTarget(shownList(["", "page", "page"]), ["/my", "/code/plugins", "/my/connections/code-keys"], true)"#,
        "/my",
    ),
    (
        r#"closeTarget(shownList(["", "page", "normal", "page", ""]), ["/my", "/my/connections", "/my/connections/consent/drive", "/my/connections/consent-text/drive", "/my/terms/privacyPolicy"], false)"#,
        "/my/connections/consent/drive",
    ),
    (
        r#"closeTarget(shownList(["", "page", "normal", "page", ""]), ["/my", "/my/connections", "/my/connections/consent/drive", "/my/connections/consent-text/drive", "/my/terms/privacyPolicy"], true)"#,
        "/my",
    ),
    (r#"closeTarget(shownList(["page"]), ["/materials/import"], false)"#, ""),
    (r#"closeTarget(shownList(["page"]), ["/materials/import"], true)"#, ""),
    (r#"closeTarget(shownList(["", ""]), ["/my", "/my/plan"], false)"#, ""),
    (r#"closeTarget(shownList(["", ""]), ["/my", "/my/plan"], true)"#, ""),
];

#[test]
fn the_rule_answers_every_line_of_its_table() {
    let dir = std::env::temp_dir().join(format!("modal-rule-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a harness folder");
    std::fs::write(dir.join("rule.contract"), read("shared/components/modal_rule.contract")).expect("the rule is copied");
    let texts: String = ANSWERS
        .iter()
        .enumerate()
        .map(|(at, (call, _))| format!("      text `{at}=${{{call}}}`\n"))
        .collect();
    let harness = format!("use modalKind, shownAs, shownList, closeTarget from \"./rule.contract\"\n\nroutes nav\n  home \"/\"\n  part \"/part/:qs\"\n  page \"/page/:section\"\n  notfound\n\ncomponent Rule\n  view\n    column\n{texts}");
    std::fs::write(dir.join("app.contract"), harness).expect("the harness is written");
    let plan = contract::compile_path(&dir.join("app.contract")).expect("the harness compiles");
    std::fs::remove_dir_all(&dir).expect("the harness folder goes");
    let runner = Runner::boot_stored(
        plan,
        push_bot_data::PushBot::default(),
        Kernel::with_monospace(),
        Default::default(),
        Default::default(),
        "/",
    )
    .expect("the harness boots");
    let arena = runner.kernel().arena();
    let shown: Vec<&str> = arena.iter_live().filter_map(|slot| arena.props(slot).str(PropId::Text)).collect();
    let wanted: Vec<String> = ANSWERS.iter().enumerate().map(|(at, (_, want))| format!("{at}={want}")).collect();
    assert_eq!(shown, wanted);
}
