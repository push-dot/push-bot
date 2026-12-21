#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDiffLine {
    pub sign: String,
    pub text: String,
}

pub fn parse_unified(unified: &str) -> Vec<VersionDiffLine> {
    unified
        .lines()
        .filter_map(|line| {
            let mut chars = line.chars();
            let sign = chars.next()?;
            if sign == '@' {
                return None;
            }
            let text: String = chars.collect();
            Some(match sign {
                '+' | '-' | ' ' => VersionDiffLine { sign: sign.to_string(), text },
                _ => VersionDiffLine {
                    sign: " ".into(),
                    text: line.into(),
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_lines_keep_their_sign_and_drop_hunk_headers() {
        let lines = parse_unified("@@ -1,2 +1,2 @@\n-old\n+new\n same");
        assert_eq!(
            lines,
            [
                VersionDiffLine {
                    sign: "-".into(),
                    text: "old".into()
                },
                VersionDiffLine {
                    sign: "+".into(),
                    text: "new".into()
                },
                VersionDiffLine {
                    sign: " ".into(),
                    text: "same".into()
                },
            ]
        );
    }

    #[test]
    fn an_empty_unified_diff_has_no_lines() {
        assert!(parse_unified("").is_empty());
    }
}
