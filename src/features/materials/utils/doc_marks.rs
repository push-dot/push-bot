use super::doc_body::DocLine;
use crate::features::chat::{keep_block_words, parts_of, split_bot_text, Block, BlockKind};
use crate::shared::utils::text::js_trim;

pub fn is_rule(line: &str) -> bool {
    let marks: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && ['-', '*', '_'].iter().any(|&mark| marks.chars().all(|c| c == mark))
}

pub fn without_rules(text: &str) -> String {
    text.split('\n').filter(|line| !is_rule(line)).collect::<Vec<_>>().join("\n")
}

pub fn unwrapped(line: &str) -> &str {
    line.strip_prefix("**")
        .and_then(|rest| rest.strip_suffix("**"))
        .filter(|inner| !inner.contains("**"))
        .unwrap_or(line)
}

fn joined(parts: &str) -> String {
    parts_of(parts).iter().map(|p| p.text.as_str()).collect()
}

pub fn plain_text(text: &str) -> String {
    match split_bot_text(text).as_slice() {
        [b] if matches!(b.kind, BlockKind::Heading | BlockKind::List | BlockKind::Bullets | BlockKind::Sub) && b.lines.len() == 1 => {
            b.lines[0].parts.iter().map(|p| p.text.as_str()).collect()
        }
        _ => joined(text),
    }
}

pub fn marked_blocks(text: &str) -> Vec<Block> {
    if text.starts_with("```") && !text.contains('\n') {
        return vec![];
    }
    let blocks = split_bot_text(text);
    let as_typed = match blocks.as_slice() {
        [] => true,
        [b] if b.kind == BlockKind::Paragraph && b.lines.len() == 1 => {
            let parts = &b.lines[0].parts;
            parts.iter().all(|p| !p.bold && !p.italic && !p.code && p.route.is_empty())
        }
        _ => false,
    };
    if as_typed {
        return vec![];
    }
    blocks.iter().map(keep_block_words).collect()
}

fn is_row(line: &str) -> bool {
    let t = js_trim(line);
    t.len() >= 2 && t.starts_with('|') && t.ends_with('|')
}

fn span(lines: &[DocLine]) -> usize {
    let text = |at: usize| js_trim(&lines[at].text);
    if text(0).starts_with("```") {
        return (1..lines.len()).find(|&at| text(at) == "```").map_or(1, |at| at + 1);
    }
    let table = lines.len() > 1
        && is_row(text(0))
        && split_bot_text(&format!("{}\n{}", text(0), text(1)))
            .first()
            .is_some_and(|b| b.kind == BlockKind::Table);
    if table {
        return lines.iter().position(|l| !is_row(&l.text)).unwrap_or(lines.len());
    }
    1
}

pub fn grouped(lines: Vec<DocLine>) -> Vec<DocLine> {
    let mut out = vec![];
    let mut at = 0;
    while at < lines.len() {
        let taken = span(&lines[at..]);
        if taken > 1 || !is_rule(&lines[at].text) {
            out.push(DocLine {
                id: out.len().to_string(),
                text: lines[at..at + taken].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"),
            });
        }
        at += taken;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::materials::numbered;

    fn texts(lines: &[&str]) -> Vec<String> {
        grouped(numbered(lines.iter().map(|l| l.to_string()))).into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn a_rule_is_left_out_and_nothing_else_is() {
        for rule in ["---", "***", "___", "- - -"] {
            assert!(is_rule(rule), "{rule}");
        }
        for text in ["--", "-", "**", "a---", "--- a", "2021 - 2023", "-*-"] {
            assert!(!is_rule(text), "{text}");
        }
        assert_eq!(texts(&["가", "---", "나"]), ["가", "나"]);
        assert_eq!(without_rules("가\n___\n나"), "가\n나");
    }

    #[test]
    fn the_lines_of_a_table_and_of_a_closed_fence_stay_together() {
        assert_eq!(
            texts(&["| a | b |", "| --- | --- |", "| 1 | 2 |", "뒤"]),
            ["| a | b |\n| --- | --- |\n| 1 | 2 |", "뒤"]
        );
        assert_eq!(texts(&["```", "---", "```"]), ["```\n---\n```"]);
        assert_eq!(texts(&["| 혼자 |", "```sh", "뒤"]), ["| 혼자 |", "```sh", "뒤"]);
    }

    #[test]
    fn only_a_marked_line_is_drawn_as_blocks() {
        for typed in [
            "2023.03 ~ 재직 중",
            "a * b_c",
            "**열기만",
            "https 없이 a_b.com/x_y",
            "#1 팀",
            "```sh",
            "2023. 3. 입사",
        ] {
            assert!(marked_blocks(typed).is_empty(), "{typed}");
        }
        for marked in [
            "**굵게** 뒤",
            "`코드`",
            "[링크](https://a.dev/x_y)",
            "https://a.dev/x_y",
            "### 소제목",
            "- 하나",
            "1. 하나",
        ] {
            assert!(!marked_blocks(marked).is_empty(), "{marked}");
        }
    }

    #[test]
    fn a_one_line_field_loses_its_marks_and_keeps_its_words() {
        assert_eq!(plain_text("**2023.03 ~ 재직 중**"), "2023.03 ~ 재직 중");
        assert_eq!(plain_text("- **결제** 개발"), "결제 개발");
        assert_eq!(plain_text("### 학력"), "학력");
        assert_eq!(plain_text("1. 첫째"), "1. 첫째");
        assert_eq!(plain_text("a * b_c ~ d"), "a * b_c ~ d");
        assert_eq!(unwrapped("**가 | 나**"), "가 | 나");
        assert_eq!(unwrapped("**가** | **나**"), "**가** | **나**");
    }
}
