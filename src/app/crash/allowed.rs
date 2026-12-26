const MAX_LABEL: usize = 32;
const SYSTEMS: [&str; 4] = ["ios", "android", "macos", "linux"];

pub(super) fn is_version(text: &str) -> bool {
    text.len() <= MAX_LABEL && text.starts_with(|c: char| c.is_ascii_digit()) && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

pub(super) fn is_system_version(text: &str) -> bool {
    match text.split_once(' ') {
        Some((system, version)) => SYSTEMS.contains(&system) && is_version(version),
        None => SYSTEMS.contains(&text),
    }
}

pub(super) fn is_place(text: &str) -> bool {
    let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let Some(place) = text.strip_prefix("at ") else {
        return false;
    };
    let mut parts = place.rsplitn(3, ':');
    let (Some(column), Some(line), Some(file)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    number(column)
        && number(line)
        && file.ends_with(".rs")
        && (file.starts_with("src/") || !file.contains('/'))
        && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./".contains(&b))
}
