use crate::shared::utils::catalog::catalog_text;

const REPO_LABEL: &str = "저장소: ";
const PR_LABEL: &str = "PR: ";
const FILES_LABEL: &str = "바뀐 파일 ";

pub fn evidence_summary_lines_in(language: &str, raw: &str) -> String {
    if raw.contains('\n') {
        return raw.split('\n').map(|part| format_part_in(language, part)).collect::<Vec<_>>().join("\n");
    }
    match label_parts(raw) {
        Some(parts) => parts
            .iter()
            .map(|part| format_part_in(language, part))
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        None => raw.into(),
    }
}

fn label_parts(raw: &str) -> Option<Vec<String>> {
    let repo_at = raw.find(REPO_LABEL)?;
    let summary = raw[..repo_at].trim();
    let rest = &raw[repo_at + REPO_LABEL.len()..];

    let pr_at = rest.find(" PR: ");
    let files_at = rest.find(" 바뀐 파일 ");
    let (repo, after_repo) = match (pr_at, files_at) {
        (Some(pr), Some(files)) if pr < files => (&rest[..pr], &rest[pr + 1..]),
        (_, Some(files)) => (&rest[..files], &rest[files + 1..]),
        _ => return None,
    };
    if repo.is_empty() || repo.contains(' ') {
        return None;
    }

    let mut parts = Vec::new();
    if !summary.is_empty() {
        parts.push(summary.to_string());
    }
    parts.push(format!("{REPO_LABEL}{repo}"));
    let files_part = match after_repo.strip_prefix(PR_LABEL) {
        Some(pr_rest) => {
            let files_at = pr_rest.find(" 바뀐 파일 ")?;
            let url = &pr_rest[..files_at];
            if url.is_empty() || url.contains(' ') {
                return None;
            }
            parts.push(format!("{PR_LABEL}{url}"));
            &pr_rest[files_at + 1..]
        }
        None => after_repo,
    };
    let facts = files_part.strip_prefix(FILES_LABEL)?;
    if facts != "없음" {
        let (count, list) = facts.split_once(": ")?;
        let number = count.strip_suffix('개')?;
        if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) || list.is_empty() {
            return None;
        }
    }
    parts.push(format!("{FILES_LABEL}{facts}"));
    Some(parts)
}

fn format_part_in(language: &str, part: &str) -> String {
    let trimmed = part.trim();
    if let Some(repo) = trimmed.strip_prefix(REPO_LABEL) {
        if !repo.is_empty() && !repo.contains(' ') {
            return catalog_text(language, "shared.evidence.repo", &[("repo", repo)]);
        }
        return part.into();
    }
    if let Some(url) = trimmed.strip_prefix(PR_LABEL) {
        if !url.is_empty() && !url.contains(' ') {
            return pr_line(url);
        }
        return part.into();
    }
    if let Some(facts) = trimmed.strip_prefix(FILES_LABEL) {
        if facts == "없음" {
            return catalog_text(language, "shared.evidence.noFiles", &[]);
        }
        if let Some((count, list)) = facts.split_once(": ") {
            if let Some(number) = count.strip_suffix('개') {
                if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) && !list.is_empty() {
                    return catalog_text(language, "shared.evidence.files", &[("count", number)]);
                }
            }
        }
        return part.into();
    }
    part.into()
}

fn pr_line(url: &str) -> String {
    let Some(at) = url.find("/pull/") else {
        return format!("PR: {url}");
    };
    let number = &url[at + "/pull/".len()..];
    if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
        format!("PR #{number}")
    } else {
        format!("PR: {url}")
    }
}

#[cfg(test)]
mod tests {
    use super::evidence_summary_lines_in;

    fn evidence_summary_lines(raw: &str) -> String {
        evidence_summary_lines_in("ko", raw)
    }

    #[test]
    fn labels_follow_the_language() {
        assert_eq!(
            evidence_summary_lines_in("en", "Fixed sign-in. 저장소: ada/app 바뀐 파일 2개: src/a.ts, src/b.ts"),
            "Fixed sign-in.\nRepo ada/app\nFiles changed: 2"
        );
        assert_eq!(
            evidence_summary_lines_in("en", "저장소: ada/app 바뀐 파일 없음"),
            "Repo ada/app\nNo files changed"
        );
    }

    #[test]
    fn formats_the_server_summary_into_lines() {
        let raw = "Code 세션에서 로그인 흐름을 고쳤어요. 저장소: ada/app PR: https://github.com/ada/app/pull/7 바뀐 파일 2개: src/a.ts, src/b.ts";
        assert_eq!(
            evidence_summary_lines(raw),
            "Code 세션에서 로그인 흐름을 고쳤어요.\n저장소 ada/app\nPR #7\n바뀐 파일 2개"
        );
    }

    #[test]
    fn formats_newline_separated_server_summary_into_lines() {
        let raw = "Code 세션에서 로그인 흐름을 고쳤어요.\n저장소: ada/app\nPR: https://github.com/ada/app/pull/7\n바뀐 파일 2개: src/a.ts, src/b.ts";
        assert_eq!(
            evidence_summary_lines(raw),
            "Code 세션에서 로그인 흐름을 고쳤어요.\n저장소 ada/app\nPR #7\n바뀐 파일 2개"
        );
    }

    #[test]
    fn formats_a_summary_without_a_pr_or_files() {
        assert_eq!(
            evidence_summary_lines("검색 API를 고쳤어요. 저장소: ada/app 바뀐 파일 없음"),
            "검색 API를 고쳤어요.\n저장소 ada/app\n바뀐 파일 없음"
        );
    }

    #[test]
    fn keeps_a_pr_url_that_is_not_a_pull_number() {
        assert_eq!(
            evidence_summary_lines("고쳤어요. 저장소: ada/app PR: https://example.com/pr/7 바뀐 파일 1개: src/a.ts"),
            "고쳤어요.\n저장소 ada/app\nPR: https://example.com/pr/7\n바뀐 파일 1개"
        );
        assert_eq!(
            evidence_summary_lines("고쳤어요. 저장소: ada/app PR: https://github.com/ada/app/pull/7/files 바뀐 파일 1개: src/a.ts"),
            "고쳤어요.\n저장소 ada/app\nPR: https://github.com/ada/app/pull/7/files\n바뀐 파일 1개"
        );
    }

    #[test]
    fn leaves_text_that_does_not_match_the_server_shape_unchanged() {
        for raw in [
            "한 단락 요약",
            "고쳤어요. 저장소: ada/app",
            "고쳤어요. 저장소: ada/app PR: https://github.com/ada/app/pull/7",
            "고쳤어요. 저장소: ada/app PR: https://github.com/ada/app/pull/7 바뀐 파일 2개",
            "고쳤어요. 저장소: ada/app 바뀐 파일 : src/a.ts",
        ] {
            assert_eq!(evidence_summary_lines(raw), raw);
        }
    }

    #[test]
    fn keeps_unrecognized_line_breaks() {
        let raw = "고쳤어요.\n자료함에서 확인해요.";
        assert_eq!(evidence_summary_lines(raw), raw);
    }
}
