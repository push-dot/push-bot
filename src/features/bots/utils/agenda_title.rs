const FALLBACK_KEYS: [(&str, &str); 5] = [
    ("task", "agenda.kind.task.fallbackTitle"),
    ("operation", "agenda.kind.operation.fallbackTitle"),
    ("suggestion", "agenda.kind.suggestion.fallbackTitle"),
    ("vault_request", "agenda.kind.vaultRequest.fallbackTitle"),
    ("application_check", "agenda.kind.applicationCheck.fallbackTitle"),
];

pub fn is_code_title(title: &str) -> bool {
    let mut chars = title.chars();
    title.len() >= 2
        && matches!(chars.next(), Some(first) if first.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

pub fn agenda_title(source: &str, title: &str) -> String {
    if !is_code_title(title) {
        return title.into();
    }
    FALLBACK_KEYS
        .iter()
        .find(|(kind, _)| *kind == source)
        .map_or_else(|| title.into(), |(_, key)| (*key).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_title_becomes_the_kind_label_key() {
        assert_eq!(agenda_title("task", "NEEDS_PERSON"), "agenda.kind.task.fallbackTitle");
        assert_eq!(agenda_title("operation", "WAITING_2"), "agenda.kind.operation.fallbackTitle");
    }

    #[test]
    fn a_normal_korean_title_stays_as_it_is() {
        assert_eq!(agenda_title("task", "서류 내기"), "서류 내기");
    }

    #[test]
    fn a_title_with_lowercase_or_spaces_stays_as_it_is() {
        assert_eq!(agenda_title("task", "Needs_Person"), "Needs_Person");
        assert_eq!(agenda_title("operation", "NEEDS PERSON"), "NEEDS PERSON");
    }
}
