use std::sync::Arc;

use super::bot_text::{keep_line_words, Block, Line, Part, TableRow};
use super::thread::{ChatRow, RowKind};
use crate::shared::utils::constants::WORD_JOINER;
use crate::shared::utils::text::is_js_space;

pub const MARK_NONE: u8 = 0;
pub const MARK_HIT: u8 = 1;
pub const MARK_CURRENT: u8 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub hit: bool,
}

fn canonical(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) if !(c as u32 >= 128 && (u as u32) < 128) => u,
        _ => c,
    }
}

fn same(a: char, b: char) -> bool {
    canonical(a) == canonical(b)
}

fn match_at(text: &[char], at: usize, query: &[char]) -> Option<usize> {
    let mut i = at;
    for (n, q) in query.iter().enumerate() {
        if n > 0 {
            while text.get(i) == Some(&WORD_JOINER) && !same(WORD_JOINER, *q) {
                i += 1;
            }
        }
        if !text.get(i).is_some_and(|c| same(*c, *q)) {
            return None;
        }
        i += 1;
    }
    Some(i)
}

pub fn split_marks(text: &str, query: &str) -> Vec<Piece> {
    let q: Vec<char> = query.trim_matches(is_js_space).chars().collect();
    if q.is_empty() {
        return vec![Piece { text: text.into(), hit: false }];
    }
    let chars: Vec<char> = text.chars().collect();
    let mut pieces = vec![];
    let (mut from, mut at) = (0, 0);
    while at < chars.len() {
        match match_at(&chars, at, &q) {
            Some(end) => {
                pieces.push(Piece {
                    text: chars[from..at].iter().collect(),
                    hit: false,
                });
                pieces.push(Piece {
                    text: chars[at..end].iter().collect(),
                    hit: true,
                });
                from = end;
                at = end;
            }
            None => at += 1,
        }
    }
    pieces.push(Piece {
        text: chars[from..].iter().collect(),
        hit: false,
    });
    pieces.retain(|p| !p.text.is_empty());
    pieces
}

pub fn hit_ordinal(message_ids: &[String], index: usize) -> usize {
    let Some(id) = message_ids.get(index) else { return 0 };
    let total = message_ids.iter().filter(|m| *m == id).count();
    let rank = message_ids[..index].iter().filter(|m| *m == id).count();
    total - 1 - rank
}

fn mark_part(part: &Part, query: &str, current: i64, next: &mut i64) -> Vec<Part> {
    split_marks(&part.text, query)
        .into_iter()
        .map(|piece| {
            let mark = if !piece.hit {
                MARK_NONE
            } else {
                let mark = if *next == current { MARK_CURRENT } else { MARK_HIT };
                *next += 1;
                mark
            };
            Part {
                text: piece.text,
                mark,
                ..part.clone()
            }
        })
        .collect()
}

fn mark_line(line: &Line, query: &str, current: i64, next: &mut i64) -> Line {
    Line {
        parts: line.parts.iter().flat_map(|p| mark_part(p, query, current, next)).collect(),
        depth: line.depth,
    }
}

fn mark_block(block: &Block, query: &str, current: i64, next: &mut i64) -> Block {
    let lines = block.lines.iter().map(|l| mark_line(l, query, current, next)).collect();
    let rows = block
        .rows
        .iter()
        .map(|r| TableRow {
            cells: r.cells.iter().map(|c| mark_line(c, query, current, next)).collect(),
        })
        .collect();
    Block { lines, rows, ..block.clone() }
}

pub fn mark_row(row: &ChatRow, query: &str, current: i64) -> ChatRow {
    let mut next = 0;
    match row.kind {
        RowKind::User | RowKind::Failed => {
            let line = Line {
                parts: vec![Part {
                    text: row.text.clone(),
                    bold: false,
                    italic: false,
                    route: String::new(),
                    mark: MARK_NONE,
                    code: false,
                }],
                depth: 0,
            };
            ChatRow {
                marked: keep_line_words(&mark_line(&line, query, current, &mut next)),
                ..row.clone()
            }
        }
        RowKind::Bot if row.paragraphs.is_empty() => ChatRow {
            blocks: Arc::new(row.blocks.iter().map(|b| mark_block(b, query, current, &mut next)).collect()),
            ..row.clone()
        },
        RowKind::Bot => ChatRow {
            paragraphs: Arc::new(
                row.paragraphs
                    .iter()
                    .map(|p| p.iter().map(|b| mark_block(b, query, current, &mut next)).collect())
                    .collect(),
            ),
            ..row.clone()
        },
        _ => row.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::chat::split_bot_text;

    fn piece(text: &str, hit: bool) -> Piece {
        Piece { text: text.into(), hit }
    }

    #[test]
    fn a_query_splits_a_text_into_plain_and_hit_pieces_case_blind_and_word_joiner_tolerant() {
        assert_eq!(
            split_marks("Push 앱의 push", "push"),
            [piece("Push", true), piece(" 앱의 ", false), piece("push", true)]
        );
        assert_eq!(split_marks("토\u{2060}스 공고", "토스"), [piece("토\u{2060}스", true), piece(" 공고", false)]);
        assert_eq!(split_marks("a.b", "a.b"), [piece("a.b", true)]);
        assert_eq!(split_marks("그대로", "  "), [piece("그대로", false)]);
        assert_eq!(split_marks("ſ ı", "s"), [piece("ſ ı", false)]);
        assert_eq!(split_marks("ſ ı", "i"), [piece("ſ ı", false)]);
        assert_eq!(split_marks("Ä", "ä"), [piece("Ä", true)]);
    }

    #[test]
    fn the_matches_of_a_message_are_numbered_in_reading_order_from_the_server_list_newest_first() {
        let ids: Vec<String> = ["m2", "m1", "m1", "m1"].map(String::from).into();
        assert_eq!([0, 1, 2, 3].map(|i| hit_ordinal(&ids, i)), [0, 2, 1, 0]);
    }

    #[test]
    fn a_bot_row_marks_hits_across_bold_link_and_table_runs_and_numbers_the_current_one_in_order() {
        let row = ChatRow {
            blocks: Arc::new(split_bot_text("**토스** 공고와 [토스 링크](/x)\n\n| 회사 |\n| --- |\n| 토스 |")),
            ..ChatRow::new("r", RowKind::Bot)
        };
        let marked = mark_row(&row, "토스", 2);
        let marks: Vec<u8> = marked
            .blocks
            .iter()
            .flat_map(|b| b.lines.iter().chain(b.rows.iter().flat_map(|r| &r.cells)))
            .flat_map(|l| l.parts.iter().filter(|p| p.mark > 0).map(|p| p.mark))
            .collect();
        assert_eq!(marks, [1, 1, 2]);
        let notice = ChatRow {
            kind: RowKind::Notice,
            ..row.clone()
        };
        assert_eq!(mark_row(&notice, "토스", 0), notice);
    }
}
