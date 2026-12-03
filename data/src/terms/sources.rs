use exact_runner::Value;

use super::constants::DEFAULT_KIND;
use super::documents::{documents, Document};
use crate::domain::terms::{legal_subtitle, structure, TermsArticle, TermsBlock, LEGAL_OPERATOR};
use crate::domain::text::keep_hangul_words;
use crate::shapes::{self, ContractValue};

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
        title: doc.title.clone(),
        effective: legal_subtitle(kind, &doc.effective, &LEGAL_OPERATOR),
        intro: s.intro.iter().map(block_shape).collect(),
        articles: s.articles.iter().map(article_shape).collect(),
    }
}

pub fn terms_document(args: &[Value]) -> Value {
    let kind = args.first().and_then(Value::as_str).unwrap_or_default();
    let all = documents();
    let doc = all
        .iter()
        .find(|d| d.kind == kind)
        .or_else(|| all.iter().find(|d| d.kind == DEFAULT_KIND))
        .expect("the terms of service ship");
    text_of(kind, doc).to_value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::constants::WORD_JOINER;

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
        assert_eq!(terms_document(&[]), terms_document(&[Value::str(DEFAULT_KIND)]));
    }

    #[test]
    fn body_text_keeps_korean_words_whole_and_headings_stay_as_written() {
        let doc = shape(DEFAULT_KIND);
        let article = &doc.articles[0];
        assert_eq!(article.heading, "제1조 (목적)");
        assert!(article.blocks[0].text.contains(WORD_JOINER));
        assert!(!doc.title.contains(WORD_JOINER));
    }

    #[test]
    fn the_subtitle_is_the_effective_line_for_a_business_operator() {
        assert_eq!(
            shape("privacyPolicy").effective,
            documents().iter().find(|d| d.kind == "privacyPolicy").unwrap().effective
        );
    }
}
