use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::walk::files_under;

const GLASS: &str = "backgroundMaterial=\"glass\"";
const GLASS_STYLE: &str = "buttonStyle=\"glass\"";

fn tokens(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let (mut start, mut depth, mut quote) = (None, 0usize, None::<char>);
    for (at, c) in line.char_indices() {
        if start.is_none() && !c.is_whitespace() {
            start = Some(at);
        }
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '`' => quote = Some(c),
            None if c == '(' => depth += 1,
            None if c == ')' => depth = depth.saturating_sub(1),
            None if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    found.push(&line[s..at]);
                }
            }
            None => {}
        }
    }
    if let Some(s) = start {
        found.push(&line[s..]);
    }
    found
}

fn paint_of(token: &str, interactive: bool) -> Option<&str> {
    let (name, value) = token.split_once('=').unwrap_or((token, ""));
    let painted = name.starts_with("background") && name != "backgroundMaterial"
        || name == "border"
        || name.starts_with("border-") && !name.ends_with("-radius")
        || name.starts_with("outline")
        || interactive && name == "box-shadow" && value != "\"none\"";
    painted.then_some(name)
}

fn control_paint_of(token: &str) -> Option<&str> {
    let (name, value) = token.split_once('=').unwrap_or((token, ""));
    let blocked = name == "color"
        || name == "-exact-tint-color"
        || name == "overflow"
        || name == "transform"
        || name == "scale"
        || name == "-exact-press-scale"
        || name == "transition"
            && (value.contains("transform")
                || value.contains("scale")
                || value.contains("background")
                || value.contains("filter"));
    blocked.then_some(name)
}

fn label_paint_of(token: &str) -> Option<&str> {
    let (name, value) = token.split_once('=').unwrap_or((token, ""));
    let blocked = name == "color"
        || name == "-exact-tint-color"
        || (name == "stroke" || name == "fill") && value != "\"none\"";
    blocked.then_some(name)
}

fn covers(all: &[&str]) -> bool {
    all.contains(&"width=\"100%\"") && all.contains(&"height=\"100%\"")
        || all.contains(&"inset=0")
        || all.contains(&"inset=\"0\"")
}

fn overlay_of<'a>(all: &[&'a str]) -> Option<&'a str> {
    all.iter().copied().find(|t| {
        let (name, value) = t.split_once('=').unwrap_or((t, ""));
        name == "background-color" && value != "\"transparent\"" && value != "\"none\""
    })
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_glass_control(all: &[&str]) -> bool {
    matches!(all.first().copied(), Some("button" | "link"))
        && (all.contains(&GLASS) || all.contains(&GLASS_STYLE))
}

pub fn painted_glass(source: &str, file: &str) -> Vec<String> {
    source
        .split('\n')
        .enumerate()
        .filter_map(|(i, line)| {
            let all = tokens(line);
            if !all.contains(&GLASS) && !all.contains(&GLASS_STYLE) {
                return None;
            }
            let interactive = matches!(all.first().copied(), Some("button" | "link"));
            let names: Vec<&str> = all.iter().filter_map(|t| paint_of(t, interactive)).collect();
            (!names.is_empty()).then(|| {
                format!(
                    "{file}:{}: glass with {} (owner rule: glass has no background, border or outline, and a glass button or link has no shadow)",
                    i + 1,
                    names.join(", ")
                )
            })
        })
        .collect()
}

pub fn glass_controls(source: &str, file: &str) -> Vec<String> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let all = tokens(line);
        if !is_glass_control(&all) {
            continue;
        }
        let mut names: Vec<String> = all
            .iter()
            .filter_map(|t| control_paint_of(t))
            .map(str::to_string)
            .collect();
        let base = indent_of(line);
        for child in lines.iter().skip(i + 1) {
            if child.trim().is_empty() {
                continue;
            }
            if indent_of(child) <= base {
                break;
            }
            let nested = tokens(child);
            names.extend(
                nested
                    .iter()
                    .filter_map(|t| label_paint_of(t))
                    .map(str::to_string),
            );
            if covers(&nested) {
                names.extend(overlay_of(&nested).map(str::to_string));
            }
        }
        let mut floor = base;
        for previous in lines[..i].iter().rev() {
            if previous.trim().is_empty() {
                continue;
            }
            let above = indent_of(previous);
            if above < floor {
                floor = above;
                if tokens(previous).contains(&"overflow=\"hidden\"") {
                    names.push("overflow=\"hidden\" ancestor".to_string());
                }
            }
        }
        if !names.is_empty() {
            found.push(format!(
                "{file}:{}: glass button with {} (owner rule: a glass button keeps the default material and its whole surface stays free to expand)",
                i + 1,
                names.join(", ")
            ));
        }
    }
    found
}

pub fn search_morph(dock: &str, field: &str) -> Vec<String> {
    let mut found = Vec::new();
    let close = dock
        .split('\n')
        .find(|line| line.contains("testId=`${testId}-close`"));
    match close {
        Some(line) => {
            for keep in [
                "-exact-layout-transition=",
                "width=(open ? 44 : 0)",
                "backgroundMaterial=\"glass\"",
                "aria-label=",
            ] {
                if !line.contains(keep) {
                    found.push(format!("search_dock close button must keep {keep}"));
                }
            }
            if line.contains("overflow=") || line.contains("color=") {
                found.push("search_dock close button must not clip or tint its glass".to_string());
            }
        }
        None => found.push("search_dock has no `${testId}-close` button".to_string()),
    }
    match field
        .split('\n')
        .find(|line| line.contains("testId=`${testId}-field`"))
    {
        Some(line) if line.contains("-exact-layout-transition=") => {}
        Some(_) => found.push("search field row must keep -exact-layout-transition".to_string()),
        None => found.push("search_field has no `${testId}-field` row".to_string()),
    }
    found
}

pub fn run(root: &Path) -> ExitCode {
    let skip = |path: &Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with('.')
            || name == "node_modules"
            || name == "docs"
            || path == root.join("target")
    };
    let keep = |name: &str| name.ends_with(".contract") && !name.ends_with(".test.contract");
    let mut found: Vec<String> = files_under(root, &skip, &keep)
        .iter()
        .flat_map(|path| {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned();
            let source = fs::read_to_string(path).unwrap_or_default();
            let mut issues = painted_glass(&source, &rel);
            issues.extend(glass_controls(&source, &rel));
            issues
        })
        .collect();
    found.extend(search_morph(
        &fs::read_to_string(root.join("src/shared/components/search_dock.contract"))
            .unwrap_or_default(),
        &fs::read_to_string(root.join("src/shared/components/search_field.contract"))
            .unwrap_or_default(),
    ));
    for line in &found {
        eprintln!("{line}");
    }
    if found.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!("Remove the paint: the glass material is the whole look.");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::{glass_controls, painted_glass, search_morph};

    fn names(line: &str) -> usize {
        painted_glass(line, "f").len()
    }

    fn controls(source: &str) -> usize {
        glass_controls(source, "f").len()
    }

    #[test]
    fn clean_glass_passes() {
        assert_eq!(names("button width=44 border-radius=22 border-top-left-radius=4 backgroundMaterial=\"glass\" box-shadow=\"none\""), 0);
    }

    #[test]
    fn background_color_on_glass_fails() {
        assert_eq!(
            names("button backgroundMaterial=\"glass\" background-color=\"push.fill\""),
            1
        );
    }

    #[test]
    fn border_forms_on_glass_fail() {
        for attr in [
            "border=\"1px solid push.line\"",
            "border-color=\"push.line\"",
            "border-width=1",
            "border-bottom=\"1px solid red\"",
        ] {
            assert_eq!(
                names(&format!("row {attr} backgroundMaterial=\"glass\"")),
                1,
                "{attr}"
            );
        }
    }

    #[test]
    fn outline_and_shadow_ring_on_glass_fail() {
        assert_eq!(
            names("row backgroundMaterial=\"glass\" outline=\"1px solid red\""),
            1
        );
        assert_eq!(
            names("button backgroundMaterial=\"glass\" box-shadow=\"push.shadow.glass\""),
            1
        );
    }

    #[test]
    fn a_glass_field_keeps_the_shadow_the_way_fo_mobile_draws_it() {
        assert_eq!(
            names("row backgroundMaterial=\"glass\" box-shadow=\"push.shadow.glass\""),
            0
        );
        assert_eq!(
            names("row backgroundMaterial=\"glass\" box-shadow=\"push.shadow.glass\" border=1"),
            1
        );
    }

    #[test]
    fn conditional_paint_with_spaces_fails() {
        assert_eq!(
            names("button backgroundMaterial=\"glass\" background-color=(on ? \"a\" : \"b\")"),
            1
        );
    }

    #[test]
    fn paint_without_glass_is_not_this_lints_business() {
        assert_eq!(names("row background-color=\"push.bg\" border=\"1px solid red\" backgroundMaterial=\"thin\""), 0);
        assert_eq!(
            names("row title=\"backgroundMaterial=\\\"glass\\\"\" background-color=\"x\""),
            0
        );
    }

    #[test]
    fn message_names_file_line_and_attrs() {
        let got = painted_glass(
            "a\nrow backgroundMaterial=\"glass\" border=1 outline=\"x\"",
            "p.contract",
        );
        assert_eq!(got.len(), 1);
        assert!(got[0].starts_with("p.contract:2: glass with border, outline"));
    }

    #[test]
    fn colored_glass_buttons_fail() {
        assert_eq!(
            controls("button buttonStyle=\"glass\" color=\"push.t1\""),
            1
        );
        assert_eq!(
            controls("button press=go backgroundMaterial=\"glass\" -exact-tint-color=\"x\""),
            1
        );
        assert_eq!(
            controls("button buttonStyle=\"glass\" transition=\"transform 200ms\""),
            1
        );
        assert_eq!(
            controls("button buttonStyle=\"glass\" transform=\"scale(1.1)\""),
            1
        );
    }

    #[test]
    fn a_glass_button_keeps_its_whole_surface_free() {
        assert_eq!(
            controls("button buttonStyle=\"glass\" overflow=\"hidden\""),
            1
        );
        assert_eq!(
            controls("row overflow=\"hidden\"\n  button buttonStyle=\"glass\" press=go"),
            1
        );
    }

    #[test]
    fn labels_and_icons_inside_a_glass_button_carry_no_color() {
        assert_eq!(
            controls("button buttonStyle=\"glass\"\n  text \"초대\" color=\"push.t1\""),
            1
        );
        assert_eq!(
            controls("button backgroundMaterial=\"glass\"\n  svg\n    path d=\"M0 0\" fill=\"none\" stroke=\"push.t1\""),
            1
        );
    }

    #[test]
    fn an_opaque_layer_over_the_glass_fails() {
        assert_eq!(
            controls("button buttonStyle=\"glass\"\n  column width=\"100%\" height=\"100%\" background-color=\"push.acSoft\""),
            1
        );
        assert_eq!(
            controls("button buttonStyle=\"glass\"\n  column width=32 height=32 background-color=\"#fff\""),
            0
        );
    }

    #[test]
    fn the_search_morph_keeps_its_transition_and_width() {
        assert_eq!(controls("button backgroundMaterial=\"glass\" width=(open ? 44 : 0) -exact-layout-transition=\"350ms ease-out\" transition=\"opacity 350ms ease-out\""), 0);
        let dock = "button backgroundMaterial=\"glass\" width=(open ? 44 : 0) -exact-layout-transition=\"x\" aria-label=\"검색 닫기\" testId=`${testId}-close`";
        let field = "row backgroundMaterial=\"glass\" testId=`${testId}-field` -exact-layout-transition=\"x\"";
        assert!(search_morph(dock, field).is_empty());
        let no_transition = dock.replace(" -exact-layout-transition=\"x\"", "");
        assert_eq!(search_morph(&no_transition, field).len(), 1);
        let no_width = dock.replace("width=(open ? 44 : 0)", "width=0");
        assert_eq!(search_morph(&no_width, field).len(), 1);
        let clipped = dock.replace("backgroundMaterial=\"glass\"", "overflow=\"hidden\"");
        assert!(!search_morph(&clipped, field).is_empty());
        let no_field_transition = field.replace(" -exact-layout-transition=\"x\"", "");
        assert_eq!(search_morph(dock, &no_field_transition).len(), 1);
    }

    #[test]
    fn plain_glass_surfaces_keep_their_own_colors() {
        assert_eq!(controls("row backgroundMaterial=\"glass\" color=\"push.t3\"\n  text \"x\" color=\"push.t3\""), 0);
    }
}
