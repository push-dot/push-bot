use super::constants::{CHOSEONGS, COMPLETE_FIRST, COMPLETE_LAST, CONSONANT_PARTS, JONGSEONGS, NUMBER_OF_JONGSEONG, NUMBER_OF_JUNGSEONG, QWERTY, VOWEL_PARTS};

fn complete_parts(c: char) -> Option<[&'static str; 3]> {
    let code = (c as u32).checked_sub(COMPLETE_FIRST as u32).filter(|_| c <= COMPLETE_LAST)?;
    let jong = code % NUMBER_OF_JONGSEONG;
    let jung = (code / NUMBER_OF_JONGSEONG) % NUMBER_OF_JUNGSEONG;
    let cho = code / NUMBER_OF_JONGSEONG / NUMBER_OF_JUNGSEONG;
    Some([CHOSEONGS[cho as usize], VOWEL_PARTS[jung as usize].1, JONGSEONGS[jong as usize]])
}

fn parts_of(table: &[(char, &'static str)], c: char) -> Option<&'static str> {
    table.iter().find(|(key, _)| *key == c).map(|(_, parts)| *parts)
}

fn group(c: char) -> Vec<char> {
    if let Some(parts) = complete_parts(c) {
        return parts.concat().chars().collect();
    }
    parts_of(CONSONANT_PARTS, c)
        .or_else(|| parts_of(VOWEL_PARTS, c))
        .map_or_else(|| vec![c], |parts| parts.chars().collect())
}

pub fn disassemble(text: &str) -> String {
    text.chars().flat_map(group).collect()
}

const fn is_js_space(c: char) -> bool {
    matches!(c, '\u{FEFF}') || (c.is_whitespace() && c != '\u{85}')
}

pub fn choseong(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            _ if complete_parts(c).is_some() => complete_parts(c).map(|[cho, _, _]| cho.to_string()),
            '\u{1100}'..='\u{1112}' => Some(CHOSEONGS[c as usize - 0x1100].to_string()),
            'ㄱ'..='ㅎ' => Some(c.to_string()),
            _ if is_js_space(c) => Some(c.to_string()),
            _ => None,
        })
        .collect()
}

fn can_be_choseong(s: &str) -> bool {
    CHOSEONGS.contains(&s)
}

fn can_be_jongseong(s: &str) -> bool {
    JONGSEONGS.contains(&s)
}

fn can_be_jungseong(s: &str) -> bool {
    !s.is_empty() && VOWEL_PARTS.iter().any(|(key, parts)| key.to_string() == s || *parts == s)
}

fn combine_vowels(a: &str, b: &str) -> String {
    let joined = format!("{a}{b}");
    VOWEL_PARTS
        .iter()
        .find(|(_, parts)| *parts == joined)
        .map_or(joined, |(key, _)| key.to_string())
}

fn index_of(table: &[&str], s: &str) -> i64 {
    table.iter().position(|t| *t == s).map_or(-1, |i| i as i64)
}

fn combine(cho: &str, jung: &str, jong: &str) -> Option<String> {
    if !can_be_choseong(cho) || !can_be_jungseong(jung) || !can_be_jongseong(jong) {
        return None;
    }
    let jungs: Vec<&str> = VOWEL_PARTS.iter().map(|(_, parts)| *parts).collect();
    let code = COMPLETE_FIRST as i64
        + index_of(CHOSEONGS, cho) * (jungs.len() * JONGSEONGS.len()) as i64
        + index_of(&jungs, jung) * JONGSEONGS.len() as i64
        + index_of(JONGSEONGS, jong);
    char::from_u32(u32::try_from(code).ok()?).map(String::from)
}

fn single_batchim(c: char) -> bool {
    complete_parts(c).is_some_and(|[_, _, jong]| jong.chars().count() == 1)
}

fn remove_last(source: char) -> Option<String> {
    let mut jamos: Vec<String> = group(source).iter().map(char::to_string).collect();
    jamos.pop();
    let at = |i: usize| jamos.get(i).map_or("", String::as_str);
    if jamos.len() > 3 {
        return combine(at(0), &format!("{}{}", at(1), at(2)), at(3));
    }
    if jamos.len() < 2 {
        return Some(at(0).to_string());
    }
    if can_be_jungseong(at(2)) {
        combine(at(0), &format!("{}{}", at(1), at(2)), "")
    } else {
        combine(at(0), at(1), at(2))
    }
}

fn assemble_alphabets(source: &str, next: &str) -> Option<String> {
    if can_be_jungseong(&format!("{source}{next}")) {
        return Some(combine_vowels(source, next));
    }
    if !can_be_jungseong(source) && can_be_jungseong(next) {
        return combine(source, next, "");
    }
    Some(format!("{source}{next}"))
}

fn assemble_characters(source: char, next: char) -> Option<String> {
    let jamos: Vec<String> = group(source).iter().map(char::to_string).collect();
    let next = next.to_string();
    if jamos.len() == 1 {
        return assemble_alphabets(&jamos[0], &next);
    }
    let (last, rest) = jamos.split_last()?;
    let at = |i: usize| rest.get(i).map_or("undefined", String::as_str);
    let before_last = rest.last().map_or("", String::as_str);
    if can_be_choseong(last) && can_be_jungseong(&next) {
        return Some(format!("{}{}", remove_last(source)?, combine(last, &next, "")?));
    }
    if can_be_jungseong(&format!("{last}{next}")) {
        return combine(at(0), &format!("{last}{next}"), "");
    }
    if can_be_jungseong(&format!("{before_last}{last}")) && can_be_jongseong(&next) {
        return combine(at(0), &format!("{before_last}{last}"), &next);
    }
    if can_be_jungseong(last) && can_be_jongseong(&next) {
        return combine(at(0), last, &next);
    }
    let pair = format!("{}{}", at(1), at(2));
    let vowel = if can_be_jungseong(&pair) { pair.as_str() } else { at(1) };
    if single_batchim(source) && can_be_jongseong(&format!("{last}{next}")) {
        return combine(at(0), vowel, &format!("{last}{next}"));
    }
    Some(format!("{source}{next}"))
}

const fn is_complete(c: char) -> bool {
    matches!(c, COMPLETE_FIRST..=COMPLETE_LAST)
}

const fn is_alphabet(c: char) -> bool {
    matches!(c, 'ㄱ'..='ㅣ')
}

fn assemble_pair(source: &str, next: char) -> Option<String> {
    let mut rest: Vec<char> = source.chars().collect();
    let last = rest.pop()?;
    let joins = is_js_space(last) || is_js_space(next) || !(is_complete(last) || is_alphabet(last)) || !is_alphabet(next);
    let tail = if joins { format!("{last}{next}") } else { assemble_characters(last, next)? };
    Some(rest.into_iter().collect::<String>() + &tail)
}

pub fn qwerty_to_hangul(word: &str) -> Option<String> {
    let typed: String = word.chars().map(|c| parts_of(QWERTY, c).map_or(c.to_string(), str::to_string)).collect();
    let jamos = disassemble(&typed);
    let mut jamos = jamos.chars();
    let first = jamos.next()?.to_string();
    jamos.try_fold(first, |out, next| assemble_pair(&out, next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syllables_and_compound_letters_come_apart_into_single_letters() {
        assert_eq!(disassemble("값 ㅘ ㄳ a"), "ㄱㅏㅂㅅ ㅗㅏ ㄱㅅ a");
        assert_eq!(disassemble("괜찮"), "ㄱㅗㅐㄴㅊㅏㄴㅎ");
    }

    #[test]
    fn choseong_keeps_each_syllables_first_letter_and_the_spaces() {
        assert_eq!(choseong("카카오 Pay ㅋ"), "ㅋㅋㅇ  ㅋ");
        assert_eq!(choseong("\u{1112}\u{1161}\u{11AB}"), "ㅎ");
    }

    #[test]
    fn a_query_typed_on_the_english_layout_reads_as_hangul() {
        assert_eq!(qwerty_to_hangul("zkzkdh").as_deref(), Some("카카오"));
        assert_eq!(qwerty_to_hangul("dkssudgktpdy").as_deref(), Some("안녕하세요"));
        assert_eq!(qwerty_to_hangul("rkqt").as_deref(), Some("값"));
        assert_eq!(qwerty_to_hangul("dhkswjs").as_deref(), Some("완전"));
        assert_eq!(qwerty_to_hangul("rkqtdl").as_deref(), Some("값이"));
        assert_eq!(qwerty_to_hangul("abc").as_deref(), Some("뮻"));
        assert_eq!(qwerty_to_hangul(""), None);
    }
}
