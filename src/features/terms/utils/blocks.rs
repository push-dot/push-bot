use super::table::table_of;
use crate::features::terms::constants::{ARTICLE_PREFIX, BULLET, BULLET_PREFIX};

#[derive(Debug, Clone, PartialEq)]
pub struct TermsItem {
    pub id: usize,
    pub marker: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TermsRow {
    pub id: usize,
    pub name: String,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TermsBlock {
    Paragraph { id: usize, text: String },
    List { id: usize, items: Vec<TermsItem> },
    Table { id: usize, rows: Vec<TermsRow> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TermsArticle {
    pub id: usize,
    pub heading: String,
    pub blocks: Vec<TermsBlock>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Structure {
    pub intro: Vec<TermsBlock>,
    pub articles: Vec<TermsArticle>,
}

fn ordered_text(line: &str) -> Option<&str> {
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    line[digits..].strip_prefix(". ").filter(|_| digits > 0)
}

fn details_of(header: &[String], cells: &[String]) -> Vec<String> {
    let labels = header.get(1..).unwrap_or_default();
    cells
        .iter()
        .skip(1)
        .enumerate()
        .map(|(i, value)| match labels.get(i) {
            Some(label) if labels.len() > 1 => format!("{label}: {value}"),
            _ => value.clone(),
        })
        .collect()
}

fn block_of(text: &str, id: usize) -> TermsBlock {
    if let Some(table) = table_of(text) {
        let rows = table
            .rows
            .iter()
            .enumerate()
            .map(|(id, cells)| TermsRow {
                id,
                name: cells.first().cloned().unwrap_or_default(),
                details: details_of(&table.header, cells),
            })
            .collect();
        return TermsBlock::Table { id, rows };
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let first = lines.first().copied().unwrap_or_default();
    let item = |id: usize, marker: String, text: &str| TermsItem {
        id,
        marker,
        text: text.to_string(),
    };
    if ordered_text(first).is_some() {
        let items = lines
            .iter()
            .enumerate()
            .map(|(i, line)| item(i, format!("{}.", i + 1), ordered_text(line).unwrap_or(line)))
            .collect();
        return TermsBlock::List { id, items };
    }
    if first.starts_with(BULLET_PREFIX) {
        let items = lines
            .iter()
            .enumerate()
            .map(|(i, line)| item(i, BULLET.into(), line.strip_prefix(BULLET_PREFIX).unwrap_or(line)))
            .collect();
        return TermsBlock::List { id, items };
    }
    TermsBlock::Paragraph { id, text: text.to_string() }
}

pub fn structure(texts: &[String]) -> Structure {
    let mut out = Structure::default();
    for (id, text) in texts.iter().enumerate() {
        match text.strip_prefix(ARTICLE_PREFIX) {
            Some(heading) => out.articles.push(TermsArticle {
                id,
                heading: heading.into(),
                blocks: vec![],
            }),
            None => match out.articles.last_mut() {
                Some(article) => article.blocks.push(block_of(text, id)),
                None => out.intro.push(block_of(text, id)),
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::terms::documents;

    fn texts(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn headings_open_articles_and_lists_tables_and_paragraphs_keep_their_kind() {
        let s = structure(&texts(&[
            "머리말",
            "## 제1조",
            "본문",
            "1. 가\n2. 나",
            "- 다\n- 라",
            "| 구분 | 플랜 | 요금 |\n| --- | --- | --- |\n| 개인 | FREE | 무료 |",
        ]));
        assert_eq!(
            s.intro,
            [TermsBlock::Paragraph {
                id: 0, text: "머리말".into()
            }]
        );
        assert_eq!(s.articles.len(), 1);
        let [para, ordered, bullet, table] = &s.articles[0].blocks[..] else {
            panic!("four blocks")
        };
        assert_eq!(para, &TermsBlock::Paragraph { id: 2, text: "본문".into() });
        let TermsBlock::List { items, .. } = ordered else { panic!("a list") };
        assert_eq!(items.iter().map(|i| format!("{} {}", i.marker, i.text)).collect::<Vec<_>>(), ["1. 가", "2. 나"]);
        let TermsBlock::List { items, .. } = bullet else { panic!("a list") };
        assert!(items.iter().all(|i| i.marker == BULLET));
        assert_eq!(
            table,
            &TermsBlock::Table {
                id: 5,
                rows: vec![TermsRow {
                    id: 0,
                    name: "개인".into(),
                    details: vec!["플랜: FREE".into(), "요금: 무료".into()]
                }]
            }
        );
    }

    #[test]
    fn a_two_column_table_keeps_its_value_unlabelled() {
        let s = structure(&texts(&["| 항목 | 내용 |\n| --- | --- |\n| 상호 | 데브 |"]));
        let TermsBlock::Table { rows, .. } = &s.intro[0] else { panic!("a table") };
        assert_eq!(rows[0].details, ["데브"]);
    }

    #[test]
    fn every_shipped_document_keeps_all_of_its_text() {
        for doc in documents() {
            let s = structure(&doc.blocks);
            let count = s.intro.len() + s.articles.iter().map(|a| 1 + a.blocks.len()).sum::<usize>();
            assert_eq!(count, doc.blocks.len());
        }
    }
}
