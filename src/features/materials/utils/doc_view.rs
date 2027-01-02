use url::Url;

use super::doc_body::{numbered, DocBody, DocLine, DocSection, ProfileCareer, ProfileProject};
use super::doc_copy::delete_doc_body;
use crate::features::materials::constants::JOINER;
use crate::shared::utils::catalog::catalog_text;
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
    pub doc_kind: String,
    pub kind_label: String,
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
    pub headline: Vec<DocLine>,
    pub intro: String,
    pub careers: Vec<ProfileCareer>,
    pub projects: Vec<ProfileProject>,
    pub skills: Vec<DocLine>,
    pub sections: Vec<DocSection>,
    pub is_copy: bool,
}

fn job_label(language: &str, category: Option<&str>) -> String {
    match category {
        Some("dev") => catalog_text(language, "materials.job.dev", &[]),
        Some("data") => catalog_text(language, "materials.job.data", &[]),
        Some("design") => catalog_text(language, "materials.job.design", &[]),
        Some("plan") => catalog_text(language, "materials.job.plan", &[]),
        Some("marketing") => catalog_text(language, "materials.job.marketing", &[]),
        Some("sales") => catalog_text(language, "materials.job.sales", &[]),
        Some("hr") => catalog_text(language, "materials.job.hr", &[]),
        Some("ops") => catalog_text(language, "materials.job.ops", &[]),
        _ => String::new(),
    }
}

pub fn job_tenure_line(language: &str, category: Option<&str>, years: Option<f64>) -> String {
    let job = job_label(language, category);
    let tenure = match years {
        None => String::new(),
        Some(y) if y <= 0.0 => catalog_text(language, "materials.career.newcomer", &[]),
        Some(y) => {
            let years = y.to_string();
            let key = if years == "1" { "materials.job.tenureOne" } else { "materials.job.tenure" };
            catalog_text(language, key, &[("years", &years)])
        }
    };
    [job, tenure].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(JOINER)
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

pub fn file_view(language: &str, id: &str, file_name: &str) -> DocView {
    DocView {
        found: true,
        kind: "file".into(),
        id: id.into(),
        title: display_name(file_name).into(),
        file_name: file_name.into(),
        delete_body: delete_doc_body(language, file_name),
        ..DocView::default()
    }
}

pub fn kind_label(language: &str, doc_kind: &str) -> Option<String> {
    let key = match doc_kind {
        "RESUME" => "materials.docKind.resume",
        "PORTFOLIO" => "materials.docKind.portfolio",
        "COVER_LETTER" => "materials.docKind.coverLetter",
        "CAREER_STATEMENT" => "materials.docKind.careerStatement",
        _ => return None,
    };
    Some(catalog_text(language, key, &[]))
}

pub struct DocFacts<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub doc_kind: &'a str,
    pub has_posting: bool,
    pub is_copy: bool,
    pub posting: Option<&'a PostingLinks>,
    pub making: bool,
    pub make_failed: bool,
}

pub fn document_view(language: &str, facts: DocFacts, who: &DocWho, body: &DocBody) -> DocView {
    let DocFacts {
        id,
        title,
        doc_kind,
        has_posting,
        is_copy,
        posting,
        making,
        make_failed,
    } = facts;
    DocView {
        found: true,
        kind: "document".into(),
        id: id.into(),
        title: title.into(),
        doc_kind: doc_kind.into(),
        kind_label: kind_label(language, doc_kind).unwrap_or_default(),
        file_name: title.into(),
        delete_body: delete_doc_body(language, title),
        has_posting,
        posting_app: posting.map(|p| p.app.clone()).unwrap_or_default(),
        posting_web: posting.map(|p| p.web.clone()).unwrap_or_default(),
        making,
        make_failed,
        name: who.name.clone(),
        avatar: who.avatar.clone(),
        job_line: who.job_line.clone(),
        headline: numbered(body.headline.split('\n').filter(|l| !l.is_empty()).map(str::to_string)),
        intro: body.intro.clone(),
        careers: body.careers.clone(),
        projects: body.projects.clone(),
        skills: body.skills.clone(),
        sections: body.sections.clone(),
        is_copy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_and_years_make_the_badge_either_alone_none_when_unknown() {
        assert_eq!(job_tenure_line("ko", Some("dev"), Some(3.0)), "개발 · 3년차");
        assert_eq!(job_tenure_line("ko", Some("design"), Some(0.0)), "디자인 · 신입");
        assert_eq!(job_tenure_line("ko", None, Some(5.0)), "5년차");
        assert_eq!(job_tenure_line("ko", Some("dev"), None), "개발");
        assert_eq!(job_tenure_line("ko", None, None), "");
        assert_eq!(job_tenure_line("ko", None, Some(1.0)), "1년차");
        assert_eq!(job_tenure_line("en", None, Some(1.0)), "1 yr");
        assert_eq!(job_tenure_line("en", None, Some(3.0)), "3 yrs");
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
        let v = file_view("ko", "f1", "이력서.pdf");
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
