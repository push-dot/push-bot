use unicode_segmentation::UnicodeSegmentation;

use super::constants::{WORD_JOINER, ZERO_WIDTH_JOINER};

pub fn first_grapheme(text: &str) -> &str {
    text.graphemes(true).next().unwrap_or_default()
}

pub fn last_graphemes(text: &str, count: usize) -> String {
    let graphemes: Vec<&str> = text.graphemes(true).collect();
    graphemes[graphemes.len().saturating_sub(count)..].concat()
}

pub fn initial_of(text: &str) -> String {
    let first = first_grapheme(text);
    if first.contains(ZERO_WIDTH_JOINER) {
        String::new()
    } else {
        first.into()
    }
}

const fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}')
}

const fn continues(c: char) -> bool {
    matches!(c, '\u{1160}'..='\u{11FF}' | '\u{D7B0}'..='\u{D7FF}' | '\u{0300}'..='\u{036F}' | ZERO_WIDTH_JOINER)
}

pub fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn leading_backticks(line: &str) -> usize {
    line.trim().chars().take_while(|&c| c == '`').count()
}

pub fn split_paragraphs(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut end = 0;
    let mut offset = 0;
    let mut fence = 0;
    for line in text.split('\n') {
        let content = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = content.trim();
        let ticks = leading_backticks(content);
        if fence > 0 {
            if ticks >= fence && trimmed.chars().all(|c| c == '`') {
                fence = 0;
            }
        } else if ticks >= 3 && !trimmed[ticks..].contains("```") {
            fence = ticks;
        }
        if fence > 0 || !trimmed.is_empty() {
            start.get_or_insert(offset);
            end = offset + content.len();
        } else if let Some(from) = start.take() {
            out.push(&text[from..end]);
        }
        offset += line.len() + 1;
    }
    if let Some(from) = start {
        out.push(&text[from..end]);
    }
    out
}

fn is_letter(c: char) -> bool {
    !is_js_space(c) && c != WORD_JOINER
}

fn joins(a: char, b: char) -> bool {
    is_letter(a) && is_letter(b) && (is_hangul(a) || is_hangul(b)) && !continues(b) && a != ZERO_WIDTH_JOINER
}

fn joiners_in(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    let mut count = 0;
    while let Some(a) = chars.next() {
        if chars.peek().is_some_and(|&b| joins(a, b)) {
            count += 1;
        }
    }
    count
}

fn push_kept(out: &mut String, text: &str) {
    let mut chars = text.chars().peekable();
    while let Some(a) = chars.next() {
        out.push(a);
        if chars.peek().is_some_and(|&b| joins(a, b)) {
            out.push(WORD_JOINER);
        }
    }
}

pub fn keep_hangul_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + joiners_in(text) * WORD_JOINER.len_utf8());
    push_kept(&mut out, text);
    out
}

pub fn keep_hangul_joined(parts: &[&str], sep: &str) -> String {
    let capacity = sep.len() * parts.len().saturating_sub(1) + parts.iter().map(|p| p.len() + joiners_in(p) * WORD_JOINER.len_utf8()).sum::<usize>();
    let mut out = String::with_capacity(capacity);
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            out.push_str(sep);
        }
        push_kept(&mut out, part);
    }
    out
}

pub fn keep_parts_whole(parts: &[&str]) -> Vec<String> {
    let whole: Vec<char> = keep_hangul_words(&parts.concat()).chars().collect();
    let mut at = 0;
    parts
        .iter()
        .map(|part| {
            let mut out = String::new();
            for c in part.chars() {
                while whole.get(at) == Some(&WORD_JOINER) && c != WORD_JOINER {
                    out.push(WORD_JOINER);
                    at += 1;
                }
                out.push(whole[at]);
                at += 1;
            }
            out
        })
        .collect()
}

pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn same_message_text(stored: &str, sent: &str) -> bool {
    stored == sent || (stored.chars().count() == sent.chars().count() && stored.chars().zip(sent.chars()).all(|(stored, sent)| stored == '*' || stored == sent))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(parts: &[&str]) -> String {
        parts.join(&WORD_JOINER.to_string())
    }

    #[test]
    fn initials_take_whole_grapheme_clusters() {
        assert_eq!(first_grapheme("🦊 Fox"), "🦊");
        assert_eq!(first_grapheme("👩‍💻 Priya"), "👩‍💻");
        assert_eq!(first_grapheme("가́나"), "가́");
        assert_eq!(first_grapheme(""), "");
        assert_eq!(last_graphemes("김철수", 2), "철수");
        assert_eq!(last_graphemes("🦊", 2), "🦊");
    }

    #[test]
    fn an_initial_falls_back_when_it_is_empty_or_a_zwj_emoji() {
        assert_eq!(initial_of("🦊 Fox"), "🦊");
        assert_eq!(initial_of(""), "");
        assert_eq!(initial_of("👩‍💻 Priya"), "");
        assert_eq!(initial_of("김푸시"), "김");
    }

    #[test]
    fn a_uri_component_escapes_all_but_the_unreserved_marks() {
        assert_eq!(encode_uri_component("a b/c?d=é'(*)~"), "a%20b%2Fc%3Fd%3D%C3%A9'(*)~");
    }

    #[test]
    fn paragraphs_split_only_at_blank_lines() {
        assert_eq!(split_paragraphs("a\n\nb"), ["a", "b"]);
        assert_eq!(split_paragraphs("a\nb"), ["a\nb"]);
        assert_eq!(split_paragraphs("a\n \n\n\nb"), ["a", "b"]);
        assert_eq!(split_paragraphs(""), Vec::<&str>::new());
        assert_eq!(split_paragraphs("\n\n"), Vec::<&str>::new());
        assert_eq!(split_paragraphs("a\n\nb\n\n"), ["a", "b"]);
        assert_eq!(split_paragraphs("a\n"), ["a"]);
    }

    #[test]
    fn paragraphs_keep_fenced_code_together_even_while_the_fence_is_open() {
        assert_eq!(split_paragraphs("a\n\n```\ncode\n\nmore\n```\n\nb"), ["a", "```\ncode\n\nmore\n```", "b"]);
        assert_eq!(
            split_paragraphs("a\n\n```rust\nfn main() {}\n\nfn other() {}"),
            ["a", "```rust\nfn main() {}\n\nfn other() {}"]
        );
        assert_eq!(split_paragraphs("```\ncode\n\nmore\n```"), ["```\ncode\n\nmore\n```"]);
    }

    #[test]
    fn a_korean_word_breaks_only_at_its_spaces() {
        assert_eq!(
            keep_hangul_words("이용 절차를 정합니다."),
            joined(&["이", "용 절", "차", "를 정", "합", "니", "다", "."])
        );
    }

    #[test]
    fn latin_runs_and_spaces_stay_as_they_were() {
        assert_eq!(keep_hangul_words("see https://push.app/x now"), "see https://push.app/x now");
        assert_eq!(keep_hangul_words("Push서비스"), joined(&["Push", "서", "비", "스"]));
    }

    #[test]
    fn joined_parts_match_keeping_their_concatenation_with_the_separator() {
        for (parts, sep) in [
            (["토스", "서버"].as_slice(), " · "),
            (["서류 마감이 내일이에요", ""].as_slice(), " · "),
            (["Push서비스", "채용"].as_slice(), " · "),
        ] {
            assert_eq!(keep_hangul_joined(parts, sep), keep_hangul_words(&parts.join(sep)));
        }
    }

    #[test]
    fn text_joined_once_is_left_as_it_is() {
        let once = keep_hangul_words("공고 읽는 중");
        assert_eq!(keep_hangul_words(&once), once);
    }

    #[test]
    fn runs_side_by_side_are_joined_across_their_edges_and_dropping_the_joiners_gives_the_text_back() {
        let j = WORD_JOINER;
        let parts = keep_parts_whole(&["토스", "가 ", "맞", "아요"]);
        assert_eq!(parts, [format!("토{j}스"), format!("{j}가 "), "맞".into(), format!("{j}아{j}요")]);
        assert_eq!(parts.concat(), keep_hangul_words("토스가 맞아요"));
        assert_eq!(parts.concat().replace(j, ""), "토스가 맞아요");
    }

    #[test]
    fn joiners_go_only_between_letters() {
        for text in ["가\u{0301}나", "👩\u{200D}💻개발"] {
            assert_eq!(keep_hangul_words(text).replace(WORD_JOINER, ""), text);
        }
        assert_eq!(keep_hangul_words("가\u{0301}나"), "가\u{0301}\u{2060}나");
        assert_eq!(keep_hangul_words("👩\u{200D}💻개발"), "👩\u{200D}💻\u{2060}개\u{2060}발");
    }

    #[test]
    fn joiners_fall_only_on_the_grapheme_boundaries_intl_segmenter_finds() {
        let golden: serde_json::Value = serde_json::from_str(include_str!("fixtures/graphemes.json")).unwrap();
        for sample in golden["samples"].as_array().unwrap() {
            let text = sample["text"].as_str().unwrap();
            let mut boundaries = vec![0];
            for g in sample["graphemes"].as_array().unwrap() {
                boundaries.push(boundaries.last().unwrap() + g.as_str().unwrap().len());
            }
            let joined = keep_hangul_words(text);
            let mut at = 0;
            for c in joined.chars() {
                if c == WORD_JOINER {
                    assert!(boundaries.contains(&at), "{text:?}: a joiner at byte {at} splits a letter");
                } else {
                    at += c.len_utf8();
                }
            }
            assert_eq!(joined.replace(WORD_JOINER, ""), text);
        }
    }

    #[test]
    fn a_decomposed_hangul_name_is_joined_syllable_to_syllable() {
        let name = "\u{110B}\u{1175}\u{1105}\u{1167}\u{11A8}\u{1109}\u{1165} ㅋ v2";
        let expected = "\u{110B}\u{1175}\u{2060}\u{1105}\u{1167}\u{11A8}\u{2060}\u{1109}\u{1165} ㅋ v2";
        assert_eq!(keep_hangul_words(name), expected);
    }
}
