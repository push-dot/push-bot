use super::bot_text::without_bold_marks;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::text::is_js_space;
use std::collections::HashSet;

const UNITS: [&str; 15] = ["ms", "%", "배", "건", "명", "원", "초", "분", "시간", "개월", "일", "년", "회", "만", "억"];
const SECTION_MARK: &str = "## ";
const TITLE_MARK: &str = "# ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewSign {
    Plus,
    Minus,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewKind {
    Title,
    Headline,
    Section,
    Role,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewLine {
    pub sign: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewPart {
    pub text: String,
    pub strong: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRow {
    pub kind: ReviewKind,
    pub sign: ReviewSign,
    pub parts: Vec<ReviewPart>,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRowView {
    pub row: ReviewRow,
    pub key: String,
    pub text: String,
    pub pull: bool,
    pub label: String,
}

fn skip_ws(s: &str) -> &str {
    s.trim_start_matches(is_js_space)
}

fn opt_ws(s: &str) -> &str {
    match s.chars().next() {
        Some(c) if is_js_space(c) => &s[c.len_utf8()..],
        _ => s,
    }
}

fn digits(s: &str, n: usize) -> Option<&str> {
    let head = s.get(..n)?;
    head.bytes().all(|b| b.is_ascii_digit()).then(|| &s[n..])
}

fn year_month(s: &str) -> Option<&str> {
    digits(digits(s, 4)?.strip_prefix('.')?, 2)
}

fn is_date_range(s: &str) -> bool {
    let Some(rest) = year_month(s) else { return false };
    let rest = skip_ws(rest);
    let Some(rest) = rest.strip_prefix(['–', '-']) else { return false };
    let rest = skip_ws(rest);
    rest == "현재" || rest == "Present" || year_month(rest) == Some("")
}

fn date_range(body: &str) -> Option<(&str, &str)> {
    for (k, _) in body.char_indices().chain([(body.len(), ' ')]) {
        let prefix = &body[..k];
        if prefix.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
            return None;
        }
        let rest = body[k..].trim_start_matches(|c: char| is_js_space(c) || c == '·' || c == '|');
        if is_date_range(rest) {
            return Some((prefix, rest));
        }
    }
    None
}

fn unit_len(s: &str) -> usize {
    UNITS.iter().find(|u| s.starts_with(*u)).map_or(0, |u| u.len())
}

fn number_len(s: &str) -> Option<usize> {
    if !s.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let body = 1 + s[1..].len() - s[1..].trim_start_matches(|c: char| c.is_ascii_digit() || c == ',' || c == '.').len();
    let after = opt_ws(&s[body..]);
    let spaced = s.len() - body - after.len();
    Some(body + spaced + unit_len(after))
}

fn changed_number_len(s: &str) -> Option<usize> {
    let first = number_len(s)?;
    let arrow = opt_ws(&s[first..]);
    let Some(after) = arrow.strip_prefix('→') else { return Some(first) };
    let after = opt_ws(after);
    match number_len(after) {
        Some(second) => Some(s.len() - after.len() + second),
        None => Some(first),
    }
}

fn ends_in_unit(s: &str) -> bool {
    UNITS.iter().any(|u| s.ends_with(u))
}

fn word_spans(text: &str) -> Vec<(usize, &str)> {
    let mut spans = vec![];
    let mut start = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        let in_word = i < text.len() && !is_js_space(c) && c != '·';
        match (in_word, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                spans.push((s, &text[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    spans
}

fn words(text: &str) -> Vec<&str> {
    word_spans(text).into_iter().map(|(_, w)| w).collect()
}

fn lcs_length(a: &[&str], b: &[&str]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for x in a {
        let mut diag = 0;
        for j in 1..=b.len() {
            let up = row[j];
            row[j] = if *x == b[j - 1] { diag + 1 } else { up.max(row[j - 1]) };
            diag = up;
        }
    }
    row[b.len()]
}

fn moved_words<'a>(text: &'a str, before: &str) -> HashSet<&'a str> {
    let now = words(text);
    let old = words(before);
    let common = lcs_length(&old, &now);
    if common * 2 < now.len().min(old.len()) {
        return HashSet::new();
    }
    now.iter()
        .copied()
        .filter(|w| {
            let old_without: Vec<&str> = old.iter().copied().filter(|o| o != w).collect();
            let now_without: Vec<&str> = now.iter().copied().filter(|n| n != w).collect();
            old.contains(w) && lcs_length(&old_without, &now_without) == common
        })
        .collect()
}

fn part(text: &str, strong: bool) -> ReviewPart {
    ReviewPart { text: text.into(), strong }
}

pub fn strong_parts(text: &str, before: Option<&str>) -> Vec<ReviewPart> {
    let Some(before) = before.filter(|b| !b.is_empty()) else {
        return vec![part(text, false)];
    };
    let mut marks: Vec<(usize, usize)> = vec![];
    let mut at = 0;
    while at < text.len() {
        let Some(len) = changed_number_len(&text[at..]) else {
            at += text[at..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let shown = text[at..at + len].trim_end_matches(is_js_space);
        let prev = text[..at].chars().next_back();
        let moved = shown.contains('→') || ends_in_unit(shown);
        let glued = prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '.');
        if moved && !glued && !before.contains(shown) {
            marks.push((at, at + shown.len()));
        }
        at += len;
    }
    let moved = moved_words(text, before);
    for (start, word) in word_spans(text) {
        if moved.contains(word) {
            marks.push((start, start + word.len()));
        }
    }
    marks.sort_by_key(|(start, _)| *start);
    let mut parts = vec![];
    let mut at = 0;
    for (start, end) in marks {
        if start < at {
            continue;
        }
        if start > at {
            parts.push(part(&text[at..start], false));
        }
        parts.push(part(&text[start..end], true));
        at = end;
    }
    if at < text.len() {
        parts.push(part(&text[at..], false));
    }
    if parts.is_empty() {
        vec![part(text, false)]
    } else {
        parts
    }
}

fn sign_of(sign: &str) -> ReviewSign {
    match sign {
        "~" | "+" => ReviewSign::Plus,
        "-" => ReviewSign::Minus,
        _ => ReviewSign::None,
    }
}

fn text_of(row: &ReviewRow) -> String {
    row.parts.iter().map(|p| p.text.as_str()).collect()
}

fn plain(kind: ReviewKind, sign: ReviewSign, text: &str, date: &str) -> ReviewRow {
    ReviewRow {
        kind,
        sign,
        parts: vec![part(text, false)],
        date: date.into(),
    }
}

fn removed_before(rows: &[ReviewRow], i: usize) -> String {
    let mut at = i;
    while at > 0 && rows[at - 1].sign == ReviewSign::Plus {
        at -= 1;
    }
    let mut removed = vec![];
    while at > 0 && rows[at - 1].sign == ReviewSign::Minus {
        at -= 1;
        removed.insert(0, text_of(&rows[at]));
    }
    removed.join(" ")
}

fn without_bullet(text: &str) -> &str {
    let Some(rest) = text.strip_prefix(['-', '•']) else { return text };
    let body = skip_ws(rest);
    if body.len() < rest.len() {
        body
    } else {
        text
    }
}

pub fn review_rows(lines: &[ReviewLine]) -> Vec<ReviewRow> {
    let mut rows: Vec<ReviewRow> = vec![];
    for line in lines {
        let sign = sign_of(&line.sign);
        for raw in line.text.split('\n') {
            let text = without_bold_marks(raw.trim_matches(is_js_space));
            if text.is_empty() {
                continue;
            }
            let prev_title = rows.last().is_some_and(|r| r.kind == ReviewKind::Title);
            let row = if let Some(section) = text.strip_prefix(SECTION_MARK) {
                plain(ReviewKind::Section, sign, section.trim_matches(is_js_space), "")
            } else if let Some(title) = text.strip_prefix(TITLE_MARK) {
                plain(ReviewKind::Title, sign, title.trim_matches(is_js_space), "")
            } else {
                let body = without_bullet(&text);
                match date_range(body) {
                    Some((role, date)) if !role.is_empty() => plain(ReviewKind::Role, sign, role, date),
                    _ if prev_title && sign == ReviewSign::None => plain(ReviewKind::Headline, sign, body, ""),
                    _ => plain(ReviewKind::Text, sign, body, ""),
                }
            };
            rows.push(row);
        }
    }
    (0..rows.len())
        .map(|i| {
            let row = &rows[i];
            if row.kind == ReviewKind::Text && row.sign == ReviewSign::Plus {
                let before = removed_before(&rows, i);
                ReviewRow {
                    parts: strong_parts(&text_of(row), Some(&before)),
                    ..row.clone()
                }
            } else {
                row.clone()
            }
        })
        .collect()
}

pub fn review_view(language: &str, lines: &[ReviewLine]) -> Vec<ReviewRowView> {
    let rows = review_rows(lines);
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let text = text_of(row);
            let label = match row.sign {
                ReviewSign::None => String::new(),
                sign => {
                    let words: Vec<&str> = [text.as_str(), row.date.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
                    let marker = if sign == ReviewSign::Plus {
                        catalog_text(language, "chat.review.added", &[])
                    } else {
                        catalog_text(language, "chat.review.removed", &[])
                    };
                    format!("{marker}, {}", words.join(" "))
                }
            };
            ReviewRowView {
                key: i.to_string(),
                pull: row.sign == ReviewSign::Plus && i > 0 && rows[i - 1].sign == ReviewSign::Minus,
                text,
                label,
                row: row.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strong(parts: &[ReviewPart]) -> Vec<String> {
        parts.iter().filter(|p| p.strong).map(|p| p.text.clone()).collect()
    }

    fn line(sign: &str, text: &str) -> ReviewLine {
        ReviewLine {
            sign: sign.into(),
            text: text.into(),
        }
    }

    #[test]
    fn bolds_a_number_that_is_new_or_moved_against_the_removed_line_not_digits_inside_a_word() {
        assert_eq!(
            strong(&strong_parts(
                "결제 승인 API 재설계, p95 320ms → 140ms",
                Some("결제 승인 API와 정산 배치를 맡고 있어요.")
            )),
            ["320ms → 140ms"]
        );
        assert_eq!(
            strong_parts("승인 성공률 99.98%를 지켰어요", Some("장애 없는 결제를 만드는 데 집중해 왔어요.")),
            [part("승인 성공률 ", false), part("99.98%", true), part("를 지켰어요", false)]
        );
        assert!(strong(&strong_parts("p95 응답, 3가지 방식", Some("응답 방식"))).is_empty());
    }

    #[test]
    fn leaves_a_number_the_removed_line_had_and_bolds_nothing_without_one() {
        assert_eq!(strong(&strong_parts("3년간 운영, 실패율 2.1% → 0.3%", Some("3년간 운영"))), ["2.1% → 0.3%"]);
        assert!(strong(&strong_parts("결제 승인 p95 320ms → 140ms", None)).is_empty());
    }

    #[test]
    fn bolds_the_word_a_reorder_moved_not_words_two_unrelated_sentences_share() {
        assert_eq!(
            strong(&strong_parts(
                "Kafka · Kotlin · Spring Boot · MySQL",
                Some("Java · Spring Boot · MySQL · Kafka")
            )),
            ["Kafka"]
        );
        assert!(strong(&strong_parts(
            "피크 트래픽에서도 결제 승인 성공률을 지켰어요.",
            Some("트래픽이 몰리는 기간에도 결제 장애를 줄였어요.")
        ))
        .is_empty());
    }

    fn document() -> Vec<ReviewRow> {
        review_rows(&[
            line("", "# 김서준\n결제 시스템을 만드는 백엔드 개발자 · 4년차"),
            line("", "## 경력"),
            line("", "모아페이 · 백엔드 엔지니어 · 2022.03 – 현재"),
            line("-", "결제 승인 API와 정산 배치를 맡고 있어요."),
            line("+", "- 결제 승인 API 재설계, p95 320ms → 140ms\n- 정산 배치 장애 대응, 실패율 2.1% → 0.3%"),
            line("~", "Kafka 기반 결제 이벤트 파이프라인 구축"),
            line("+", "- 모아페이 · 백엔드 엔지니어 · 2022.03 – 현재"),
        ])
    }

    #[test]
    fn a_masked_number_keeps_its_stars_while_bold_marks_go() {
        let rows = review_rows(&[line("+", "**번호** 900101-1****** 와 11-**-******-**")]);
        assert_eq!(text_of(&rows[0]), "번호 900101-1****** 와 11-**-******-**");
    }

    #[test]
    fn reads_the_markdown_lines_of_the_whole_document_a_role_with_its_dates() {
        let rows = document();
        use ReviewKind::*;
        assert_eq!(
            rows.iter().map(|r| r.kind).collect::<Vec<_>>(),
            [Title, Headline, Section, Role, Text, Text, Text, Text, Role]
        );
        assert_eq!(text_of(&rows[0]), "김서준");
        assert_eq!(rows[3].date, "2022.03 – 현재");
        assert_eq!(text_of(&rows[3]), "모아페이 · 백엔드 엔지니어");
    }

    #[test]
    fn keeps_each_changed_line_with_its_sign_a_moved_line_as_an_added_one() {
        let rows = document();
        use ReviewSign::*;
        assert_eq!(rows[4..8].iter().map(|r| r.sign).collect::<Vec<_>>(), [Minus, Plus, Plus, Plus]);
        assert_eq!(strong(&rows[5].parts), ["320ms → 140ms"]);
        assert_eq!((rows[8].kind, rows[8].sign, rows[8].date.as_str()), (ReviewKind::Role, Plus, "2022.03 – 현재"));
    }

    #[test]
    fn the_view_tucks_an_added_line_under_the_removed_one_and_labels_changed_lines() {
        let view = review_view("ko", &[line("-", "결제 API 개발"), line("+", "결제 승인 API 재설계\nKafka 파이프라인")]);
        let got: Vec<(ReviewSign, &str, bool)> = view.iter().map(|r| (r.row.sign, r.text.as_str(), r.pull)).collect();
        assert_eq!(
            got,
            [
                (ReviewSign::Minus, "결제 API 개발", false),
                (ReviewSign::Plus, "결제 승인 API 재설계", true),
                (ReviewSign::Plus, "Kafka 파이프라인", false)
            ]
        );
        assert_eq!(view[0].label, "이전 줄, 결제 API 개발");
    }
}
