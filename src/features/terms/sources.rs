use exact_runner::Value;

use super::constants::{DEFAULT_KIND, NEWER_VERSION};
use super::utils::{documents, legal_subtitle, newer_documents, operator, structure, Document, TermsArticle, TermsBlock};
use crate::features::auth::newer;
use crate::shapes::{self, ContractValue};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::keep_hangul_words;

fn whole(text: &str) -> String {
    keep_hangul_words(text)
}

fn block_shape(block: &TermsBlock) -> shapes::TermsBlock {
    let shape = |id: &usize, kind: &str| shapes::TermsBlock {
        id: *id as f64,
        kind: kind.into(),
        text: String::new(),
        items: vec![],
        rows: vec![],
    };
    match block {
        TermsBlock::Paragraph { id, text } => shapes::TermsBlock {
            text: whole(text),
            ..shape(id, "paragraph")
        },
        TermsBlock::List { id, items } => shapes::TermsBlock {
            items: items
                .iter()
                .map(|i| shapes::TermsItem {
                    id: i.id as f64,
                    marker: i.marker.clone(),
                    text: whole(&i.text),
                })
                .collect(),
            ..shape(id, "list")
        },
        TermsBlock::Table { id, rows } => shapes::TermsBlock {
            rows: rows
                .iter()
                .map(|r| shapes::TermsRow {
                    id: r.id as f64,
                    name: r.name.clone(),
                    details: r.details.iter().map(|d| whole(d)).collect(),
                })
                .collect(),
            ..shape(id, "table")
        },
    }
}

fn article_shape(article: &TermsArticle) -> shapes::TermsArticle {
    shapes::TermsArticle {
        id: article.id as f64,
        heading: article.heading.clone(),
        blocks: article.blocks.iter().map(block_shape).collect(),
    }
}

fn text_of(kind: &str, doc: &Document) -> shapes::TermsText {
    let s = structure(&doc.blocks);
    shapes::TermsText {
        title: whole(&doc.title),
        effective: whole(&legal_subtitle(kind, &doc.effective, operator())),
        intro: s.intro.iter().map(block_shape).collect(),
        articles: s.articles.iter().map(article_shape).collect(),
    }
}

fn dated(effective_on: &str, version: &str) -> Option<String> {
    let mut parts = effective_on.split('-').map(|part| part.parse::<u32>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let (year, month, day) = (year.to_string(), month.to_string(), day.to_string());
    Some(catalog_text(
        "ko",
        "terms.effective",
        &[("year", &year), ("month", &month), ("day", &day), ("version", version)],
    ))
}

pub fn terms_document(args: &[Value], version: &str, effective_on: Option<&str>) -> Value {
    let kind = args.first().and_then(Value::as_str).unwrap_or_default();
    let all = documents();
    let newest = !version.is_empty() && !newer(NEWER_VERSION, version);
    let doc = newer_documents()
        .iter()
        .find(|d| newest && d.kind == kind)
        .or_else(|| all.iter().find(|d| d.kind == kind))
        .or_else(|| all.iter().find(|d| d.kind == DEFAULT_KIND))
        .expect("the terms of service ship");
    let mut text = text_of(kind, doc);
    let shown = effective_on.filter(|_| version == NEWER_VERSION && newer_documents().iter().any(|d| std::ptr::eq(d, doc)));
    if let Some(line) = shown.and_then(|on| dated(on, version)) {
        text.effective = whole(&legal_subtitle(kind, &line, operator()));
    }
    text.to_value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::utils::constants::WORD_JOINER;

    fn shape(kind: &str) -> shapes::TermsText {
        let all = documents();
        let doc = all
            .iter()
            .find(|d| d.kind == kind)
            .or_else(|| all.iter().find(|d| d.kind == DEFAULT_KIND))
            .unwrap();
        text_of(kind, doc)
    }

    #[test]
    fn an_unknown_kind_reads_the_terms_of_service() {
        assert_eq!(shape("nope").title, shape(DEFAULT_KIND).title);
        assert_eq!(terms_document(&[], "", None), terms_document(&[Value::str(DEFAULT_KIND)], "", None));
    }

    #[test]
    fn body_text_keeps_korean_words_whole_and_headings_stay_as_written() {
        let doc = shape(DEFAULT_KIND);
        let article = &doc.articles[0];
        assert_eq!(article.heading, "제1조 (목적)");
        assert!(article.blocks[0].text.contains(WORD_JOINER));
        assert!(doc.title.contains(WORD_JOINER));
    }

    #[test]
    fn the_subtitle_is_the_effective_line_for_a_business_operator() {
        assert_eq!(
            shape("privacyPolicy").effective,
            keep_hangul_words(&documents().iter().find(|d| d.kind == "privacyPolicy").unwrap().effective)
        );
    }

    fn read(kind: &str, version: &str, effective_on: Option<&str>) -> shapes::TermsText {
        shapes::TermsText::from_value(&terms_document(&[Value::str(kind)], version, effective_on)).expect("terms shape")
    }

    #[test]
    fn the_text_in_the_app_follows_the_version() {
        for version in ["", "1.3"] {
            assert!(read("privacyPolicy", version, None).effective.contains("1.3"), "{version}");
        }
        for version in ["1.4", "1.5"] {
            assert!(read("privacyPolicy", version, None).effective.contains("1.4"), "{version}");
        }
        assert!(read("paidTerms", "1.4", None).effective.contains("1.3"));
    }

    #[test]
    fn a_known_day_is_written_into_the_line_of_the_newer_text() {
        let line = read("privacyConsent", "1.4", Some("2027-01-20")).effective.replace('\u{2060}', "");
        assert!(line.contains("2027년 1월 20일"), "{line}");
        assert!(!read("privacyConsent", "1.4", None).effective.contains("2027"));
    }

    #[test]
    fn both_versions_carry_the_same_titles() {
        for newer in newer_documents() {
            let older = documents().iter().find(|d| d.kind == newer.kind).expect("an earlier text");
            assert_eq!(older.title, newer.title);
        }
        assert_eq!(newer_documents().len(), 4);
    }
}
