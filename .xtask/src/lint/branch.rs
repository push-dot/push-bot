use std::process::ExitCode;

const TYPES: &[&str] = &[
    "feat", "fix", "refactor", "chore", "docs", "test", "release",
];

pub fn run(name: Option<&str>) -> ExitCode {
    let from_env = std::env::var("GITHUB_HEAD_REF")
        .ok()
        .filter(|b| !b.is_empty());
    let Some(branch) = name.map(str::to_string).or(from_env) else {
        println!("lint branch: no pull request branch (GITHUB_HEAD_REF) to check");
        return ExitCode::SUCCESS;
    };
    if valid(&branch) {
        ExitCode::SUCCESS
    } else {
        println!(
            "lint branch: '{branch}' is not <{}>/<kebab-summary>",
            TYPES.join("|")
        );
        ExitCode::FAILURE
    }
}

pub fn valid(branch: &str) -> bool {
    let Some((kind, summary)) = branch.split_once('/') else {
        return false;
    };
    TYPES.contains(&kind)
        && !summary.is_empty()
        && summary.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn a_branch_is_a_type_then_a_kebab_summary() {
        for ok in [
            "feat/chat-room-search",
            "fix/login-token-refresh",
            "refactor/src-layout",
            "docs/a1",
            "release/fifth",
        ] {
            assert!(valid(ok), "{ok}");
        }
        for bad in [
            "cyjoon68/pb-coding-hooks-structure",
            "feature/x",
            "feat/",
            "feat/Chat",
            "feat/a--b",
            "feat/a_b",
            "feat/-a",
            "main",
            "feat/a/b",
        ] {
            assert!(!valid(bad), "{bad}");
        }
    }
}
