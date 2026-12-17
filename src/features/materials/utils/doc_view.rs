use url::Url;

use super::doc_body::{DocBody, ProfileCareer, ProfileProject};
use super::doc_copy::delete_doc_body;
use crate::features::materials::constants::{JOB_LABELS, JOINER, NEWCOMER};
use crate::shared::utils::names::display_name;

#[derive(Debug, Clone, PartialEq)]
pub struct DocWho {
    pub name: String,
    pub avatar: String,
    pub job_line: String,
}

pub use crate::shared::utils::links::PostingLinks;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DocView {
    pub found: bool,
    pub kind: String,
    pub id: String,
    pub title: String,
    pub file_name: String,
    pub delete_body: String,
    pub has_posting: bool,
    pub posting_app: String,
    pub posting_web: String,
    pub making: bool,
    pub make_failed: bool,
    pub name: String,
    pub avatar: String,
    pub job_line: String,
    pub headline: String,
    pub intro: String,
    pub careers: Vec<ProfileCareer>,
    pub projects: Vec<ProfileProject>,
    pub skills: Vec<String>,
    pub is_copy: bool,
}

pub fn job_tenure_line(category: Option<&str>, years: Option<f64>) -> String {
    let job = JOB_LABELS.iter().find(|(key, _)| Some(*key) == category).map_or("", |(_, label)| *label);
    let tenure = match years {
        None => String::new(),
        Some(y) if y <= 0.0 => NEWCOMER.into(),
        Some(y) => format!("{y}년차"),
    };
    [job.to_string(), tenure].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(JOINER)
}

pub fn avatar_src(url: Option<&str>, api_base: &str) -> String {
    let Some(url) = url.filter(|u| !u.is_empty()) else { return String::new() };
    let Ok(base) = Url::parse(api_base) else { return String::new() };
    match base.join(url) {
        Ok(resolved) if matches!(resolved.scheme(), "http" | "https") && resolved.origin() == base.origin() => resolved.to_string(),
        _ => String::new(),
    }
}

pub fn missing_doc(kind: &str, id: &str) -> DocView {
    DocView {
        kind: kind.into(),
        id: id.into(),
        ..DocView::default()
    }
}

pub fn file_view(id: &str, file_name: &str) -> DocView {
    DocView {
        found: true,
        kind: "file".into(),
        id: id.into(),
        title: display_name(file_name).into(),
        file_name: file_name.into(),
        delete_body: delete_doc_body(file_name),
        ..DocView::default()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn document_view(
    id: &str,
    title: &str,
    has_posting: bool,
    is_copy: bool,
    posting: Option<&PostingLinks>,
    making: bool,
    make_failed: bool,
    who: &DocWho,
    body: &DocBody,
) -> DocView {
    DocView {
        found: true,
        kind: "document".into(),
        id: id.into(),
        title: title.into(),
        file_name: title.into(),
        delete_body: delete_doc_body(title),
        has_posting,
        posting_app: posting.map(|p| p.app.clone()).unwrap_or_default(),
        posting_web: posting.map(|p| p.web.clone()).unwrap_or_default(),
        making,
        make_failed,
        name: who.name.clone(),
        avatar: who.avatar.clone(),
        job_line: who.job_line.clone(),
        headline: body.headline.clone(),
        intro: body.intro.clone(),
        careers: body.careers.clone(),
        projects: body.projects.clone(),
        skills: body.skills.clone(),
        is_copy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_and_years_make_the_badge_either_alone_none_when_unknown() {
        assert_eq!(job_tenure_line(Some("dev"), Some(3.0)), "개발 · 3년차");
        assert_eq!(job_tenure_line(Some("design"), Some(0.0)), "디자인 · 신입");
        assert_eq!(job_tenure_line(None, Some(5.0)), "5년차");
        assert_eq!(job_tenure_line(Some("dev"), None), "개발");
        assert_eq!(job_tenure_line(None, None), "");
    }

    #[test]
    fn a_picture_loads_from_the_api_origin_only() {
        let base = "https://api.test/api/v1/";
        assert_eq!(avatar_src(Some("/files/a.png"), base), "https://api.test/files/a.png");
        assert_eq!(avatar_src(Some("https://api.test/x.png"), base), "https://api.test/x.png");
        assert_eq!(avatar_src(Some("https://evil.test/x.png"), base), "");
        assert_eq!(avatar_src(Some("javascript:alert(1)"), base), "");
        assert_eq!(avatar_src(None, base), "");
    }

    #[test]
    fn a_file_shows_its_name_without_the_extension_and_shares_it_whole() {
        let v = file_view("f1", "이력서.pdf");
        assert_eq!((v.title.as_str(), v.file_name.as_str(), v.found), ("이력서", "이력서.pdf", true));
        assert_eq!(
            missing_doc("document", "d9"),
            DocView {
                kind: "document".into(),
                id: "d9".into(),
                ..DocView::default()
            }
        );
    }
}
