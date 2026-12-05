use super::constants::FILE_EXTENSIONS;

pub fn has_batchim(word: &str) -> bool {
    let Some(last) = word.encode_utf16().last() else { return false };
    let code = i32::from(last) - 0xAC00;
    (0..=11171).contains(&code) && code % 28 != 0
}

pub fn display_name(name: &str) -> &str {
    let Some(dot) = name.rfind('.') else { return name };
    let ext = name[dot + 1..].to_ascii_lowercase();
    let after_letter = name[..dot].chars().last().is_some_and(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
    if after_letter && FILE_EXTENSIONS.contains(&ext.as_str()) {
        &name[..dot]
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_final_consonant_is_read_from_the_last_syllable() {
        assert_eq!(["북", "공고", "", "abc", "곰"].map(has_batchim), [true, false, false, false, true]);
    }

    #[test]
    fn a_file_name_loses_only_a_known_extension() {
        assert_eq!(display_name("서준_이력서.pdf"), "서준_이력서");
        assert_eq!(display_name("a.JPEG"), "a");
        assert_eq!(display_name(".pdf"), ".pdf");
        assert_eq!(display_name("notes.v2"), "notes.v2");
    }
}
