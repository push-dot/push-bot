use crate::features::materials::constants::{CONTACT_LINK_KINDS, JOINER, PRESENT, PREVIEW_SUFFIX};
use crate::shared::utils::text::is_js_space;

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewCareer {
    pub company: String,
    pub role: String,
    pub period: String,
    pub bullets: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewProject {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PreviewView {
    pub has: bool,
    pub label: String,
    pub name: String,
    pub contact: String,
    pub intro: String,
    pub careers: Vec<PreviewCareer>,
    pub projects: Vec<PreviewProject>,
    pub skills: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileDraftCareer {
    pub company: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileDraftWire {
    pub display_name: String,
    pub headline: String,
    pub tenure_years: Option<f64>,
    pub intro: String,
    pub careers: Vec<ProfileDraftCareer>,
    pub projects: Vec<PreviewProject>,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewState {
    Ready,
    None,
    Failed,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocPreview {
    pub state: PreviewState,
    pub page_count: f64,
    pub preview: PreviewView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileLink {
    pub kind: String,
    pub url: String,
}

fn ym_dot(ym: &str) -> String {
    ym.replacen('-', ".", 1)
}

pub fn preview_period(started_on: &str, ended_on: Option<&str>) -> String {
    let end = ended_on.filter(|e| !e.is_empty()).map_or(PRESENT.to_string(), ym_dot);
    format!("{} – {end}", ym_dot(started_on))
}

pub fn preview_contact(email: Option<&str>, links: &[String]) -> String {
    email
        .into_iter()
        .chain(links.iter().map(String::as_str))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(JOINER)
}

pub fn preview_of(d: &ProfileDraftWire, contact: &str) -> PreviewView {
    PreviewView {
        has: true,
        label: format!("{}{PREVIEW_SUFFIX}", d.display_name),
        name: d.display_name.clone(),
        contact: contact.into(),
        intro: d.intro.clone(),
        careers: d
            .careers
            .iter()
            .map(|c| PreviewCareer {
                company: c.company.clone(),
                role: c.title.clone(),
                period: preview_period(&c.start, Some(&c.end)),
                bullets: c.description.clone(),
            })
            .collect(),
        projects: d.projects.clone(),
        skills: d.skills.join(JOINER),
    }
}

pub fn preview_reply(state: PreviewState, draft: Option<&ProfileDraftWire>, page_count: f64, contact: &str) -> DocPreview {
    DocPreview {
        state,
        page_count: if state == PreviewState::Ready { page_count } else { 0.0 },
        preview: draft.map(|d| preview_of(d, contact)).unwrap_or_default(),
    }
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

fn bare_url(url: &str) -> &str {
    let url = strip_prefix_ignore_case(url, "https://")
        .or_else(|| strip_prefix_ignore_case(url, "http://"))
        .unwrap_or(url);
    let url = strip_prefix_ignore_case(url, "www.").unwrap_or(url);
    url.trim_end_matches('/')
}

pub fn paper_contact(contact: Option<&str>, links: &[ProfileLink]) -> String {
    let link = CONTACT_LINK_KINDS.iter().find_map(|kind| links.iter().find(|l| l.kind == *kind));
    let contact = contact.map(|c| c.trim_matches(is_js_space)).filter(|c| !c.is_empty());
    preview_contact(contact, &link.map(|l| vec![bare_url(&l.url).to_string()]).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn career(company: &str, title: &str, start: &str, end: &str) -> ProfileDraftCareer {
        ProfileDraftCareer {
            company: company.into(),
            title: title.into(),
            start: start.into(),
            end: end.into(),
            description: "맡은 일".into(),
        }
    }

    #[test]
    fn a_draft_becomes_the_paper_periods_with_dots_an_open_end_is_present_skills_joined() {
        let p = preview_of(
            &ProfileDraftWire {
                display_name: "김서준".into(),
                headline: String::new(),
                tenure_years: Some(3.0),
                intro: "소개".into(),
                careers: vec![career("모아페이", "백엔드", "2021-03", ""), career("도토리", "서버", "2019-01", "2021-02")],
                projects: vec![PreviewProject {
                    name: "카트메이트".into(),
                    description: "장보기 MVP".into(),
                }],
                skills: vec!["Go".into(), "SQL".into()],
            },
            "",
        );
        assert_eq!(p.label, "김서준 서류 미리보기");
        let periods: Vec<&str> = p.careers.iter().map(|c| c.period.as_str()).collect();
        assert_eq!(periods, ["2021.03 – 현재", "2019.01 – 2021.02"]);
        assert_eq!(p.careers[0].bullets, "맡은 일");
        assert_eq!(p.skills, "Go · SQL");
        assert_eq!(
            p.projects,
            [PreviewProject {
                name: "카트메이트".into(),
                description: "장보기 MVP".into()
            }]
        );
        assert!(p.has);
    }

    #[test]
    fn the_paper_contact_is_the_contact_then_one_link_github_first() {
        let link = |kind: &str, url: &str| ProfileLink {
            kind: kind.into(),
            url: url.into(),
        };
        let links = [link("blog", "https://velog.io/@a/"), link("github", "HTTPS://www.github.com/a//")];
        assert_eq!(paper_contact(Some(" a@b.c "), &links), "a@b.c · github.com/a");
        assert_eq!(paper_contact(Some(" "), &links[..1]), "velog.io/@a");
        assert_eq!(paper_contact(None, &[link("other", "x")]), "");
    }

    #[test]
    fn a_preview_counts_pages_only_when_it_is_ready() {
        assert_eq!(preview_reply(PreviewState::Ready, None, 3.0, "").page_count, 3.0);
        let failed = preview_reply(PreviewState::Failed, None, 3.0, "");
        assert_eq!((failed.page_count, failed.preview.has), (0.0, false));
    }
}
