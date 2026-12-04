use super::jamo::{choseong, disassemble, qwerty_to_hangul};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub rank: u8,
}

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

fn normalize(value: &str) -> String {
    value.to_lowercase().chars().filter(|c| !is_js_space(*c)).collect()
}

fn starts_by(text: &str, needle: &str, project: fn(&str) -> String) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len() {
        if chars[start] == ' ' {
            continue;
        }
        let mut acc = String::new();
        for c in &chars[start..] {
            acc += &project(&c.to_string());
            if acc.starts_with(needle) {
                return true;
            }
            if !needle.starts_with(&acc) {
                break;
            }
        }
    }
    false
}

pub fn match_hangul(text: &str, raw_query: &str) -> Option<Match> {
    let query = normalize(raw_query);
    let rank = |rank| Some(Match { rank });
    if query.is_empty() {
        return None;
    }
    if normalize(text) == query {
        return rank(0);
    }
    match text.to_lowercase().find(&raw_query.trim_matches(is_js_space).to_lowercase()) {
        Some(0) => return rank(1),
        Some(_) => return rank(2),
        None => {}
    }
    if query.chars().all(|c| matches!(c, 'ㄱ'..='ㅎ')) && starts_by(text, &query, choseong) {
        return rank(3);
    }
    if starts_by(text, &disassemble(&query), disassemble) {
        return rank(4);
    }
    if query.chars().all(|c| c.is_ascii_lowercase()) {
        let converted = qwerty_to_hangul(&query).filter(|c| !c.is_empty() && *c != query);
        if converted.is_some_and(|c| match_hangul(text, &c).is_some()) {
            return rank(5);
        }
    }
    None
}

pub fn search_hangul<T: Clone>(items: &[T], query: &str, fields: impl Fn(&T) -> Vec<String>) -> Vec<T> {
    if query.trim_matches(is_js_space).is_empty() {
        return items.to_vec();
    }
    let mut ranked: Vec<(u8, usize, &T)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let best = fields(item).iter().filter_map(|f| match_hangul(f, query)).map(|m| m.rank).min()?;
            Some((best, index, item))
        })
        .collect();
    ranked.sort_by_key(|(rank, index, _)| (*rank, *index));
    ranked.into_iter().map(|(_, _, item)| item.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(text: &str, query: &str) -> Option<u8> {
        match_hangul(text, query).map(|m| m.rank)
    }

    #[test]
    fn whole_then_prefix_then_contained_text() {
        assert_eq!(rank("카카오 뱅크", "카카오뱅크"), Some(0));
        assert_eq!(rank("Kakao Bank", "kakao"), Some(1));
        assert_eq!(rank("Kakao Bank", " BANK "), Some(2));
        assert_eq!(rank("카카오", "  "), None);
    }

    #[test]
    fn choseong_then_jamo_then_the_english_layout() {
        assert_eq!(rank("카카오", "ㅋㅋㅇ"), Some(3));
        assert_eq!(rank("우아한 카카오", "ㅋㅋ"), Some(3));
        assert_eq!(rank("카카오", "캌"), Some(4));
        assert_eq!(rank("카카오", "칵"), None);
        assert_eq!(rank("카카오", "zkzkdh"), Some(5));
        assert_eq!(rank("카카오", "zkz"), Some(5));
        assert_eq!(rank("카카오", "ㄴㄴ"), None);
        assert_eq!(rank("카카오", "xyz"), None);
    }

    #[test]
    fn every_rank_matches_what_es_hangul_gave_for_the_same_text_and_query() {
        let golden: serde_json::Value = serde_json::from_str(include_str!("../fixtures/es_hangul.json")).unwrap();
        let queries: Vec<&str> = golden["queries"].as_array().unwrap().iter().map(|q| q.as_str().unwrap()).collect();
        let mut checked = 0;
        for (t, ranks) in golden["texts"].as_array().unwrap().iter().zip(golden["ranks"].as_array().unwrap()) {
            let text = t.as_str().unwrap();
            for (query, want) in queries.iter().zip(ranks.as_array().unwrap()) {
                let want = want.as_i64().unwrap();
                let got = match_hangul(text, query).map_or(-1, |m| i64::from(m.rank));
                assert_eq!(got, if want == -2 { -1 } else { want }, "{text:?} {query:?}");
                checked += 1;
            }
        }
        assert_eq!(checked, 18 * queries.len());
    }

    #[test]
    fn a_layout_query_es_hangul_could_not_assemble_matches_nothing() {
        assert_eq!(qwerty_to_hangul("nnjq"), None);
        assert_eq!(rank("카카오", "nnjq"), None);
    }

    #[test]
    fn items_any_of_whose_fields_match_come_best_rank_first_in_their_order() {
        let items = ["토스", "카카오페이", "카카오", "네이버"];
        let found = search_hangul(&items, "카카오", |i| vec![i.to_string()]);
        assert_eq!(found, ["카카오", "카카오페이"]);
        assert_eq!(search_hangul(&items, " ", |i| vec![i.to_string()]), items);
        let by_initials = search_hangul(&items, "ㅋ", |i| vec![i.to_string()]);
        assert_eq!(by_initials, ["카카오페이", "카카오"]);
    }
}
