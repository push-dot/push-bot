use serde_json::Value as Json;

use crate::features::materials::constants::{
    CAREERS_ALIASES, DONE_JOB, HEADLINE_ALIASES, INTRO_ALIASES, PROJECTS_ALIASES, PROJECT_SPLIT, SKILLS_ALIASES, STOPPED_JOB,
};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::js_number;
use crate::shared::utils::text::{is_js_space, js_trim};

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileCareer {
    pub company: String,
    pub role: String,
    pub period: String,
    pub description: String,
    pub ended: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DocBody {
    pub headline: String,
    pub intro: String,
    pub careers: Vec<ProfileCareer>,
    pub projects: Vec<ProfileProject>,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileProject {
    pub name: String,
    pub description: String,
}

fn project_of(line: &str) -> ProfileProject {
    let (name, description) = line.split_once(PROJECT_SPLIT).unwrap_or((line, ""));
    ProfileProject {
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
    Skip,
}

pub fn job_settled(status: &str) -> bool {
    status == DONE_JOB || job_stopped(status)
}

pub fn job_stopped(status: &str) -> bool {
    STOPPED_JOB.contains(&status)
}

fn node_text(n: &Json) -> String {
    let own = n.get("text").and_then(Json::as_str).unwrap_or_default();
    let children = n.get("content").and_then(Json::as_array).map(|c| c.iter().map(node_text).collect::<String>());
    format!("{own}{}", children.unwrap_or_default())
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

fn visit(node: &Json, lines: &mut Vec<(bool, String)>) {
    if !is_truthy(node) {
        return;
    }
    match node {
        Json::Array(items) => items.iter().for_each(|n| visit(n, lines)),
        Json::Object(_) => match node.get("type").and_then(Json::as_str) {
            Some(kind @ ("heading" | "paragraph" | "listItem")) => {
                lines.push((kind == "heading", js_trim(&node_text(node)).to_string()));
            }
            _ => visit(node.get("content").unwrap_or(&Json::Null), lines),
        },
        _ => {}
    }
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
        Section::Skip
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
    let (company, role, start, end, description) = (part(0), part(1), part(2), part(3), part(4));
    if company.is_empty() || role.is_empty() {
        return ProfileCareer {
            company: js_trim(line).into(),
            role: js_trim(line).into(),
            period: String::new(),
            description: String::new(),
            ended: false,
        };
    }
    let from = if is_iso_date(start) { start } else { "" };
    let to = if is_iso_date(end) { end } else { "" };
    let period = match (from, to) {
        ("", _) => String::new(),
        (from, "") => format!("{} – {}", ym_label(language, from), catalog_text(language, "materials.period.present", &[])),
        (from, to) => format!("{} – {}", ym_label(language, from), ym_label(language, to)),
    };
    ProfileCareer {
        company: company.into(),
        role: role.into(),
        period,
        description: description.into(),
        ended: !to.is_empty(),
    }
}

fn without_bullet(text: &str) -> &str {
    text.strip_prefix('•').map_or(text, |rest| rest.trim_start_matches(is_js_space))
}

pub fn body_of(language: &str, content: &Json, blocks: &[String]) -> DocBody {
    let parsed = content.as_str().and_then(|s| serde_json::from_str::<Json>(s).ok());
    let mut lines = vec![];
    visit(parsed.as_ref().unwrap_or(content), &mut lines);
    let (mut headline, mut intro, mut careers, mut projects, mut skills) = (vec![], vec![], vec![], vec![], vec![]);
    let mut current = Section::Intro;
    for (heading, text) in &lines {
        if *heading {
            current = section_of(text);
            continue;
        }
        let text = js_trim(without_bullet(text)).to_string();
        if text.is_empty() {
            continue;
        }
        match current {
            Section::Headline => headline.push(text),
            Section::Intro => intro.push(text),
            Section::Careers => careers.push(text),
            Section::Projects => projects.push(text),
            Section::Skills => skills.push(text),
            Section::Skip => {}
        }
    }
    let intro = match intro.join("\n") {
        joined if !joined.is_empty() => joined,
        _ => blocks.iter().filter(|b| !b.is_empty()).cloned().collect::<Vec<_>>().join("\n"),
    };
    DocBody {
        headline: headline.join("\n"),
        intro,
        careers: careers.iter().map(|c| career_of(language, c)).collect(),
        projects: projects.iter().map(|p| project_of(p)).collect(),
        skills: skills
            .iter()
            .flat_map(|line| line.split([',', '·', '\u{3001}']))
            .map(js_trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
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
    fn a_projects_heading_reads_name_and_description_and_careers_keep_their_description() {
        let content = json!({ "type": "doc", "content": [
            line("heading", "경력"),
            line("paragraph", "모노랩 | 개발자 | 2023-03-01 | | 태깅 도입"),
            line("heading", "프로젝트"),
            line("paragraph", "카트메이트 — 장보기 MVP"),
            line("paragraph", "카페 앱"),
        ] });
        let body = body_of("ko", &content, &[]);
        assert_eq!(body.careers[0].description, "태깅 도입");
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
        assert_eq!(body.skills, ["Go", "SQL", "Rust", "TS"]);
        let career = |company: &str, role: &str, period: &str, description: &str, ended| ProfileCareer {
            company: company.into(),
            role: role.into(),
            period: period.into(),
            description: description.into(),
            ended,
        };
        assert_eq!(
            body.careers,
            [
                career("모아페이", "백엔드", "2021년 3월 – 현재", "결제", false),
                career("도토리", "서버", "2019년 1월 – 2021년 2월", "", true),
                career("혼자 한 일", "혼자 한 일", "", "", false),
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
}
