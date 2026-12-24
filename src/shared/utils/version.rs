pub const DEFAULT_APP_VERSION: &str = "1.0.0";

fn parts(version: &str) -> Option<[u64; 3]> {
    let mut out = [0u64; 3];
    let mut count = 0;
    for part in version.split('.') {
        if count == 3 || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out[count] = part.parse().ok()?;
        count += 1;
    }
    Some(out)
}

pub fn below(app: &str, minimum: &str) -> bool {
    match (parts(app), parts(minimum)) {
        (Some(app), Some(minimum)) => app < minimum,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::below;

    #[test]
    fn compares_dot_separated_numbers_and_passes_malformed_versions() {
        assert!(!below("1.0", "1.0.0"));
        assert!(!below("1.0.0", "1.0"));
        assert!(below("1.0.0", "1.0.1"));
        assert!(!below("1.0.1", "1.0.0"));
        assert!(below("1.9.0", "1.10.0"));
        assert!(!below("1.10.0", "1.9.0"));
        assert!(below("1.99.99", "2.0.0"));
        assert!(!below("2.0.0", "1.99.99"));
        for (app, minimum) in [
            ("", "1.0.0"),
            ("1.0.0", ""),
            ("1.0.0.0", "1.0.0"),
            ("1.0.0", "1.0.0.0"),
            ("1.x", "2.0.0"),
            ("1.0.0", "x"),
            ("-1.0", "1.0.0"),
            ("1..0", "1.0.0"),
        ] {
            assert!(!below(app, minimum), "{app} vs {minimum}");
        }
    }
}
