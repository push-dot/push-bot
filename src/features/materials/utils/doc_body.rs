use serde_json::Value as Json;

use super::doc_marks::{is_rule, plain_text, unwrapped};
use crate::features::materials::constants::{
    CAREERS_ALIASES, DONE_JOB, HEADLINE_ALIASES, INTRO_ALIASES, PROJECTS_ALIASES, PROJECT_SPLIT, SKILLS_ALIASES, STOPPED_JOB,
};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::js_number;
use crate::shared::utils::text::{is_js_space, js_trim};

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileCareer {
    pub id: String,
    pub company: String,
    pub role: String,
    pub period: String,
    pub lines: Vec<DocLine>,
    pub ended: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocLine {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocSection {
    pub id: String,
    pub kind: String,
    pub heading: String,
    pub lines: Vec<DocLine>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DocBody {
    pub sections: Vec<DocSection>,
    pub headline: String,
    pub intro: String,
    pub careers: Vec<ProfileCareer>,
    pub projects: Vec<ProfileProject>,
    pub skills: Vec<DocLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileProject {
    pub id: String,
    pub name: String,
    pub description: String,
}

fn project_of(line: &str) -> ProfileProject {
    let (name, description) = line.split_once(PROJECT_SPLIT).unwrap_or((line, ""));
    ProfileProject {
        id: String::new(),
        name: js_trim(name).into(),
        description: js_trim(description).into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Headline,
    Intro,
    Careers,
    Projects,
    Skills,
    Other,
}

impl Section {
    fn kind(self) -> &'static str {
        match self {
            Section::Headline => "headline",
            Section::Intro => "intro",
            Section::Careers => "career",
            Section::Projects => "projects",
            Section::Skills => "skills",
            Section::Other => "other",
        }
    }
}

pub fn job_settled(status: &str) -> bool {
    status == DONE_JOB || job_stopped(status)
}

pub fn job_stopped(status: &str) -> bool {
    STOPPED_JOB.contains(&status)
}

fn node_text(n: &Json) -> String {
    if n.get("type").and_then(Json::as_str) == Some("hardBreak") {
        return "\n".into();
    }
    let own = n.get("text").and_then(Json::as_str).unwrap_or_default();
    let children = n.get("content").and_then(Json::as_array).map(|c| c.iter().map(node_text).collect::<String>());
    format!("{own}{}", children.unwrap_or_default())
}

fn is_inline(n: &Json) -> bool {
    n.get("type").and_then(Json::as_str) == Some("hardBreak") || (n.get("text").is_some_and(Json::is_string) && n.get("content").is_none())
}

struct Raw {
    heading: bool,
    marker: String,
    text: String,
}

fn is_list_line(text: &str) -> bool {
    let rest = js_trim(text);
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = if digits > 0 {
        rest[digits..].strip_prefix(['.', ')'])
    } else {
        rest.strip_prefix(['-', '*', '•'])
    };
    after.is_some_and(|a| a.starts_with(is_js_space))
}

fn trimmed_line(line: &str) -> &str {
    if is_list_line(line) {
        line.trim_end_matches(is_js_space)
    } else {
        js_trim(line)
    }
}

fn push_lines(heading: bool, text: &str, lines: &mut Vec<Raw>) {
    let text = if heading {
        js_trim(&text.replace('\n', " ")).to_string()
    } else {
        trimmed_line(text).to_string()
    };
    lines.push(Raw {
        heading,
        marker: String::new(),
        text,
    });
}

fn visit_list(node: &Json, ordered: bool, lines: &mut Vec<Raw>) {
    let start = node["attrs"]["start"].as_u64().unwrap_or(1);
    for (number, item) in (start..).zip(node["content"].as_array().into_iter().flatten()) {
        let mut own = vec![];
        visit(item, &mut own);
        own.retain(|line: &Raw| !line.text.is_empty());
        for (at, mut line) in own.into_iter().enumerate() {
            let lead = match at {
                0 if ordered => format!("{number}. "),
                0 => "- ".to_string(),
                _ => "  ".to_string(),
            };
            line.marker.insert_str(0, &lead);
            lines.push(line);
        }
    }
}

pub fn numbered(texts: impl IntoIterator<Item = String>) -> Vec<DocLine> {
    texts.into_iter().enumerate().map(|(i, text)| DocLine { id: i.to_string(), text }).collect()
}

fn text_lines(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('\n').map(trimmed_line).filter(|line| !line.is_empty()).map(str::to_string)
}

fn is_truthy(n: &Json) -> bool {
    match n {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Json::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn visit(node: &Json, lines: &mut Vec<Raw>) {
    if !is_truthy(node) {
        return;
    }
    match node {
        Json::Array(items) => {
            let mut run = String::new();
            for item in items {
                if is_inline(item) {
                    run.push_str(&node_text(item));
                    continue;
                }
                push_lines(false, &std::mem::take(&mut run), lines);
                visit(item, lines);
            }
            push_lines(false, &run, lines);
        }
        Json::Object(_) => match node.get("type").and_then(Json::as_str) {
            Some(kind @ ("heading" | "paragraph")) => push_lines(kind == "heading", &node_text(node), lines),
            Some(kind @ ("bulletList" | "orderedList")) => visit_list(node, kind == "orderedList", lines),
            _ => {
                push_lines(false, node.get("text").and_then(Json::as_str).unwrap_or_default(), lines);
                visit(node.get("content").unwrap_or(&Json::Null), lines);
            }
        },
        _ => {}
    }
}

pub fn content_lines(content: &Json) -> Vec<(bool, String)> {
    let parsed = content
        .as_str()
        .and_then(|s| serde_json::from_str::<Json>(s).ok())
        .filter(|v| v.is_object() || v.is_array());
    let mut lines = vec![];
    match (&parsed, content.as_str()) {
        (None, Some(plain)) => plain.split('\n').for_each(|l| push_lines(false, l, &mut lines)),
        _ => visit(parsed.as_ref().unwrap_or(content), &mut lines),
    }
    lines
        .into_iter()
        .filter(|l| !l.text.is_empty())
        .map(|l| (l.heading, format!("{}{}", l.marker, plain_text(&l.text))))
        .collect()
}

fn section_of(label: &str) -> Section {
    let key = js_trim(label);
    let key = key.trim_end_matches(is_js_space);
    let key = match key.char_indices().last() {
        Some((at, ':' | '：')) => &key[..at],
        _ => key,
    };
    let key = key.to_lowercase();
    let is = |aliases: &[&str]| aliases.contains(&key.as_str());
    if is(&INTRO_ALIASES) {
        Section::Intro
    } else if is(&CAREERS_ALIASES) {
        Section::Careers
    } else if is(&PROJECTS_ALIASES) {
        Section::Projects
    } else if is(&SKILLS_ALIASES) {
        Section::Skills
    } else if is(&HEADLINE_ALIASES) {
        Section::Headline
    } else {
        Section::Other
    }
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter()
            .enumerate()
            .all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

fn ym_label(language: &str, ym: &str) -> String {
    let mut parts = ym.split('-');
    let year = parts.next().unwrap_or_default();
    let month = parts.next().map_or(f64::NAN, js_number);
    let month = if month.is_nan() { "NaN".to_string() } else { month.to_string() };
    catalog_text(language, "materials.period.yearMonth", &[("year", year), ("month", &month)])
}

fn career_of(language: &str, line: &str) -> ProfileCareer {
    let parts: Vec<&str> = line.split('|').map(js_trim).collect();
    let part = |i: usize| parts.get(i).copied().unwrap_or_default();
    let (company, role, start, end) = (part(0), part(1), part(2), part(3));
    if company.is_empty() || role.is_empty() {
        return ProfileCareer {
            id: String::new(),
            company: js_trim(line).into(),
            role: String::new(),
            period: String::new(),
            lines: vec![],
            ended: false,
        };
    }
    let rest = parts.get(4..).unwrap_or_default();
    let used = rest.iter().rposition(|p| !p.is_empty()).map_or(0, |last| last + 1);
    let description = rest[..used].join(" | ");
    let date = |d: &str| if is_iso_date(d) { ym_label(language, d) } else { d.to_string() };
    let period = match (start, end) {
        (from, "") if is_iso_date(from) => format!("{} – {}", date(from), catalog_text(language, "materials.period.present", &[])),
        (from, "") => date(from),
        ("", to) => date(to),
        (from, to) => format!("{} – {}", date(from), date(to)),
    };
    ProfileCareer {
        id: String::new(),
        company: company.into(),
        role: role.into(),
        period,
        lines: numbered(text_lines(&description)),
        ended: end.chars().any(|c| c.is_ascii_digit()),
    }
}

fn without_bullet(text: &str) -> &str {
    text.strip_prefix('•').map_or(text, |rest| rest.trim_start_matches(is_js_space))
}

fn open_section(sections: &mut Vec<DocSection>, section: Section, heading: &str) -> usize {
    let kind = section.kind();
    if section != Section::Other {
        if let Some(at) = sections.iter().position(|s| s.kind == kind) {
            return at;
        }
    }
    sections.push(DocSection {
        id: sections.len().to_string(),
        kind: kind.into(),
        heading: heading.into(),
        lines: vec![],
    });
    sections.len() - 1
}

fn add_line(section: &mut DocSection, text: String) {
    let id = section.lines.len().to_string();
    section.lines.push(DocLine { id, text });
}

pub fn body_of(language: &str, content: &Json, blocks: &[String]) -> DocBody {
    let parsed = content.as_str().and_then(|s| serde_json::from_str::<Json>(s).ok());
    let mut lines = vec![];
    visit(parsed.as_ref().unwrap_or(content), &mut lines);
    let (mut headline, mut careers, mut projects, mut skills) = (vec![], vec![], vec![], vec![]);
    let mut intro: Vec<String> = vec![];
    let mut sections: Vec<DocSection> = vec![];
    let mut current = Section::Intro;
    let mut own = 0;
    for Raw { heading, marker, text } in &lines {
        if *heading {
            current = section_of(text);
            match current {
                Section::Headline => {}
                Section::Other if text.is_empty() => own = open_section(&mut sections, current, ""),
                Section::Other => own = open_section(&mut sections, current, text),
                known => {
                    open_section(&mut sections, known, "");
                }
            }
            continue;
        }
        let text = trimmed_line(without_bullet(text));
        if text.is_empty() {
            continue;
        }
        let kept = matches!(current, Section::Intro | Section::Other);
        let text = if kept { format!("{marker}{text}") } else { js_trim(text).to_string() };
        if current == Section::Careers {
            if !is_rule(&text) {
                careers.push(unwrapped(&text).to_string());
            }
            continue;
        }
        for line in text_lines(&text) {
            let line = if kept { line } else { js_trim(&line).to_string() };
            if is_rule(&line) && !matches!(current, Section::Intro | Section::Other) {
                continue;
            }
            match current {
                Section::Headline => headline.push(line),
                Section::Intro => {
                    open_section(&mut sections, current, "");
                    intro.push(line);
                }
                Section::Projects => projects.push(unwrapped(&line).to_string()),
                Section::Skills => skills.push(unwrapped(&line).to_string()),
                Section::Other => add_line(&mut sections[own], line),
                Section::Careers => {}
            }
        }
    }
    if lines.iter().all(|line| line.text.is_empty()) {
        intro = blocks.iter().filter(|b| !b.is_empty()).cloned().collect();
        if !intro.is_empty() {
            open_section(&mut sections, Section::Intro, "");
        }
    }
    if let Some(section) = sections.iter_mut().find(|s| s.kind == Section::Intro.kind()) {
        intro.iter().for_each(|line| add_line(section, line.clone()));
    }
    let intro = intro.join("\n");
    DocBody {
        sections,
        headline: headline.join("\n"),
        intro,
        careers: careers
            .iter()
            .enumerate()
            .map(|(i, c)| ProfileCareer {
                id: i.to_string(),
                ..career_of(language, c)
            })
            .collect(),
        projects: projects
            .iter()
            .enumerate()
            .map(|(i, p)| ProfileProject {
                id: i.to_string(),
                ..project_of(p)
            })
            .collect(),
        skills: numbered(
            skills
                .iter()
                .flat_map(|line| line.split([',', '·', '\u{3001}']))
                .map(js_trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        ),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn line(kind: &str, text: &str) -> Json {
        json!({ "type": kind, "content": [{ "type": "text", "text": text }] })
    }

    #[test]
    fn real_and_typed_lists_keep_their_marks_and_depth() {
        let item = |text: &str, inner: Json| json!({ "type": "listItem", "content": [line("paragraph", text), inner] });
        let ordered = json!({ "type": "orderedList", "attrs": { "start": 3 }, "content": [item("셋째", Json::Null)] });
        let content = json!({ "type": "doc", "content": [
            line("heading", "취미"),
            { "type": "bulletList", "content": [item("첫째", ordered)] },
            line("paragraph", "  - 둘째"),
            line("heading", "Skills"),
            { "type": "bulletList", "content": [item("Go", Json::Null)] },
        ]});
        let body = body_of("ko", &content, &[]);
        assert_eq!(
            body.sections[0].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
            ["- 첫째", "  3. 셋째", "  - 둘째"]
        );
        assert_eq!(body.skills.iter().map(|k| k.text.as_str()).collect::<Vec<_>>(), ["Go"]);
    }

    #[test]
    fn a_projects_heading_reads_name_and_description_and_careers_keep_their_description() {
        let content = json!({ "type": "doc", "content": [
            line("heading", "경력"),
            line("paragraph", "모노랩 | 개발자 | 2023-03-01 | | 태깅 도입"),
            line("heading", "프로젝트"),
            line("paragraph", "카트메이트 — 장보기 MVP"),
            line("paragraph", "카페 앱"),
        ] });
        let body = body_of("ko", &content, &[]);
        assert_eq!(body.careers[0].lines[0].text, "태깅 도입");
        let projects: Vec<(&str, &str)> = body.projects.iter().map(|p| (p.name.as_str(), p.description.as_str())).collect();
        assert_eq!(projects, [("카트메이트", "장보기 MVP"), ("카페 앱", "")]);
    }

    #[test]
    fn a_version_whose_content_is_a_json_string_reads_like_the_document_inside_it() {
        let doc = json!({ "type": "doc", "content": [line("paragraph", "한서윤 소개")] });
        let body = body_of("ko", &Json::String(doc.to_string()), &[]);
        assert_eq!(body.intro, "한서윤 소개");
    }

    #[test]
    fn headings_sort_the_lines_into_sections_and_careers_read_their_parts() {
        let content = json!({ "type": "doc", "content": [
            line("paragraph", "첫 줄 소개"),
            line("heading", "헤드라인"),
            line("paragraph", "백엔드 개발자"),
            line("heading", "경력:"),
            { "type": "bulletList", "content": [
                line("listItem", "• 모아페이 | 백엔드 | 2021-03-01 |  | 결제"),
                line("listItem", "도토리 | 서버 | 2019-01-01 | 2021-02-28"),
                line("listItem", "혼자 한 일"),
            ]},
            line("heading", "Skills"),
            line("paragraph", "Go, SQL · Rust、 TS"),
            line("heading", "취미"),
            line("paragraph", "등산"),
        ]});
        let body = body_of("ko", &content, &[]);
        assert_eq!(body.headline, "백엔드 개발자");
        assert_eq!(body.intro, "첫 줄 소개");
        assert_eq!(body.skills.iter().map(|k| k.text.as_str()).collect::<Vec<_>>(), ["Go", "SQL", "Rust", "TS"]);
        let career = |id: &str, company: &str, role: &str, period: &str, description: &str, ended| ProfileCareer {
            id: id.into(),
            company: company.into(),
            role: role.into(),
            period: period.into(),
            lines: numbered(text_lines(description)),
            ended,
        };
        assert_eq!(
            body.careers,
            [
                career("0", "모아페이", "백엔드", "2021년 3월 – 현재", "결제", false),
                career("1", "도토리", "서버", "2019년 1월 – 2021년 2월", "", true),
                career("2", "혼자 한 일", "", "", "", false),
            ]
        );
    }

    #[test]
    fn a_document_with_no_intro_section_reads_its_blocks_as_the_intro() {
        let body = body_of("ko", &json!(null), &["가".into(), String::new(), "나".into()]);
        assert_eq!(body.intro, "가\n나");
        assert_eq!(body_of("ko", &json!([line("paragraph", "소개 있음")]), &["가".into()]).intro, "소개 있음");
    }

    #[test]
    fn a_job_is_settled_when_done_and_stopped_only_when_it_ended_without_a_body() {
        assert_eq!(
            ["DONE", "FAILED", "DEAD", "CANCELLED", "RUNNING"].map(job_settled),
            [true, true, true, true, false]
        );
        assert_eq!(["DONE", "FAILED", "RUNNING"].map(job_stopped), [false, true, false]);
    }

    fn read(nodes: Vec<Json>) -> DocBody {
        body_of("ko", &json!({ "type": "doc", "content": nodes }), &[])
    }

    fn shown(body: &DocBody) -> Vec<(&str, &str, Vec<&str>)> {
        body.sections
            .iter()
            .map(|s| (s.kind.as_str(), s.heading.as_str(), s.lines.iter().map(|l| l.text.as_str()).collect()))
            .collect()
    }

    #[test]
    fn a_heading_nobody_knows_keeps_its_place_and_its_lines() {
        let body = read(vec![
            line("heading", "경력"),
            line("paragraph", "모노랩 | 개발자"),
            line("heading", "학력"),
            line("paragraph", "한빛대"),
            line("heading", "기술"),
            line("paragraph", "Go"),
            line("heading", "경력"),
            line("paragraph", "온도랩 | 개발자"),
        ]);
        assert_eq!(
            shown(&body),
            [("career", "", vec![]), ("other", "학력", vec!["한빛대"]), ("skills", "", vec![])]
        );
        assert_eq!(body.careers.len(), 2);
    }

    #[test]
    fn text_before_the_first_heading_stays_the_intro_and_an_empty_heading_shows() {
        let body = body_of(
            "ko",
            &json!([
                line("paragraph", "첫 줄"),
                line("heading", "학력"),
                line("paragraph", "한빛대"),
                line("heading", "수상")
            ]),
            &["첫 줄".into()],
        );
        assert_eq!(
            shown(&body),
            [("intro", "", vec!["첫 줄"]), ("other", "학력", vec!["한빛대"]), ("other", "수상", vec![])]
        );
    }

    #[test]
    fn a_cover_letter_keeps_its_headings_and_paragraphs_apart() {
        let body = body_of(
            "ko",
            &json!([
                line("heading", "지원 동기"),
                line("paragraph", "가"),
                line("paragraph", "나"),
                line("heading", "성장 과정"),
                line("paragraph", "다"),
                line("paragraph", "라"),
                line("heading", "입사 후 포부"),
                line("paragraph", "마"),
                line("paragraph", "바"),
            ]),
            &["가".into()],
        );
        assert_eq!(
            shown(&body),
            [
                ("other", "지원 동기", vec!["가", "나"]),
                ("other", "성장 과정", vec!["다", "라"]),
                ("other", "입사 후 포부", vec!["마", "바"]),
            ]
        );
        assert_eq!(body.intro, "");
    }

    #[test]
    fn every_word_of_every_node_arrives() {
        let text = |t: &str| json!({ "type": "text", "text": t });
        let body = read(vec![
            line("paragraph", "w01"),
            line("heading", "경력"),
            line("paragraph", "w02 | w03 | 2021.03 | w04 | w05 | w06"),
            line("paragraph", "w07"),
            line("heading", "w08"),
            json!({ "type": "bulletList", "content": [
                { "type": "listItem", "content": [line("paragraph", "w09"), { "type": "bulletList", "content": [line("listItem", "w10")] }] },
            ] }),
            json!({ "type": "table", "content": [{ "type": "tableRow", "content": [
                { "type": "tableCell", "content": [line("paragraph", "w11")] },
                { "type": "tableHeader", "content": [text("w12")] },
            ] }] }),
            json!({ "type": "blockquote", "content": [line("paragraph", "w13")] }),
            line("codeBlock", "w14\nw15"),
            json!({ "type": "paragraph", "content": [text("w16"), { "type": "hardBreak" }, text("w17")] }),
            json!({ "type": "unknown", "text": "w18", "content": [text("w19"), line("paragraph", "w20")] }),
            line("heading", "프로젝트"),
            line("paragraph", "w21 — w22"),
            line("heading", "기술"),
            line("paragraph", "w23, w24"),
            line("heading", "헤드라인"),
            line("paragraph", "w25"),
        ]);
        let all = format!("{body:?}");
        for n in 1..=25 {
            let word = format!("w{n:02}");
            assert!(all.contains(&word), "{word}");
        }
        assert!(all.contains("2021.03"));
        assert_eq!((body.careers[1].company.as_str(), body.careers[1].role.as_str()), ("w07", ""));
    }

    #[test]
    fn equal_lines_get_their_own_ids() {
        let body = read(vec![
            line("heading", "경력"),
            line("paragraph", "가 | 나 | | | 다\n다"),
            line("paragraph", "가 | 나 | | | 다\n다"),
            line("heading", "기술"),
            line("paragraph", "Go, Go"),
        ]);
        let ids = |lines: &[DocLine]| lines.iter().map(|l| format!("{}{}", l.id, l.text)).collect::<Vec<_>>();
        assert_eq!(body.careers.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["0", "1"]);
        assert_eq!(ids(&body.careers[1].lines), ["0다", "1다"]);
        assert_eq!(ids(&body.skills), ["0Go", "1Go"]);
    }

    #[test]
    fn a_job_has_ended_only_when_its_end_holds_a_number() {
        for (end, ended) in [("", false), ("현재", false), ("재직 중", false), ("2021.03", true), ("2021-02-28", true)] {
            assert_eq!(career_of("ko", &format!("가 | 나 | 2020-01-01 | {end}")).ended, ended, "{end}");
        }
    }
}
